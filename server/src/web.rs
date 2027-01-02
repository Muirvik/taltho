//! The built web app, kept in memory: small, always the same, and packed ahead of time
//! as small as it gets.

use std::collections::HashMap;
use std::io::Write;
use std::path::Path;
use std::time::SystemTime;

use axum::body::Body;
use axum::http::header::{self, HeaderMap, HeaderValue};
use axum::http::{Method, StatusCode};
use bytes::Bytes;

use crate::reply::{Reply, reply, set};

pub struct Web {
    files: HashMap<String, Page>,
    speech: HashMap<String, std::path::PathBuf>,
}

struct Page {
    mime: &'static str,
    plain: Bytes,
    gzip: Option<Bytes>,
    brotli: Option<Bytes>,
    tag: String,
    changed: String,
}

const PACK_FROM: usize = 1024;

impl Web {
    pub fn load(folder: &Path) -> Result<Web, String> {
        let mut files = HashMap::new();
        let mut speech = HashMap::new();
        walk(folder, "", &mut |name, path| {
            if name.ends_with(".gz") || name.ends_with(".br") {
                return Ok(());
            }
            // Language packs are already compressed. Index only files from this build.
            if name.starts_with("/assets/") && name.contains("/TinyASR/") && name.ends_with(".pack")
            {
                speech.insert(name.to_string(), path.to_owned());
                return Ok(());
            }
            let plain = std::fs::read(path)?;
            let changed = std::fs::metadata(path)?
                .modified()
                .unwrap_or(SystemTime::UNIX_EPOCH);
            let packed = |ending: &str| {
                std::fs::read(format!("{}.{ending}", path.display()))
                    .ok()
                    .map(Bytes::from)
            };
            let page = Page {
                mime: mime_of(name),
                tag: crate::reply::hex(&<sha2::Sha256 as sha2::Digest>::digest(&plain)[..12]),
                gzip: packed("gz"),
                brotli: packed("br"),
                plain: plain.into(),
                changed: httpdate::fmt_http_date(changed),
            };
            files.insert(name.to_string(), page);
            Ok(())
        })
        .map_err(|e| format!("{}: {e}", folder.display()))?;
        if !files.contains_key("/index.html") {
            return Err(format!(
                "{} has no index.html: build the web app first",
                folder.display()
            ));
        }
        Ok(Web { files, speech })
    }

    // Stream from disk to avoid adding all models to every server's resident memory.
    pub async fn serve(&self, method: &Method, path: &str, headers: &HeaderMap) -> Reply {
        let decoded_path = decoded(path);
        let lookup = decoded_path.as_deref().unwrap_or(path);
        if (*method == Method::GET || *method == Method::HEAD)
            && let Some(file) = self.speech.get(lookup)
        {
            let Ok(file) = tokio::fs::File::open(file).await else {
                return reply(StatusCode::NOT_FOUND, "text/plain", "Not found.");
            };
            let size = file.metadata().await.ok().map(|m| m.len());
            let body = if *method == Method::HEAD {
                Body::empty()
            } else {
                Body::from_stream(tokio_util::io::ReaderStream::new(file))
            };
            let mut r = reply(StatusCode::OK, "application/octet-stream", body);
            if let Some(size) = size {
                r.headers_mut()
                    .insert(header::CONTENT_LENGTH, HeaderValue::from(size));
            }
            set(
                &mut r,
                header::CACHE_CONTROL,
                "public, max-age=31536000, immutable",
            );
            return r;
        }
        self.answer(method, path, headers)
    }

    pub fn answer(&self, method: &Method, path: &str, headers: &HeaderMap) -> Reply {
        if method != Method::GET && method != Method::HEAD {
            let mut r = reply(
                StatusCode::METHOD_NOT_ALLOWED,
                "text/plain; charset=utf-8",
                "Method not allowed.\n",
            );
            set(&mut r, header::ALLOW, "GET, HEAD");
            return r;
        }
        let name = decoded(path);
        let name = name.as_deref().unwrap_or(path);
        // Only a page of the app falls back to the app. A missing script or sound is a
        // 404, or a browser would keep the page in its place.
        let strict = name.starts_with("/assets/")
            || name.starts_with("/sounds/")
            || name
                .rsplit('/')
                .next()
                .is_some_and(|n| n.contains('.') && n != "index.html");
        let found = self.files.get(name).or_else(|| {
            self.files
                .get(&format!("{}/index.html", name.trim_end_matches('/')))
        });
        let page = match found {
            Some(p) => p,
            None if strict => {
                return reply(
                    StatusCode::NOT_FOUND,
                    "text/plain; charset=utf-8",
                    "Not found.\n",
                );
            }
            None => &self.files["/index.html"],
        };
        let keep = if name.starts_with("/assets/") {
            "public, max-age=31536000, immutable"
        } else if name.starts_with("/sounds/") {
            "max-age=604800"
        } else {
            "no-cache"
        };
        let mut r = page.answer(headers);
        set(&mut r, header::CACHE_CONTROL, keep);
        if name == "/sw.js" {
            set(
                &mut r,
                header::HeaderName::from_static("service-worker-allowed"),
                "/",
            );
        }
        if method == Method::HEAD {
            *r.body_mut() = Body::empty();
        }
        r
    }
}

