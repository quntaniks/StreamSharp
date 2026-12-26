use std::{
    env, fs,
    io::{self, BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    path::PathBuf,
    process::Command,
    sync::mpsc,
    thread,
    time::Duration,
};
fn err(msg: &str) -> io::Error {
    io::Error::other(msg)
}
fn handle(
    mut s: TcpStream,
    tx: &mpsc::SyncSender<Vec<u8>>,
    rx: &mut Option<mpsc::Receiver<Vec<u8>>>,
    key: &mut String,
    app: &PathBuf,
    profile: &PathBuf,
) -> io::Result<()> {
    s.set_read_timeout(Some(Duration::from_secs(3)))?;
    let mut r = BufReader::new(&mut s);
    let mut h = String::new();
    while !h.ends_with("\r\n\r\n") {
        if r.by_ref().take(8192).read_line(&mut h)? == 0 || h.len() > 8192 {
            return Err(err("invalid request"));
        }
    }
    let mut a = h.split_whitespace();
    let method = a.next().unwrap_or("");
    let path = a.next().unwrap_or("");
    if method == "GET" && !key.is_empty() && path == format!("/{key}.webm") {
        let stream = rx.take().ok_or(err("player already connected"))?;
        thread::spawn(move || {
            let mut pump = || -> io::Result<()> {
                s.set_write_timeout(Some(Duration::from_secs(5)))?;
                s.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: video/webm\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n")?;
                while let Ok(chunk) = stream.recv_timeout(Duration::from_secs(12)) {
                    s.write_all(&chunk)?;
                }
                Ok(())
            };
            let _ = pump();
            println!("Stream closed");
            std::process::exit(0);
        });
        return Ok(());
    }
    let headers = h.to_ascii_lowercase();
    let header = |k: &str| {
        headers
            .lines()
            .find_map(|l| l.strip_prefix(k))
            .unwrap_or("")
            .trim()
    };
    if method != "POST"
        || header("host:") != "127.0.0.1:48737"
        || !header("origin:").starts_with("chrome-extension://")
        || header("content-type:") != "video/webm"
    {
        return Err(err("extension only"));
    }
    let id = path.trim_start_matches('/');
    if id.len() != 32
        || !id.bytes().all(|c| c.is_ascii_hexdigit())
        || (!key.is_empty() && id != key)
    {
        return Err(err("invalid session"));
    }
    let n = header("content-length:").parse::<usize>().unwrap_or(0);
    if !(1..=4194304).contains(&n) {
        return Err(err("chunk size"));
    }
    let mut buf = vec![0; n];
    r.read_exact(&mut buf)?;
    if key.is_empty() {
        if !buf.starts_with(&[26, 69, 223, 163]) {
            return Err(err("start a new stream"));
        }
        let mut player = Command::new(app.join("veyra_qml_ui.exe"));
        player
            .current_dir(app)
            .env("VEYRA_LOG_FILE", profile.join("live.log"))
            .arg("--data-dir")
            .arg(profile)
            .args(["--ipc-name", "StreamSharpLive3070"]);
        if let Ok(t) = env::var("SS_TEST_MS") {
            player.args(["--exit-after", &t]);
        }
        let mut child = player
            .arg(format!("http://127.0.0.1:48737/{id}.webm"))
            .spawn()?;
        thread::spawn(move || {
            let _ = child.wait();
        });
        key.push_str(id);
        println!("Player started");
    }
    tx.try_send(buf).map_err(|_| err("stream queue full"))?;
    s.write_all(b"HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n")
}
fn main() -> io::Result<()> {
    let app =
        PathBuf::from(env::var_os("VEYRA_APP").ok_or(err("Set VEYRA_APP"))?).canonicalize()?;
    if !app.join("veyra_qml_ui.exe").is_file() {
        return Err(err("Missing Veyra 2.2.7"));
    }
    let listener = TcpListener::bind("127.0.0.1:48737")?;
    let profile = env::temp_dir().join(format!(
        "streamsharp-live-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis()
    ));
    fs::create_dir(&profile)?;
    fs::write(profile.join("presets.v1"), include_bytes!("live.v1"))?;
    fs::write(
        profile.join("qml-preferences.v1.json"),
        format!(
            r#"{{"recordMic":false,"recordAudio":false,"recordBitrateMbps":40,"recordDir":"{}"}}"#,
            profile.to_string_lossy().replace(char::from(92), "/")
        ),
    )?;
    println!("Ready {}", profile.display());
    let (tx, rx) = mpsc::sync_channel(80);
    let mut rx = Some(rx);
    let mut key = String::new();
    for sock in listener.incoming() {
        if let Err(e) = handle(sock?, &tx, &mut rx, &mut key, &app, &profile) {
            eprintln!("{e}")
        }
    }
    Ok(())
}
