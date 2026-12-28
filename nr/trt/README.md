# StreamSharp 0.20 local TensorRT mode

Build the extension as described in the [project README](../../README.md), then follow the companion build steps below. Leave the companion running while watching. Wait for "TensorRT ready on loopback". Open chrome://extensions, enable Developer mode, load the unpacked extension folder, then refresh the YouTube watch page. Choose 360p on a 16:9 video, choose Real-ESRGAN · TensorRT FP16 in StreamSharp and enable it. Close the console to stop. Keep the paired extension private.

## Pipeline

Mode 13 accepts 640 × 360 SDR only. The video element supplies the audio and decoded frames. Chrome sends RGBA frames through an extension iframe to a paired loopback WebSocket. The Rust host uses NVIDIA TensorRT through PyO3, with CUDA kernels for packing, pixel shuffle, area reduction from 4× to 3×, adaptive source blending and BT.709 I420 output. Chrome draws a 1920 × 1080 overlay. There is no frame interpolation or audio delay compensation. The overlay drops stale frames and falls back to the player on a stall. The model processes frames independently and can smooth skin or invent unstable fine detail.

## Local rebuild

From the repository root with Python 3.12, PyTorch 2.6 cu124, NumPy, NVIDIA TensorRT 10.10.0.31 CUDA 12 bindings and libraries, CUDA NVRTC and the Rust toolchain available, use the following steps.

1. Save [realesr-general-x4v3.pth](https://github.com/xinntao/Real-ESRGAN/releases/tag/v0.2.5.0) as target/general20.pth. The compiler checks its SHA-256. Run python nr/trt/build_engine.py with assertions enabled to compile for the local GPU and compare residuals against FP32.
2. Run cargo build --release --locked --manifest-path nr/trt/Cargo.toml --target-dir target/trtbin. Ensure the Python DLL, TensorRT and CUDA libraries are on PATH.
3. For a fresh install only, run target/trtbin/release/streamsharp-trt.exe init. This replaces the pairing key in target/trt20.key and extension/trt-key.js. Reload the paired extension after any key change.
4. Run target/trtbin/release/streamsharp-trt.exe serve. The optional clip subcommand processes exactly 150 consecutive 640 × 360 RGBA frames from target/source20.rgba into target/result20.i420 using the same inference path as live mode.