impl Page {
    fn answer(&self, asked: &HeaderMap) -> Reply {
        let accepts = asked
            .get(header::ACCEPT_ENCODING)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        let range = asked.get(header::RANGE).and_then(|v| v.to_str().ok());
        let (data, encoding) = match (&self.brotli, &self.gzip) {
            _ if range.is_some() => (&self.plain, ""),
            (Some(b), _) if takes(accepts, "br") => (b, "br"),
            (_, Some(g)) if takes(accepts, "gzip") => (g, "gzip"),
            _ => (&self.plain, ""),
        };
        // One tag per form, so a cache never joins pieces of two.
        let tag = if encoding.is_empty() {
            format!("\"{}\"", self.tag)
        } else {
            format!("\"{}-{encoding}\"", self.tag)
        };
        let same = asked
            .get(header::IF_NONE_MATCH)
            .and_then(|v| v.to_str().ok())
            .is_some_and(|given| {
                given
                    .split(',')
                    .map(|t| t.trim().trim_start_matches("W/"))
                    .any(|t| t == "*" || t == tag)
            });
        let whole = data.len();
        let mut r = if same {
            reply(StatusCode::NOT_MODIFIED, self.mime, "")
        } else {
            match range.map(|r| part(r, whole)) {
                Some(Some(Ok((from, to)))) => {
                    let mut r = reply(
                        StatusCode::PARTIAL_CONTENT,
                        self.mime,
                        data.slice(from..to + 1),
                    );
                    r.headers_mut().insert(
                        header::CONTENT_RANGE,
                        HeaderValue::from_str(&format!("bytes {from}-{to}/{whole}")).unwrap(),
                    );
                    r
                }
                Some(Some(Err(()))) => {
                    let mut r = reply(
                        StatusCode::RANGE_NOT_SATISFIABLE,
                        "text/plain; charset=utf-8",
                        "",
                    );
                    r.headers_mut().insert(
                        header::CONTENT_RANGE,
                        HeaderValue::from_str(&format!("bytes */{whole}")).unwrap(),
                    );
                    return r;
                }
                _ => {
                    let mut r = reply(StatusCode::OK, self.mime, data.clone());
                    // Said here, since an answer to HEAD drops the body it counts.
                    r.headers_mut()
                        .insert(header::CONTENT_LENGTH, HeaderValue::from(whole));
                    r
                }
            }
        };
        let h = r.headers_mut();
        h.insert(header::ETAG, HeaderValue::from_str(&tag).unwrap());
        h.insert(
            header::LAST_MODIFIED,
            HeaderValue::from_str(&self.changed).unwrap(),
        );
        if encoding.is_empty() {
            h.insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
        }
        if self.gzip.is_some() || self.brotli.is_some() {
            h.insert(header::VARY, HeaderValue::from_static("Accept-Encoding"));
        }
        if !encoding.is_empty() && !same {
            h.insert(
                header::CONTENT_ENCODING,
                HeaderValue::from_str(encoding).unwrap(),
            );
        }
        r
    }
}

/// Whether an `Accept-Encoding` takes `name`: named, and not with `q=0`.
pub fn takes(accepts: &str, name: &str) -> bool {
    accepts.split(',').any(|one| {
        let mut parts = one.split(';').map(str::trim);
        parts.next() == Some(name)
            && !parts.any(|p| {
                p.strip_prefix("q=")
                    .is_some_and(|q| q.parse::<f32>().unwrap_or(1.0) == 0.0)
            })
    })
}

/// The first and last byte of a `Range`, `None` for one that's ignored (several parts,
/// or not bytes), and an error for one outside the file. Safari plays sounds this way.
pub fn part(range: &str, whole: usize) -> Option<Result<(usize, usize), ()>> {
    let (from, to) = range.strip_prefix("bytes=")?.trim().split_once('-')?;
    if to.contains(',') {
        return None;
    }
    let (from, to) = if from.is_empty() {
        let last: usize = to.parse().ok()?;
        if last == 0 {
            return Some(Err(()));
        }
        (whole.saturating_sub(last), whole.checked_sub(1)?)
    } else {
        let from: usize = from.parse().ok()?;
        let to: usize = if to.is_empty() {
            usize::MAX
        } else {
            to.parse().ok()?
        };
        if to < from {
            return None;
        }
        (from, to.min(whole.saturating_sub(1)))
    };
    Some(if from >= whole {
        Err(())
    } else {
        Ok((from, to))
    })
}

