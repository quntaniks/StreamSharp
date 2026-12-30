# StreamSharp 0.21 • 480p reconstruction

Load the built extension folder in Chrome and choose **Polyphase · 480p to 1080p** on an 854 × 480 SDR YouTube watch page. This mode runs entirely in WebGL 2, using I420 or NV12 decoded video. The original player controls timing and audio. No companion is needed.

## Training and reproduction

This is a spatial model. It learns 1,440 luma filters with 36 taps each. The choice depends on edge direction and the horizontal and vertical sampling phases. CUDA accumulates regularized least squares statistics on a GeForce RTX 3070 and Rust solves the systems with a Lanczos prior and a constant-intensity constraint. Motion clips contribute individual frames. There is no optical flow, temporal filtering or frame interpolation.

The local target/v21 folder holds the private working files. Training used 51 frames, sampled at 15,107,658 positions. [HDTF](https://huggingface.co/datasets/mortal9826/HDTF_videos) sources were AnnWagner and CoryGardner, using the first 14 frames sampled every fifth frame from each. [UVG](https://huggingface.co/datasets/Boriskovich/UVG) sources were Beauty, Jockey and ReadySteadyGo, sampled at indices 30, 110, 215, 300, 390, 470 and 555, plus frame zero for Beauty and Jockey. The raw files use the sequence name followed by the index and .yuv, with no number for frame zero.

Test data was kept separate. BillCassidy.mkv supplies 120 frames. [HEVC Class B BasketballDrive](https://huggingface.co/datasets/sjcalan/HEVC) supplies frames 0–29 as basket0.yuv through basket9.yuv, three consecutive frames per file.

1. With the sources in target/v21, run tools/pairs21.ps1 from the repo root with PowerShell 7 and FFmpeg. The input is 8-bit 1920 × 1080 YUV420 downsampled to 854 × 480 by FFmpeg Lanczos, without intermediate compression.
2. Run rustc --edition 2021 -O tools/poly21.rs -o target/v21/poly.exe with the Windows GNU Rust toolchain. Run poly.exe inside target/v21 with NVRTC 12 on PATH. This fits a fresh model and evaluates both clips. GPU reductions can cause small rounding variations.
3. To deploy a new fit, encode weights.bin as a single base64 string in extension/weights21.js assigned to globalThis.poly21Weights, then reload the extension.

## Results

Full-frame mean squared error over all 8-bit YUV420 samples before display encoding. Both offline paths share the same FFmpeg Lanczos chroma planes, isolating the luma model. Chrome samples chroma with linear filtering and converts to RGB. The offline numbers do not measure the compressed YouTube stream.

| Held-out clip | Lanczos MSE | Model MSE | Reduction |
|---|---:|---:|---:|
| Face | 1.77458 | 1.64553 | 7.27% |
| Basketball | 17.15890 | 16.15572 | 5.85% |

The Chrome fixture delivered 450 frames over 15 seconds. On [Big Buck Bunny](https://www.youtube.com/watch?v=YE7VzlLtp-4) at 480p and 1.25× speed, 300 of 300 frames were captured at 1920 × 1080 in 10 seconds after warm-up. Chrome reported 18 drops from initial page load through warm-up and zero during the measured interval. These short tests cannot establish performance on all uploads or long sessions.
