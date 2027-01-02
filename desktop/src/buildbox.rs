//! Builds the shielded computer image from the files that the package ships.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::config::{self, t};
use crate::programs;

fn copy_file(from: &Path, to: &Path) -> Result<(), String> {
    if let Some(dir) = to.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    std::fs::copy(from, to).map_err(|e| format!("{} -> {}: {e}", from.display(), to.display()))?;
    Ok(())
}

fn copy_dir(from: &Path, to: &Path) -> Result<(), String> {
    std::fs::create_dir_all(to).map_err(|e| format!("{}: {e}", to.display()))?;
    let entries = std::fs::read_dir(from).map_err(|e| format!("{}: {e}", from.display()))?;
    for entry in entries.flatten() {
        let src = entry.path();
        let dst = to.join(entry.file_name());
        if src.is_dir() {
            copy_dir(&src, &dst)?;
        } else {
            copy_file(&src, &dst)?;
        }
    }
    Ok(())
}

fn docker_build(args: &[&str]) -> Result<(), String> {
    let out = Command::new("docker")
        .args(args)
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|e| {
            format!(
                "{}: {e}",
                t("Docker is niet gevonden.", "Docker was not found.")
            )
        })?;
    if out.status.success() {
        return Ok(());
    }
    let mut text = String::from_utf8_lossy(&out.stderr).trim().to_string();
    let stdout = String::from_utf8_lossy(&out.stdout);
    if !stdout.trim().is_empty() {
        text.push('\n');
        text.push_str(stdout.trim());
    }
    let tail: String = text
        .chars()
        .rev()
        .take(1200)
        .collect::<String>()
        .chars()
        .rev()
        .collect();
    Err(tail)
}

fn resolve_smidvi() -> Result<PathBuf, String> {
    let bin = config::smidvi_bin();
    if bin.is_file() {
        return Ok(bin);
    }
    programs::which("smidvi").ok_or_else(|| {
        t(
            "Het smidvi-programma is niet gevonden; herinstalleer het pakket.",
            "The smidvi program was not found; reinstall the package.",
        )
        .to_string()
    })
}

fn prepare_context() -> Result<PathBuf, String> {
    let deploy = config::deploy_dir();
    for name in [
        "Dockerfile",
        "box.Dockerfile",
        "qwen-token-plan.json",
        "smidvi.toml",
        "boxes.toml",
        "smidvi-shielded.toml",
        "smidvi-full.toml",
    ] {
        if !deploy.join(name).is_file() {
            return Err(format!(
                "{} {}/{}",
                t(
                    "De bouwbestanden ontbreken in",
                    "The build files are missing in"
                ),
                deploy.display(),
                name
            ));
        }
    }
    let web = config::web_dir();
    if !web.join("index.html").is_file() {
        return Err(format!(
            "{} {}",
            t("De web-app ontbreekt in", "The web app is missing in"),
            web.display()
        ));
    }
    let context = config::data_dir().join("shield-build");
    let _ = std::fs::remove_dir_all(&context);
    std::fs::create_dir_all(context.join("ctx")).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&context, std::fs::Permissions::from_mode(0o700));
    }
    let ctx = context.join("ctx");
    for name in [
        "Dockerfile",
        "box.Dockerfile",
        "qwen-token-plan.json",
        "smidvi.toml",
        "boxes.toml",
        "smidvi-shielded.toml",
        "smidvi-full.toml",
    ] {
        copy_file(&deploy.join(name), &ctx.join(name))?;
    }
    let smidvi = resolve_smidvi()?;
    copy_file(&smidvi, &ctx.join("smidvi"))?;
    copy_dir(&web, &ctx.join("web"))?;
    #[cfg(unix)]
    normalize_context_modes(&ctx)?;
    Ok(ctx)
}

#[cfg(unix)]
fn normalize_context_modes(dir: &Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o755))
        .map_err(|e| format!("{}: {e}", dir.display()))?;
    for entry in std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path();
        if path.is_dir() {
            normalize_context_modes(&path)?;
        } else {
            let mode = if path.file_name().and_then(|n| n.to_str()) == Some("smidvi") {
                0o755
            } else {
                0o644
            };
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode))
                .map_err(|e| format!("{}: {e}", path.display()))?;
        }
    }
    Ok(())
}

/// Builds smidvi and smidvi-box from the shipped build files.
pub fn prepare_shielded(progress: impl Fn(&str)) -> Result<(), String> {
    let docker = programs::docker_status();
    if !docker.available {
        return Err(docker.explanation());
    }
    if docker.image {
        progress(t(
            "Afgeschermd is al klaar.",
            "Shielded mode is already prepared.",
        ));
        return Ok(());
    }
    progress(t(
        "Afgeschermd klaarzetten: bouwbestanden klaarzetten",
        "Preparing shielded mode: staging build files",
    ));
    let ctx = prepare_context()?;
    let version = programs::version();
    let base = format!("smidvi:{version}");
    let box_image = programs::box_image();
    let ctx_str = ctx.display().to_string();
    progress(t(
        "Afgeschermd klaarzetten: serverimage bouwen",
        "Preparing shielded mode: building server image",
    ));
    let build_base = docker_build(&["build", "-t", &base, &ctx_str]);
    if let Err(why) = build_base {
        let _ = std::fs::remove_dir_all(ctx.parent().unwrap_or(&ctx));
        return Err(format!(
            "{} {}",
            t(
                "De serverimage bouwen lukte niet:",
                "Building the server image failed:"
            ),
            why
        ));
    }
    progress(t(
        "Afgeschermd klaarzetten: computerimage bouwen",
        "Preparing shielded mode: building computer image",
    ));
    let dockerfile = ctx.join("box.Dockerfile").display().to_string();
    let base_arg = format!("BASE={base}");
    let build_box = docker_build(&[
        "build",
        "-f",
        &dockerfile,
        "--build-arg",
        &base_arg,
        "-t",
        &box_image,
        &ctx_str,
    ]);
    let _ = std::fs::remove_dir_all(ctx.parent().unwrap_or(&ctx));
    build_box.map_err(|why| {
        format!(
            "{} {}",
            t(
                "De computerimage bouwen lukte niet:",
                "Building the computer image failed:"
            ),
            why
        )
    })?;
    progress(t(
        "Afgeschermd klaarzetten: klaar",
        "Preparing shielded mode: done",
    ));
    Ok(())
}
