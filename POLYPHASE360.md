# StreamSharp 0.22 • 360p to 1080p

Choose Polyphase · 360p to 1080p on a 640 × 360 SDR YouTube watch page. Chrome needs WebGL 2 and readable I420 or NV12 frames. This mode works without a companion. It preserves the player's original frame rate and audio.

## Reproduce locally

1. Use the 51 training frames and disjoint test scenes described in [the 480p experiment](POLYPHASE.md). Run tools/pairs22.ps1 from the repository root. It downsamples the original 1080p frames to 640 × 360 and builds Lanczos baselines.
2. With CUDA NVRTC 12 on PATH, run `rustc --cfg direct360 --edition 2021 -O tools/poly21.rs -o target/v22/poly.exe` and run poly.exe from target/v22. The default build without direct360 still trains 480p. The RTX 3070 accumulates the normal equations for 105,753,600 luma samples. Rust solves 45 regularized filters, one per edge class and exact 3×3 output phase. Each filter has 36 coefficients and preserves uniform brightness.
3. Store the base64 of weights.bin as globalThis.poly22Weights in extension/weights22.js. The Chrome shader uses the same phase offsets and edge classes. Kitchen Nightmares was excluded from fitting.
4. To render an aligned raw clip offline, compile tools/render22.rs with Rust 2021 and run it from target/v22 with a 640 × 360 I420 episode.lr. Combine episode.y with bilinearly scaled source chroma. Keep the original timestamps and audio.

## Evaluation

Full-frame 8-bit YUV420 MSE before encoding, with identical Lanczos chroma for both offline measurements. The model changes luma only. FFmpeg independently checked the results. Browser chroma uses linear filtering. No native 1080p reference exists for the tested Kitchen Nightmares upload.

| Held-out scene | Frames | Lanczos | Trained | Frames improved |
|---|---:|---:|---:|---:|
| Talking head | 120 | 4.18287 | 3.78860 | 120 |
| Basketball | 30 | 26.08151 | 24.91412 | 30 |

In headless Chrome, the Kitchen Nightmares S06E11 360p upload ran at 30.02 fps at 1.25× and 23.99 fps at 1×. Each measurement covered ten seconds with zero browser drops. Chrome reported 13 drops from page load through warm-up. The two comparison videos use all 150 original frames starting at 409.284 seconds and the trained weights. Both run at 24000/1001 fps.
