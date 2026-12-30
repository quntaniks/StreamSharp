# StreamSharp 0.24 • Motion 3×

Load the unpacked StreamSharp-024 folder, refresh a normal YouTube watch page, choose 360p and enable Motion 3×. Requires 640 × 360 readable SDR I420/NV12 video and WebGL 2. Disable earlier copies of the extension to avoid duplicate renderers. The mode has no companion and preserves the original player's clock.

## Training

With the local 0.22 and 0.23 data and weights in place, use tools/build24.ps1 from the repository root. It needs PowerShell 7, FFmpeg, Rust with wasm32-unknown-unknown, Node and CUDA NVRTC 12. Training used the GeForce RTX 3070. The benchmark episode was excluded.

Each of two conditions uses 14 sequences with 408 frames. These are consecutive AnnWagner and CoryGardner talking-head clips, nine consecutive-frame excerpts of Tears of Steel (1920 × 800 padded vertically), and simulated pans over three native 1080p UVG frames. The first frame initializes history. Each fit samples 62,846,032 targets over 394 subsequent frames. One fit uses clean 360p inputs and the other uses Gaussian blur and H.264 compression.

Rust aligns two past frames independently to the current one with block matching, fractional refinement and confidence weighting. Seeking, cuts and timing discontinuities reset history. Raw luma stays local. CUDA accumulates regularized least-squares statistics for an additive correction to the frozen Adaptive model, and Rust solves the systems. WebAssembly runs the same motion code inside the extension. The WebGL shader applies the learned corrections and limits their magnitude to 12 luma levels.

## Reference measurements

Mean squared error over 8-bit YUV420 samples before final encoding. All offline candidates share Lanczos chroma to isolate luma reconstruction. The live renderer uses bilinear chroma. Evaluation scenes were excluded from training but informed tuning. The blur simulation matches the training recipe. Results cannot establish performance on all uploads.

| Input | Frames | Lanczos | 0.23 | 0.24 history off | 0.24 |
|---|---:|---:|---:|---:|---:|
| Face | 120 | 4.183 | 3.794 | 3.805 | 3.807 |
| Basketball | 30 | 26.082 | 24.914 | 24.922 | 24.946 |
| Trees | 60 | 45.369 | 41.484 | 41.478 | 41.494 |
| Blurred face | 120 | 22.301 | 13.153 | 10.775 | 10.772 |
| Blurred basketball | 30 | 45.254 | 42.487 | 41.596 | 41.629 |
| Blurred trees | 60 | 209.167 | 155.300 | 132.429 | 132.555 |

The trained model beats Lanczos on every measured frame, but most of the gains on blurred scenes come from the spatial correction. Turning on history slightly improved one average and slightly worsened five. The clean-input averages are slightly worse than 0.23. Motion alignment remains experimental.

The Kitchen Nightmares comparison uses the same 150 frames starting at 409.284 seconds with native audio and frame timing. It was rendered offline with the final learned weights and motion code. Each full view is 1920 × 1080. Detail views use identical crops. The 360p original is enlarged with bilinear scaling. No matching 1080p ground truth was available for the episode.

## Playback

Final headless Chrome tests measured 29.90 fps at 1.25× speed on the 23.976 fps YouTube episode and 24.00 fps at 1×. Each window lasted 10 seconds after warm-up. There were 14 browser drops from loading through warm-up and none in the measured windows. At 1.25× the extension received and drew 299 callbacks for 300 decoded frames. A separate native 30 fps fixture produced 900 draws and 899 captured frames over 30.002 seconds. Browser drops were zero.
