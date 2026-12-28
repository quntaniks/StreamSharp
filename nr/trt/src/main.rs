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
fn serve(mut infer: impl FnMut(&[u8], &mut [u8]) -> Result20<()>, token: &str) -> Result20<()> {
    let listener = TcpListener::bind("127.0.0.1:48738")?;
    println!("TensorRT ready on loopback");
    std::io::stdout().flush()?;
    for conn in listener.incoming() {
        let s = conn?;
        s.set_nodelay(true)?;
        #[cfg(windows)]
        {
            use std::os::windows::io::AsRawSocket;
            #[link(name = "ws2_32")]
            unsafe extern "system" {
                fn setsockopt(s: usize, level: i32, opt: i32, val: *const i32, len: i32) -> i32;
            }
            // Reserve space for one complete frame in each direction on loopback.
            for (option, size) in [(0x1001, 4 << 20), (0x1002, 1 << 20)] {
                if unsafe { setsockopt(s.as_raw_socket() as usize, 0xffff, option, &size, 4) } != 0 {
                    eprintln!("Using default socket buffer");
                }
            }
        }
        s.set_read_timeout(Some(Duration::from_secs(10)))?;
        s.set_write_timeout(Some(Duration::from_secs(3)))?;
        let auth = |req: &Request, resp: Response| {
            let host = req.headers().get("host").and_then(|x| x.to_str().ok());
            let origin = req
                .headers()
                .get("origin")
                .and_then(|x| x.to_str().ok())
                .unwrap_or("");
            if host == Some("127.0.0.1:48738")
                && origin.starts_with("chrome-extension://")
                && req.uri().path() == format!("/{token}")
            {
                Ok(resp)
            } else {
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
            infer(&b[8..], &mut result[8..])?;
            stats.push(start.elapsed().as_secs_f64() * 1000.);
            if tx.send(result).is_err() {
                break;
            }
        }
        drop(tx);
        let _ = sender.join();
        report(stats);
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
            serve(infer, &token)?;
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
