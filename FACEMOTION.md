# StreamSharp FaceMotion 0.13.0

Disable older StreamSharp builds in chrome://extensions, enable Developer mode and select Load unpacked. Choose StreamSharp-FaceMotion. Refresh [Kitchen Nightmares S06E11](https://www.youtube.com/watch?v=FayGQYszBJY&t=409s), select 360p and enable the extension. Look for FaceMotion Clean and 1920 × 1080 in the popup. Use detail 65 and noise reduction 35. The new model runs only on 640 × 360 input. Other resolutions use existing fallback paths.

Clean is the default. It uses no synthetic grain. Balanced and Texture still offer synthetic grain, which can affect warm surfaces as well as skin. YouTube retains playback and audio. There is no frame interpolation.

## Model

The 21,689 parameter network predicts a 3 × 3 luma residual tile. Each of three earlier frames is matched against the current patch at 13 integer offsets around the propagated displacement. A regularized Lucas–Kanade step estimates fractional motion up to 0.65 pixels per axis. The model receives corrected residuals, confidence-weighted offsets and two local gradient features. Large movements, occlusions and compressed flat regions can still lose fine detail.

The Rust trainer and CUDA kernels in tools/facemotion.rs and tools/facemotion.cu use 2,092,000 training patches and 8,192 validation patches. Training oversamples manually chosen regions containing faces in selected clips and retains full-scene samples. Those boxes are approximate and do not follow individual faces. The loss includes local gradient magnitude and direction terms. Training ran 54,000 updates on the RTX 3070 and selected the best validation weights at step 50,000. The Kitchen Nightmares episode was excluded from training.

## Reference checks

We compared 24 frames from each of two compressed face crops to their HD references. They were excluded from network training and used to tune the final blend. Higher PSNR and lower frame-difference RMSE are better. These figures compare StreamSharp versions only.

| Clip | Previous Clean PSNR | FaceMotion Clean PSNR | Previous frame-difference RMSE | New RMSE |
|---|---:|---:|---:|---:|
| Tears of Steel | 34.751 | 34.856 | 4.280 | 4.279 |
| Johnny | 33.402 | 33.521 | 5.093 | 5.060 |

Gradient correlation declined from 0.490 to 0.480 and 0.804 to 0.797 respectively. The gains in reconstruction accuracy are small and do not establish improved natural skin texture.

The videos use 150 matching source timestamps starting at 409.284 seconds, at native 23.976 fps with separately aligned audio. The original panel uses bilinear enlargement. The NVIDIA panel uses the previously saved RTX VSR capture with unknown driver quality. StreamSharp ran through the packaged WebGL renderer on the same saved frames. The comparison uses matched crops and the full video shows the whole frame. No native HD reference is available for this episode.

## YouTube playback on RTX 3070

Headless Chrome used a temporary profile with the packaged Clean extension. The 23.976 fps episode played at 1.25×, giving a target of 29.97 fps. A first 30-second run beginning seven seconds after enabling the extension captured 884 canvas frames at 29.65 fps. Chrome reported 119 drops out of 1,024. One subsequent run ended with the video element reset and was discarded.

In a fresh run, collecting the first 120 canvas frames took 12.0 seconds from enabling the extension. Chrome had reported 157 drops since page load by that point. The following 22 seconds covered the comparison scene at 6m40s to 7m07s. The canvas delivered 659 frames at 29.97 fps. Chrome reported zero drops out of 660. These measurements show steady-state throughput and a significant startup hitch. They do not establish uninterrupted playback over a full episode. YouTube decoded audio while muted. Audible lip sync was not measured.
