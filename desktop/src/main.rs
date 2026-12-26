#![cfg_attr(windows, windows_subsystem = "windows")]
use std::{
    env,
    io::{self, Read, Write},
    net::{TcpListener, TcpStream},
    path::PathBuf,
    process::Command,
    time::{Duration, Instant},
};

const HOST: &str = "127.0.0.1:48736";
const HTML: &[u8] = include_bytes!("../../ui/index.html");
const WASM: &[u8] = include_bytes!("../../extension/core_bg.wasm");
const CLIP: &[u8] = include_bytes!("../../ui/lake.mp4");
fn send(
    stream: &mut TcpStream,
    status: &str,
    mime: &str,
    extra: &str,
    bytes: &[u8],
) -> io::Result<()> {
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: {mime}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nContent-Security-Policy: default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; media-src 'self' blob:; frame-ancestors 'none'; object-src 'none'\r\n{extra}Connection: close\r\n\r\n",
        bytes.len()
    )?;
    stream.write_all(bytes)
}
fn parse_preset(s: &str) -> Option<[u8; 3]> {
    let values: Vec<_> = s
        .split(',')
        .map(str::parse::<u8>)
        .collect::<Result<_, _>>()
        .ok()?;
    match values.as_slice() {
        [a, b, m] if *a <= 100 && *b <= 100 && *m <= 1 => Some([*a, *b, *m]),
        _ => None,
    }
}
struct App {
    preset: [u8; 3],
    last: Instant,
    started: bool,
    closed: bool,
    token: String,
}
impl App {
    fn handle(&mut self, mut conn: TcpStream) -> io::Result<()> {
        conn.set_nonblocking(false)?;
        conn.set_read_timeout(Some(Duration::from_millis(700)))?;
        conn.set_write_timeout(Some(Duration::from_secs(2)))?;
        let mut req = [0; 8192];
        let mut n = 0;
        while n < req.len() {
            let got = conn.read(&mut req[n..])?;
            if got == 0 {
                return Ok(());
            }
            n += got;
            if req[..n].windows(4).any(|w| w == b"\r\n\r\n") {
                break;
            }
        }
        let s = String::from_utf8_lossy(&req[..n]);
        let header = |key: &str| {
            s.lines()
                .filter_map(|line| line.split_once(':'))
                .find(|(k, _)| k.eq_ignore_ascii_case(key))
                .map(|(_, v)| v.trim())
                .unwrap_or("")
        };
        let mut request = s.lines().next().unwrap_or("").split_whitespace();
        let method = request.next().unwrap_or("");
        let path = request.next().unwrap_or("");
        if header("host") != HOST {
            return Ok(());
        }
        if path == "/favicon.ico" {
            return send(&mut conn, "204 No Content", "image/x-icon", "", &[]);
        }
        if method == "GET" && path == "/preset" {
            let [a, b, m] = self.preset;
            return send(
                &mut conn,
                "200 OK",
                "application/json",
                "",
                format!("[{a},{b},{m}]").as_bytes(),
            );
        }
        let path = path.strip_prefix(&self.token).unwrap_or("invalid");
        if method == "POST"
            && header("origin") == format!("http://{HOST}")
            && let Some(value) = path.strip_prefix("pulse/")
            && let Some(preset) = parse_preset(value)
        {
            self.preset = preset;
            self.last = Instant::now();
            self.started = true;
            self.closed = false;
            return send(&mut conn, "204 No Content", "text/plain", "", &[]);
        }
        if method == "POST" && path == "close" && header("origin") == format!("http://{HOST}") {
            self.closed = true;
            self.last = Instant::now();
            return send(&mut conn, "204 No Content", "text/plain", "", &[]);
        }
        if method != "GET" {
            return send(&mut conn, "405 Method Not Allowed", "text/plain", "", &[]);
        }
        let (mime, body): (&str, &[u8]) = match path {
            "" | "?cpu" => ("text/html; charset=utf-8", HTML),
            "style.css" => ("text/css", include_bytes!("../../ui/style.css")),
            "app.js" => ("text/javascript", include_bytes!("../../ui/app.js")),
            "core.js" => ("text/javascript", include_bytes!("../../extension/core.js")),
            "player.js" => (
                "text/javascript",
                include_bytes!("../../extension/player.js"),
            ),
            "core_bg.wasm" => ("application/wasm", WASM),
            "lake.mp4" => {
                if let Some(start) = header("range")
                    .strip_prefix("bytes=")
                    .and_then(|s| s.split('-').next())
                    .and_then(|s| s.parse::<usize>().ok())
                    .filter(|i| *i < CLIP.len())
                {
                    return send(
                        &mut conn,
                        "206 Partial Content",
                        "video/mp4",
                        &format!(
                            "Accept-Ranges: bytes\r\nContent-Range: bytes {start}-{}/{}\r\n",
                            CLIP.len() - 1,
                            CLIP.len()
                        ),
                        &CLIP[start..],
                    );
                }
                ("video/mp4", CLIP)
            }
            _ => {
                return send(
                    &mut conn,
                    "404 Not Found",
                    "text/plain",
                    "",
                    "StreamSharp".as_bytes(),
                );
            }
        };
        send(&mut conn, "200 OK", mime, "", body)
    }
}
mod offline;
fn main() -> io::Result<()> {
    let args: Vec<_> = env::args().collect();
    if args.get(1).is_some_and(|s| s == "--x4plus") {
        return offline::batch(&args);
    }
    let listener = match TcpListener::bind(HOST) {
        Ok(l) => l,
        Err(e) => {
            #[cfg(windows)]
            {
                let _ = Command::new("msg.exe")
                    .args([
                        "/time:5",
                        &env::var("USERNAME").unwrap_or_default(),
                        "StreamSharp is already open or port 48736 is busy.",
                    ])
                    .spawn();
            }
            return Err(e);
        }
    };
    listener.set_nonblocking(true)?;
    use std::hash::{BuildHasher, RandomState};
    let token = format!(
        "/{:016x}{:016x}/",
        RandomState::new().hash_one(1),
        RandomState::new().hash_one(2)
    );
    let suffix = if env::args().any(|arg| arg == "--cpu") {
        "?cpu"
    } else {
        ""
    };
    let url = format!("http://{HOST}{token}{suffix}");
    let test = env::args().any(|a| a == "--test-server");
    if test {
        println!("{url}");
        io::stdout().flush()?;
    } else {
        let browser = ["ProgramFiles(x86)", "ProgramFiles", "LOCALAPPDATA"]
            .iter()
            .filter_map(env::var_os)
            .flat_map(|root| {
                [
                    "Microsoft/Edge/Application/msedge.exe",
                    "Google/Chrome/Application/chrome.exe",
                ]
                .map(|file| PathBuf::from(&root).join(file))
            })
            .find(|p| p.is_file())
            .ok_or_else(|| io::Error::other("Install Edge or Chrome"))?;
        let profile = PathBuf::from(env::var_os("LOCALAPPDATA").unwrap_or_default())
            .join("StreamSharp/Player");
        Command::new(browser)
            .arg(format!("--app={url}"))
            .arg(format!("--user-data-dir={}", profile.display()))
            .args([
                "--no-first-run",
                "--no-default-browser-check",
                "--window-size=1290,825",
            ])
            .spawn()?;
    }
    let mut app = App {
        token,
        preset: [65, 35, 1],
        last: Instant::now(),
        started: false,
        closed: false,
    };
    while app.last.elapsed()
        < Duration::from_secs(if app.closed {
            2
        } else if app.started {
            150
        } else {
            60
        })
    {
        match listener.accept() {
            Ok((socket, _)) => {
                let _ = app.handle(socket);
            }
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(12))
            }
            Err(e) => return Err(e),
        }
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn validate() {
        assert_eq!(parse_preset("65,30,1"), Some([65, 30, 1]));
        for bad in ["101,0,0", "1,2,3", "0,0,1,2", "a,b,c"] {
            assert!(parse_preset(bad).is_none())
        }
    }
}
