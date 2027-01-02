//! The vault: small secrets and account logins encrypted on disk with XChaCha20-Poly1305.
//! The master key stays in its own file outside the database.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use base64::Engine;
use chacha20poly1305::aead::{Aead, Payload};
use chacha20poly1305::{KeyInit, XChaCha20Poly1305, XNonce};
use smidvi_shared::Fault;

/// A plain value is at most this large.
const PLAIN_MOST: usize = 256 << 10;

pub struct Vault {
    key_path: PathBuf,
    key: Mutex<Option<[u8; 32]>>,
    problem: Mutex<Option<String>>,
}

impl Vault {
    pub fn new(data: &Path) -> Vault {
        Vault {
            key_path: data.join("keys").join("vault.key"),
            key: Mutex::new(None),
            problem: Mutex::new(None),
        }
    }

    #[cfg(test)]
    pub fn key_path(&self) -> &Path {
        &self.key_path
    }

    /// Refuses at the start when encrypted data exists but its key is gone.
    pub fn check(&self, has_data: bool) -> Result<(), Fault> {
        if let Some(problem) = self
            .problem
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
        {
            return Err(Fault::Other(problem));
        }
        match std::fs::read(&self.key_path) {
            Ok(bytes) if bytes.len() == 32 => Ok(()),
            Ok(_) => {
                let text =
                    "the vault key is damaged; restore keys/vault.key from a back-up".to_string();
                *self.problem.lock().unwrap_or_else(|e| e.into_inner()) = Some(text.clone());
                Err(Fault::Other(text))
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                if has_data {
                    let text = "the vault key is missing while encrypted secrets or logins exist; restore keys/vault.key from a back-up".to_string();
                    *self.problem.lock().unwrap_or_else(|e| e.into_inner()) = Some(text.clone());
                    Err(Fault::Other(text))
                } else {
                    Ok(())
                }
            }
            Err(e) => Err(Fault::Other(format!(
                "the vault key could not be read: {e}"
            ))),
        }
    }