fn decoded(path: &str) -> Option<String> {
    if !path.contains('%') {
        return None;
    }
    let mut out = Vec::with_capacity(path.len());
    let mut rest = path.bytes();
    while let Some(b) = rest.next() {
        if b == b'%' {
            let pair = [rest.next()?, rest.next()?];
            out.push(u8::from_str_radix(std::str::from_utf8(&pair).ok()?, 16).ok()?);
        } else {
            out.push(b);
        }
    }
    String::from_utf8(out).ok()
}

pub fn mime_of(name: &str) -> &'static str {
    match name
        .rsplit_once('.')
        .map(|(_, ext)| ext)
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "gif" => "image/gif",
        "mp4" | "m4v" => "video/mp4",
        "webm" => "video/webm",
        "mov" => "video/quicktime",
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" | "map" => "application/json",
        "webmanifest" => "application/manifest+json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "ico" => "image/x-icon",
        "ttf" => "font/ttf",
        "woff2" => "font/woff2",
        "wav" => "audio/wav",
        "mp3" => "audio/mpeg",
        "md" => "text/markdown; charset=utf-8",
        "txt" | "log" => "text/plain; charset=utf-8",
        "csv" => "text/csv; charset=utf-8",
        "pdf" => "application/pdf",
        "wasm" => "application/wasm",
        _ => "application/octet-stream",
    }
}

fn walk(
    folder: &Path,
    at: &str,
    each: &mut dyn FnMut(&str, &Path) -> std::io::Result<()>,
) -> std::io::Result<()> {
    for entry in std::fs::read_dir(folder)? {
        let entry = entry?;
        let name = format!("{at}/{}", entry.file_name().to_string_lossy());
        let kind = entry.file_type()?;
        if kind.is_dir() {
            walk(&entry.path(), &name, each)?;
        } else if kind.is_file() {
            each(&name, &entry.path())?;
        }
    }
    Ok(())
}

