// The Python binding only constructs TensorRT handles. Frame data stays in Rust/CUDA.
#[allow(dead_code, unsafe_op_in_unsafe_fn)]
mod gpu {
    include!("../../../tools/gpu.rs");
    api! {"nvcuda";fn cuStreamCreate(s:*mut Ptr,flags:u32)->i32;}
    pub fn stream() -> u64 {
        let mut s = null_mut();
        unsafe { ok(cuStreamCreate(&mut s, 0)) };
        s as u64
    }
    pub fn upload(p: u64, b: &[u8]) {
        unsafe { ok(cuMemcpyHtoD_v2(p, b.as_ptr().cast(), b.len())) }
    }
    pub fn download(p: u64, b: &mut [u8]) {
        unsafe { ok(cuMemcpyDtoH_v2(b.as_mut_ptr().cast(), p, b.len())) }
    }
}
use pyo3::{prelude::*, types::PyBytes};
use std::{
    fs,
    io::{Read, Write},
    net::TcpListener,
    time::{Duration, Instant},
};
use tungstenite::{
    Message, accept_hdr_with_config,
    handshake::server::{Request, Response},
    protocol::WebSocketConfig,
};
const IN: usize = 640 * 360 * 4;
const OUT: usize = 1920 * 1080 * 3 / 2;
type Result20<T> = Result<T, Box<dyn std::error::Error>>;
fn serve(
    mut infer: impl FnMut(&[u8], &mut [u8], bool) -> Result20<usize>,
    token: &str,
    port: u16,
) -> Result20<()> {
    let listener = TcpListener::bind(("127.0.0.1", port))?;
    println!("StreamSharp ready on loopback {port}");
    std::io::stdout().flush()?;
    // Accept and diagnose other tabs even while the single GPU worker is occupied.
    let (incoming, sessions) = std::sync::mpsc::sync_channel(0);
    let token = token.to_owned();
    std::thread::spawn(move || {
        for conn in listener.incoming() {
            let Ok(s) = conn else { continue };
            let _ = s.set_nodelay(true);
            #[cfg(windows)]
            {
                use std::os::windows::io::AsRawSocket;
                #[link(name = "ws2_32")]
                unsafe extern "system" {
                    fn setsockopt(s: usize, level: i32, opt: i32, val: *const i32, len: i32)
                    -> i32;
                }
                // Reserve space for one complete frame in each direction on loopback.
                for (option, size) in [(0x1001, 4 << 20), (0x1002, 1 << 20)] {
                    if unsafe { setsockopt(s.as_raw_socket() as usize, 0xffff, option, &size, 4) }
                        != 0
                    {
                        eprintln!("Using default socket buffer");
                    }
                }
            }
            if s.set_read_timeout(Some(Duration::from_secs(2))).is_err()
                || s.set_write_timeout(Some(Duration::from_secs(3))).is_err()
            {
                continue;
            }
            let mut detail_v1 = false;
            let auth = |req: &Request, resp: Response| {
                let host = req.headers().get("host").and_then(|x| x.to_str().ok());
                let origin = req
                    .headers()
                    .get("origin")
                    .and_then(|x| x.to_str().ok())
                    .unwrap_or("");
                detail_v1 = port == 48739 && req.uri().path() == "/detail-v1";
                if host == Some(format!("127.0.0.1:{port}").as_str())
                    && origin.starts_with("chrome-extension://")
                    && (detail_v1 || req.uri().path() == format!("/{token}"))
                {
                    Ok(resp)
                } else {
                    eprintln!(
                        "Rejected handshake on {port}. Check extension version, origin and pairing."
                    );
                    Err(Response::builder().status(403).body(None).unwrap())
                }
            };
            let config = WebSocketConfig {
                max_frame_size: Some(IN + 8),
                max_message_size: Some(IN + 8),
                ..Default::default()
            };
            let Ok(mut ws) = accept_hdr_with_config(s, auth, Some(config)) else {
                continue;
            };
            if detail_v1 {
                // Keep the private capability out of URLs and browser error logs.
                if !matches!(ws.read(),Ok(Message::Text(ref key)) if key==&token) {
                    eprintln!(
                        "Live Detail pairing mismatch. Reload the extension from this installation."
                    );
                    let _ = ws.send(Message::Text("pairing".into()));
                    let _ = ws.close(None);
                    continue;
                }
            }
            if ws
                .get_ref()
                .set_read_timeout(Some(Duration::from_secs(30)))
                .is_err()
            {
                continue;
            }
            match incoming.try_send((ws, detail_v1)) {
                Ok(()) => {}
                Err(std::sync::mpsc::TrySendError::Full((mut client, modern))) => {
                    eprintln!(
                        "Port {port} in use by another session. Disable enhancement in the other tab."
                    );
                    if modern {
                        let _ = client.send(Message::Text("busy".into()));
                    }
                    let _ = client.close(None);
                }
                Err(std::sync::mpsc::TrySendError::Disconnected(_)) => break,
            }
        }
    });
    for (mut ws, modern) in sessions {
        if modern && ws.send(Message::Text("ready".into())).is_err() {
            continue;
        }
        println!("Extension connected on {port}");
        let mut stats = vec![];
        let socket = ws.get_ref().try_clone()?;
        let (tx, rx) = std::sync::mpsc::sync_channel::<Vec<u8>>(1);
        let sender = std::thread::spawn(move || {
            let mut writer = tungstenite::WebSocket::from_raw_socket(
                socket,
                tungstenite::protocol::Role::Server,
                None,
            );
            for result in rx {
                if writer.send(Message::Binary(result)).is_err() {
                    break;
                }
            }
        });
        while let Ok(msg) = ws.read() {
            let Message::Binary(b) = msg else { break };
            if b.is_empty() {
                continue;
            }
            if b.len() != IN + 8 {
                break;
            }
            let start = Instant::now();
            let mut result = vec![0u8; OUT + 8];
            result[..8].copy_from_slice(&b[..8]);
            let written = match infer(&b[8..], &mut result[8..], stats.is_empty() || b[4] != 0) {
                Ok(n) => n,
                Err(e) => {
                    eprintln!("Frame processing failed on {port}: {e}");
                    break;
                }
            };
            result.truncate(written + 8);
            stats.push(start.elapsed().as_secs_f64() * 1000.);
            if tx.send(result).is_err() {
                break;
            }
        }
        drop(tx);
        let _ = sender.join();
        report(stats);
        println!("Extension disconnected. Listening on {port}");
    }
    Ok(())
}
fn report(mut ms: Vec<f64>) {
    if ms.is_empty() {
        return;
    }
    ms.sort_by(f64::total_cmp);
    println!(
        "{} frames, processing median {:.2} ms p95 {:.2} ms",
        ms.len(),
        ms[ms.len() / 2],
        ms[ms.len() * 95 / 100]
    );
}
fn main() -> Result20<()> {
    let mode = std::env::args().nth(1).unwrap_or_default();
    if mode == "init" {
        let token = format!("{:032x}", rand::random::<u128>());
        fs::write("target/trt20.key", &token)?;
        fs::write(
            "extension/trt-key.js",
            format!("globalThis.streamSharpKey='{token}'"),
        )?;
        return Ok(());
    }
    if mode == "detail" {
        let token = fs::read_to_string("target/trt20.key")?;
        if token.len() != 32 {
            return Err("Pair extension first".into());
        }
        let pipeline = Python::with_gil(|py| -> PyResult<_> {
            Ok(py.import("detail_live")?.getattr("Live")?.call0()?.unbind())
        })?;
        // Release the GIL during WebSocket I/O so reconstruction can run between frames.
        return serve(
            |src, dst, reset| {
                Python::with_gil(|py| -> PyResult<usize> {
                    let data =
                        pipeline.call_method1(py, "frame", (PyBytes::new(py, src), reset))?;
                    let bytes = data.bind(py).downcast::<PyBytes>()?.as_bytes();
                    if !matches!(bytes.len(), 1 | 230401 | 2304001) {
                        return Err(pyo3::exceptions::PyValueError::new_err(
                            "Invalid detail frame",
                        ));
                    }
                    dst[..bytes.len()].copy_from_slice(bytes);
                    Ok(bytes.len())
                })
                .map_err(Into::into)
            },
            &token,
            48739,
        );
    }
    let dev = gpu::Device::new(include_str!("frame.cu"));
    let (prep, finish) = (dev.kernel("prepare"), dev.kernel("finish"));
    let raw = gpu::alloc(IN / 4);
    let input = gpu::alloc(3 * 360 * 640 / 2);
    let output = gpu::alloc(48 * 360 * 640 / 2);
    let dst = gpu::alloc(OUT / 4);
    let stream = gpu::stream();
    Python::with_gil(|py| -> Result20<()> {
        let trt = py.import("tensorrt_bindings")?;
        let logger = trt.getattr("Logger")?.call0()?;
        let rt = trt.getattr("Runtime")?.call1((logger.clone(),))?;
        let data = fs::read("target/general20.plan")?;
        let eng = rt.call_method1("deserialize_cuda_engine", (PyBytes::new(py, &data),))?;
        let ctx = eng.call_method0("create_execution_context")?;
        for (name, p) in [("rgb", input), ("residual", output)] {
            if !ctx
                .call_method1("set_tensor_address", (name, p))?
                .is_truthy()?
            {
                return Err("Invalid binding".into());
            }
        }
        let infer = |src: &[u8], buf: &mut [u8]| -> Result20<()> {
            gpu::upload(raw, src);
            prep.run(640 * 360 / 128, &mut [raw, input]);
            // A blocking CUDA stream synchronizes with the legacy default stream.
            if !ctx
                .call_method1("execute_async_v3", (stream,))?
                .is_truthy()?
            {
                return Err("TensorRT failed".into());
            }
            finish.run(960 * 540 / 128, &mut [raw, output, dst]);
            gpu::download(dst, buf);
            Ok(())
        };
        let mut src = vec![0u8; IN];
        let mut buf = vec![0u8; OUT];
        for _ in 0..8 {
            infer(&src, &mut buf)?
        }
        if mode == "serve" {
            let token = fs::read_to_string("target/trt20.key")?;
            if token.len() != 32 {
                return Err("Pair extension first".into());
            }
            serve(|x, y, _| infer(x, y).map(|_| OUT), &token, 48738)?;
        } else if mode == "clip" {
            let mut f = fs::File::open("target/source20.rgba")?;
            let mut dest = fs::File::create("target/result20.i420")?;
            let mut times = vec![];
            for _ in 0..150 {
                f.read_exact(&mut src)?;
                let start = Instant::now();
                infer(&src, &mut buf)?;
                times.push(start.elapsed().as_secs_f64() * 1000.);
                dest.write_all(&buf)?;
            }
            report(times);
        } else {
            return Err("Use init, serve or clip".into());
        }
        Ok(())
    })
}