    fn key(&self, create: bool) -> Result<[u8; 32], Fault> {
        if let Some(problem) = self
            .problem
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
        {
            return Err(Fault::Other(problem));
        }
        let mut kept = self.key.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(key) = *kept {
            return Ok(key);
        }
        if let Ok(bytes) = std::fs::read(&self.key_path) {
            if bytes.len() != 32 {
                return Err(Fault::Other(
                    "the vault key is damaged; restore keys/vault.key from a back-up".into(),
                ));
            }
            let mut key = [0u8; 32];
            key.copy_from_slice(&bytes);
            *kept = Some(key);
            return Ok(key);
        } else if !create {
            return Err(Fault::Other("the vault key is missing".into()));
        }
        let dir = self.key_path.parent().expect("a key file has a folder");
        std::fs::create_dir_all(dir)
            .map_err(|e| Fault::Other(format!("the vault folder could not be made: {e}")))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))
                .map_err(|e| Fault::Other(format!("the vault folder could not be made: {e}")))?;
        }
        let mut raw = [0u8; 32];
        getrandom::fill(&mut raw)
            .map_err(|_| Fault::Other("the vault key could not be made".into()))?;
        let mut opts = std::fs::OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        match opts.open(&self.key_path) {
            Ok(mut file) => {
                use std::io::Write;
                file.write_all(&raw)
                    .and_then(|_| file.sync_all())
                    .map_err(|e| Fault::Other(format!("the vault key could not be kept: {e}")))?;
                #[cfg(unix)]
                std::fs::File::open(dir)
                    .and_then(|d| d.sync_all())
                    .map_err(|e| {
                        Fault::Other(format!("the vault folder could not be kept: {e}"))
                    })?;
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                let bytes = std::fs::read(&self.key_path)
                    .map_err(|e| Fault::Other(format!("the vault key could not be read: {e}")))?;
                if bytes.len() != 32 {
                    return Err(Fault::Other("the vault key is damaged".into()));
                }
                raw.copy_from_slice(&bytes);
            }
            Err(e) => {
                return Err(Fault::Other(format!(
                    "the vault key could not be saved: {e}"
                )));
            }
        }
        *kept = Some(raw);
        Ok(raw)
    }

    /// Encrypts with a random nonce for every value. `aad` ties a value to its use.
    pub fn seal(&self, aad: &str, plain: &[u8]) -> Result<String, Fault> {
        if plain.len() > PLAIN_MOST {
            return Err(Fault::TooLong);
        }
        let key = self.key(true)?;
        let cipher = XChaCha20Poly1305::new((&key).into());
        let mut nonce = [0u8; 24];
        getrandom::fill(&mut nonce)
            .map_err(|_| Fault::Other("the vault could not encrypt".into()))?;
        let sealed = cipher
            .encrypt(
                XNonce::from_slice(&nonce),
                Payload {
                    msg: plain,
                    aad: aad.as_bytes(),
                },
            )
            .map_err(|_| Fault::Other("the vault could not encrypt".into()))?;
        let mut all = Vec::with_capacity(24 + sealed.len());
        all.extend_from_slice(&nonce);
        all.extend_from_slice(&sealed);
        Ok(format!(
            "v1:{}",
            base64::engine::general_purpose::STANDARD.encode(all)
        ))
    }

    pub fn open(&self, aad: &str, text: &str) -> Result<Vec<u8>, Fault> {
        let body = text.strip_prefix("v1:").ok_or(Fault::Other(
            "the encrypted value has an unknown form".into(),
        ))?;
        let all = base64::engine::general_purpose::STANDARD
            .decode(body)
            .map_err(|_| Fault::Other("the encrypted value is damaged".into()))?;
        if all.len() < 25 || all.len() > PLAIN_MOST + 24 + 16 {
            return Err(Fault::Other("the encrypted value is damaged".into()));
        }
        let key = self.key(false)?;
        let cipher = XChaCha20Poly1305::new((&key).into());
        cipher
            .decrypt(
                XNonce::from_slice(&all[..24]),
                Payload {
                    msg: &all[24..],
                    aad: aad.as_bytes(),
                },
            )
            .map_err(|_| {
                Fault::Other("the encrypted value cannot be opened; check keys/vault.key".into())
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn a_value_survives_round_trip_and_wrong_aad_fails() {
        let dir = std::env::temp_dir().join(format!("smidvi-vault-{}", crate::reply::random(6)));
        std::fs::create_dir_all(&dir).unwrap();
        let v = Vault::new(&dir);
        let hidden = v.seal("secret", b"hello secret").unwrap();
        assert!(!hidden.contains("hello"));
        assert_eq!(v.open("secret", &hidden).unwrap(), b"hello secret");
        assert!(v.open("account", &hidden).is_err());
        #[cfg(unix)]
        let mode = std::fs::metadata(v.key_path())
            .unwrap()
            .permissions()
            .mode()
            & 0o777;
        #[cfg(unix)]
        assert_eq!(mode, 0o600);
        // A reopened vault finds the key file and opens the same value.
        let v2 = Vault::new(&dir);
        assert_eq!(v2.open("secret", &hidden).unwrap(), b"hello secret");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_missing_key_with_encrypted_data_is_refused_and_not_made_again() {
        let dir = std::env::temp_dir().join(format!("smidvi-vault-{}", crate::reply::random(6)));
        std::fs::create_dir_all(&dir).unwrap();
        let v = Vault::new(&dir);
        assert!(v.seal("secret", b"hello").is_ok());
        std::fs::remove_file(v.key_path()).unwrap();
        let again = Vault::new(&dir);
        let why = match again.check(true).unwrap_err() {
            Fault::Other(t) => t,
            other => format!("{other:?}"),
        };
        assert!(why.contains("vault key is missing"));
        assert!(again.seal("secret", b"new").is_err());
        assert!(!v.key_path().exists());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
