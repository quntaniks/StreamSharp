# StreamSharp 0.23 • Adaptive 360p

Choose **Adaptive · 360p to 1080p** for a 640 × 360 SDR watch page. The 0.22 Polyphase mode remains available.

The 0.22 model was fitted on clean downscales. A second bank uses downscales blurred with a Gaussian of sigma 0.86 and encoded in H.264 at CRF 17. A ratio of third to second horizontal differences across sparse scanlines controls the blend. Temporal smoothing reduces fluctuation, and a large change resets the blend. The soft filter share is capped at 78%. Sharp graphics, compression artifacts and grain can fool this estimator. Each output is reconstructed from one source frame.

To reproduce after the [360p experiment](POLYPHASE360.md), run tools/soft23.ps1. Compile tools/adaptive23.rs in Rust 2021 release mode and run it from target/v23. This writes soft.bin, renders the original episode test input from target/v22 and reports mean squared errors. Encode soft.bin as base64 in extension/weights23.js under globalThis.soft23Weights. Training and offline evaluation require the existing reference media, RTX 3070 and CUDA NVRTC. WebGL playback needs no native helper.

| Offline test | Lanczos MSE | Adaptive MSE |
|---|---:|---:|
| Clean face | 4.183 | 3.794 |
| Clean basketball | 26.082 | 24.914 |
| Simulated blurry face | 22.301 | 13.153 |
| Simulated blurry basketball | 45.254 | 42.487 |

The tests use 120 face and 30 basketball frames in each condition. They informed tuning. Simulated degradation matches the training process, so these numbers cannot establish the gain on arbitrary YouTube footage. As in 0.22, both offline measurements use identical Lanczos chroma. The episode comparison uses bilinear chroma and 150 matched frames with original timing and audio. Live Chrome playback measured 29.91 fps at 1.25× and 23.99 fps at 1× during ten-second windows after warm-up. No 1080p reference was available for the episode.