/// Packs what gets smaller by it, as `NAME.gz` and `NAME.br` beside it: once, when the
/// image is built, so it may take its time. Gives the bytes before and after.
pub fn pack(folder: &Path) -> std::io::Result<(usize, usize)> {
    let mut names = Vec::new();
    walk(folder, "", &mut |name, path| {
        let good = matches!(
            name.rsplit('.').next(),
            Some(
                "html"
                    | "js"
                    | "mjs"
                    | "css"
                    | "json"
                    | "webmanifest"
                    | "svg"
                    | "ttf"
                    | "wav"
                    | "md"
                    | "txt"
                    | "wasm"
                    | "map"
            )
        );
        if good {
            names.push(path.to_path_buf());
        }
        Ok(())
    })?;
    let (mut before, mut after) = (0, 0);
    for path in names {
        let plain = std::fs::read(&path)?;
        if plain.len() < PACK_FROM {
            continue;
        }
        let mut gzip = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::best());
        gzip.write_all(&plain)?;
        let gzip = gzip.finish()?;
        let mut brotli = Vec::new();
        let how = brotli::enc::BrotliEncoderParams {
            quality: 11,
            lgwin: 22,
            size_hint: plain.len(),
            ..Default::default()
        };
        brotli::BrotliCompress(&mut plain.as_slice(), &mut brotli, &how)?;
        before += plain.len();
        after += brotli.len().min(plain.len());
        for (ending, data) in [("gz", gzip), ("br", brotli)] {
            if data.len() < plain.len() {
                std::fs::write(format!("{}.{ending}", path.display()), data)?;
            }
        }
    }
    Ok((before, after))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asked(list: &[(&'static str, &str)]) -> HeaderMap {
        list.iter()
            .map(|(k, v)| (header::HeaderName::from_static(k), v.parse().unwrap()))
            .collect()
    }

    #[test]
    fn chat_media_types() {
        assert_eq!(mime_of("animated.GIF"), "image/gif");
        assert_eq!(mime_of("vacation.Mp4"), "video/mp4");
        assert_eq!(mime_of("clip.MOV"), "video/quicktime");
        assert_eq!(mime_of("demo.webm"), "video/webm");
        assert_eq!(mime_of("demo.gif.bin"), "application/octet-stream");
    }

    #[test]
    fn the_app_is_served() {
        let dir = std::env::temp_dir().join(format!("smidvi-web-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("assets")).unwrap();
        std::fs::create_dir_all(dir.join("sounds")).unwrap();
        std::fs::write(dir.join("index.html"), "<p>").unwrap();
        std::fs::write(dir.join("assets/a.js"), "let a = 1;".repeat(500)).unwrap();
        std::fs::write(dir.join("sounds/b.wav"), "0123456789").unwrap();
        pack(&dir).unwrap();
        let web = Web::load(&dir).unwrap();
        let get =
            |path: &str, h: &[(&'static str, &str)]| web.answer(&Method::GET, path, &asked(h));
        let head = |r: &Reply, name: &str| {
            r.headers()
                .get(name)
                .map(|v| v.to_str().unwrap().to_string())
                .unwrap_or_default()
        };

        for path in [
            "/",
            "/index.html",
            "/some/page",
            "/../../etc/passwd",
            "/%zz",
        ] {
            let r = get(path, &[]);
            assert_eq!(
                (r.status(), head(&r, "content-type").as_str()),
                (StatusCode::OK, "text/html; charset=utf-8"),
                "{path}"
            );
            assert_eq!(head(&r, "cache-control"), "no-cache");
        }
        for path in [
            "/assets/old.js",
            "/assets/a.js.br",
            "/sounds/x.wav",
            "/manifest.webmanifest",
        ] {
            assert_eq!(get(path, &[]).status(), StatusCode::NOT_FOUND, "{path}");
        }
        assert_eq!(
            web.answer(&Method::POST, "/", &HeaderMap::new()).status(),
            StatusCode::METHOD_NOT_ALLOWED
        );

        let r = get(
            "/assets/a.js",
            &[("accept-encoding", "gzip, deflate, br, zstd")],
        );
        assert_eq!(
            (
                head(&r, "content-encoding").as_str(),
                head(&r, "vary").as_str()
            ),
            ("br", "Accept-Encoding")
        );
        assert!(head(&r, "cache-control").contains("immutable"));
        let again = get(
            "/assets/a.js",
            &[
                ("accept-encoding", "br"),
                ("if-none-match", &format!("W/{}", head(&r, "etag"))),
            ],
        );
        assert_eq!(again.status(), StatusCode::NOT_MODIFIED);
        assert_eq!(
            head(
                &get("/assets/a.js", &[("accept-encoding", "gzip, br;q=0")]),
                "content-encoding"
            ),
            "gzip"
        );
        assert_eq!(head(&get("/assets/a.js", &[]), "content-encoding"), "");

        let r = get("/sounds/b.wav", &[("range", "bytes=0-1")]);
        assert_eq!(
            (r.status(), head(&r, "content-range").as_str()),
            (StatusCode::PARTIAL_CONTENT, "bytes 0-1/10")
        );
        assert_eq!(
            get("/sounds/b.wav", &[("range", "bytes=10-")]).status(),
            StatusCode::RANGE_NOT_SATISFIABLE
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn ranges() {
        assert_eq!(part("bytes=0-", 10), Some(Ok((0, 9))));
        assert_eq!(part("bytes=-3", 10), Some(Ok((7, 9))));
        assert_eq!(part("bytes=-30", 10), Some(Ok((0, 9))));
        assert_eq!(part("bytes=2-99", 10), Some(Ok((2, 9))));
        assert_eq!(part("bytes=-0", 10), Some(Err(())));
        for ignored in ["bytes=0-1,3-4", "bytes=5-2", "items=0-1", "bytes=x-"] {
            assert_eq!(part(ignored, 10), None, "{ignored}");
        }
    }

    #[test]
    fn the_service_worker_is_served_from_the_root_without_cache() {
        let dir = std::env::temp_dir().join(format!("smidvi-web-sw-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("index.html"), "<p>").unwrap();
        std::fs::write(
            dir.join("sw.js"),
            "self.addEventListener('push', () => {});",
        )
        .unwrap();
        let web = Web::load(&dir).unwrap();
        let r = web.answer(&Method::GET, "/sw.js", &HeaderMap::new());
        let head = |name: &str| {
            r.headers()
                .get(name)
                .map(|v| v.to_str().unwrap().to_string())
                .unwrap_or_default()
        };
        assert_eq!(r.status(), StatusCode::OK);
        assert_eq!(head("content-type"), "text/javascript; charset=utf-8");
        assert_eq!(head("cache-control"), "no-cache");
        assert_eq!(head("service-worker-allowed"), "/");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn extensionless_names_are_octet_stream() {
        assert_eq!(mime_of("pdf"), "application/octet-stream");
        assert_eq!(mime_of("html"), "application/octet-stream");
        assert_eq!(mime_of("gif"), "application/octet-stream");
        assert_eq!(mime_of("report.pdf"), "application/pdf");
        assert_eq!(mime_of("clip.MP4"), "video/mp4");
    }
}
