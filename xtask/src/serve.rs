//! `cargo xtask serve`: a minimal static HTTP server for `dist/web/`, reachable from the local network so that an
//! iPad can open the app. Development only: plain HTTP, so browsers give the page WebGL2, not WebGPU
//! (journal/D-002).

use anyhow::{Context as _, Result};
use std::io::{self, BufRead as _, BufReader, Write as _};
use std::net::{IpAddr, TcpListener, TcpStream, UdpSocket};
use std::path::{Component, Path, PathBuf};
use std::{fs, thread};

/// The default port, away from the usual 8000 and 8080 that other tools take.
pub(crate) const DEFAULT_PORT: u16 = 8642;

/// Serves `dir` on every interface until interrupted.
pub(crate) fn run(dir: &Path, port: u16) -> Result<()> {
    let listener = TcpListener::bind(("0.0.0.0", port))
        .with_context(|| format!("cannot listen on port {port}"))?;
    eprintln!("==> serving {} (Ctrl-C to stop)", dir.display());
    eprintln!("    http://localhost:{port}/");
    if let Some(address) = lan_address() {
        eprintln!("    http://{address}:{port}/  (from a tablet on the same network)");
    }
    for stream in listener.incoming().flatten() {
        let dir = dir.to_owned();
        thread::spawn(move || {
            if let Err(error) = answer(stream, &dir) {
                eprintln!("    {error}");
            }
        });
    }
    Ok(())
}

/// Reads one request and answers it, then closes the connection.
fn answer(stream: TcpStream, dir: &Path) -> io::Result<()> {
    let mut reader = BufReader::new(stream);
    let mut request_line = String::new();
    reader.read_line(&mut request_line)?;
    // Drain the headers; nothing in them changes the answer.
    let mut header = String::new();
    while reader.read_line(&mut header)? > 2 {
        header.clear();
    }
    let mut stream = reader.into_inner();

    let mut parts = request_line.split_whitespace();
    let (method, target) = (parts.next().unwrap_or(""), parts.next().unwrap_or("/"));
    if method != "GET" && method != "HEAD" {
        return respond(
            &mut stream,
            "405 Method Not Allowed",
            "text/plain",
            b"method not allowed",
            true,
        );
    }
    let Some(path) = resolve(dir, target) else {
        return respond(
            &mut stream,
            "404 Not Found",
            "text/plain",
            b"not found",
            true,
        );
    };
    let body = fs::read(&path)?;
    respond(
        &mut stream,
        "200 OK",
        content_type(&path),
        &body,
        method == "GET",
    )
}

fn respond(
    stream: &mut TcpStream,
    status: &str,
    kind: &str,
    body: &[u8],
    with_body: bool,
) -> io::Result<()> {
    // `no-store`: a rebuilt wasm must never meet a cached page.
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-store\r\n\
         Connection: close\r\n\r\n",
        body.len()
    )?;
    if with_body {
        stream.write_all(body)?;
    }
    stream.flush()
}

/// The file a request target names inside `dir`, or `None` if it leaves `dir` or names no file. A directory
/// gives its `index.html`; the query string is ignored.
fn resolve(dir: &Path, target: &str) -> Option<PathBuf> {
    let path = target.split(['?', '#']).next()?.trim_start_matches('/');
    let relative = Path::new(path);
    if relative
        .components()
        .any(|part| !matches!(part, Component::Normal(_)))
    {
        return None;
    }
    let mut file = dir.join(relative);
    if file.is_dir() {
        file.push("index.html");
    }
    file.is_file().then_some(file)
}

/// The media type browsers need; `application/wasm` matters, streaming compilation requires it.
fn content_type(path: &Path) -> &'static str {
    match path.extension().and_then(|extension| extension.to_str()) {
        Some("html") => "text/html; charset=utf-8",
        Some("js") => "text/javascript; charset=utf-8",
        Some("wasm") => "application/wasm",
        Some("json") => "application/json",
        Some("css") => "text/css; charset=utf-8",
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("svg") => "image/svg+xml",
        Some("glb") => "model/gltf-binary",
        _ => "application/octet-stream",
    }
}

/// This machine's address on the local network: the one the system would use to leave it. No packet is sent.
fn lan_address() -> Option<IpAddr> {
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("192.0.2.1:80").ok()?;
    Some(socket.local_addr().ok()?.ip())
}

#[cfg(test)]
mod tests {
    use super::{content_type, resolve};
    use std::fs;
    use std::path::Path;

    #[test]
    fn requests_stay_inside_the_directory() {
        let dir = std::env::temp_dir().join(format!("h3d-serve-test-{}", std::process::id()));
        fs::create_dir_all(dir.join("sub")).unwrap();
        fs::write(dir.join("index.html"), "x").unwrap();
        fs::write(dir.join("sub").join("a.wasm"), "x").unwrap();

        assert_eq!(resolve(&dir, "/"), Some(dir.join("index.html")));
        assert_eq!(
            resolve(&dir, "/sub/a.wasm?v=2"),
            Some(dir.join("sub").join("a.wasm"))
        );
        assert_eq!(resolve(&dir, "/../Cargo.toml"), None);
        assert_eq!(resolve(&dir, "/sub/../index.html"), None);
        assert_eq!(resolve(&dir, "/missing.js"), None);
        assert_eq!(
            resolve(&dir, "/sub"),
            None,
            "a directory without index.html is not a file"
        );

        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn wasm_has_its_media_type() {
        assert_eq!(
            content_type(Path::new("home3d_bg.wasm")),
            "application/wasm"
        );
        assert_eq!(
            content_type(Path::new("index.html")),
            "text/html; charset=utf-8"
        );
        assert_eq!(
            content_type(Path::new("README")),
            "application/octet-stream"
        );
    }
}
