# StreamSharp Direct 3× — local build 0.10

In Chrome, disable older StreamSharp extensions at chrome://extensions. Enable Developer mode and use Load unpacked on the extension folder after running build.ps1. Refresh YouTube, play a regular video and enable StreamSharp in its toolbar popup. Use Direct 3× / Portrait, Detail 65, Noise reduction 35 and Compare off. No helper is required. The tested profile was temporary. This build has no cached episode frames.

For the same test, play https://www.youtube.com/watch?v=FayGQYszBJY&t=406s at 360p and look for Direct 3× in the popup. The new branch runs on 640 × 360 video only. Other resolutions use the prior fallback paths. When a native HD version exists, use it for the best source detail.

## Model and training

Direct 3× combines the previous temporal network with a 3,641-parameter subpixel predictor. It matches a 3 × 3 patch against nine locations in the preceding frame. Current luma, motion-compensated differences and match confidence feed two hidden layers with 48 and 32 channels. Nine outputs predict the luma corrections for a 3 × 3 output tile. The shader blends those predictions with the existing reconstruction. No generated grain, face replacement or cached Veyra frames are used in this mode. YouTube keeps its original audio and video clock.

Training used 1,480,000 patch samples from FourPeople, KristenAndSara and Tears of Steel. See VIDEO-TRAINING.md for source credits. A separate dialogue clip provided 8,192 validation samples. Kitchen Nightmares was excluded. The RTX 3070 trained 20,000 steps with 1,024 samples per step. The lowest validation error was at step 18,000. With the local video-data directory prepared, run tools/prepare3.ps1 from the project root, compile tools/direct3.rs with rustc --edition 2024 -O and run the resulting program there with the CUDA NVRTC DLL on PATH. The trainer replaces engine/vendor/direct3.bin. Rebuild the extension using build.ps1.

## Playback and quality checks

Two 15-second Chrome tests used the local unpacked extension on the RTX 3070. Canvas measurements count frames received by a MediaStreamTrackProcessor. They do not measure physical display scanout.

| Input | Canvas fps | Browser dropped frames |
|---|---:|---:|
| Episode on YouTube, 23.976 fps at 1.25× | 29.71 | 2 of 450 |
| Local 30 fps encode of the same sequence | 30.00 | 0 of 450 |

The normal-speed comparison has 150 consecutive original frames. The right column was reconstructed frame by frame with the same WebAssembly build. The middle column uses the earlier RTX VSR screen capture at an unknown driver quality setting. The separately recorded episode audio is aligned to the original timestamps. The 360p upload has no known HD reference for this scene.

Two separate HD face clips were downsampled and compressed for evaluation. The following values are luma PSNR in dB over the first 24 frames of each crop. Higher is closer to the reference. These checks measure fidelity, not perceived skin quality or superiority to NVIDIA.

| Clip and H.264 CRF | Portrait 0.9 | Direct 3× |
|---|---:|---:|
| Film face 18 | 35.41 | 35.98 |
| Film face 28 | 33.14 | 33.33 |
| Johnny 18 | 34.07 | 35.13 |
| Johnny 28 | 30.39 | 30.72 |

Residual motion error also fell for these crops. Skin texture lost to compression remains difficult to reconstruct. Some edges are still soft.
