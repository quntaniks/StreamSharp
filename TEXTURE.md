# StreamSharp 0.7 · Face detail and texture

Choose **Temporal** and look for **Texture 0.7**. The comparison uses 65% Detail and 35% Noise reduction. Lower Detail if the source has visible compression blocks.

## Rendering changes

The 0.6 distilled model and full offline Real-ESRGAN path are unchanged. The live renderer now keeps the reconstructed luminance in a half-float surface through final resampling. It compares a five-sample neighborhood at five candidate locations in the previous frame. Agreement allows a modest boost to low-contrast variations. Large brightness changes reduce sharpening around facial contours. The correction is capped and applies across the image. There is no face identification, invented grain or generative skin replacement. The technique can preserve some existing texture but cannot recover pores lost to compression. The search radius is one source pixel. Fast motion and block noise can still cause artifacts.

## Face reference checks

We replayed the first 24 consecutive frames of each of two clips at two H.264 compression settings. Decoded grayscale inputs were 384 × 320. Both versions ran with default settings and rendered to 1296 × 1080. We resized each result to 768 × 640 for comparison to the corresponding HD reference crop. Evaluation used fixed rectangles covering the face. See metric8.mjs for the coordinates and face-metrics.log for full figures.

| Region and CRF | PSNR 0.6 → 0.7 (dB) | Gradient RMSE 0.6 → 0.7 | Frame-difference RMSE 0.6 → 0.7 |
|---|---|---|---|
| Film close-up 22 | 37.724 → 37.869 | 3.243 → 3.209 | 3.628 → 3.592 |
| Film close-up 31 | 34.728 → 34.750 | 3.676 → 3.674 | 4.212 → 4.209 |
| Johnny 22 | 37.309 → 37.610 | 2.635 → 2.560 | 3.759 → 3.641 |
| Johnny 31 | 32.874 → 32.989 | 3.441 → 3.365 | 5.342 → 5.244 |

Higher PSNR and lower RMSE indicate closer agreement with the reference. The tests informed tuning, so they do not establish generalization. The improved errors partly reflect gentler edge contrast. They do not establish a perceptual win over NVIDIA. Johnny's gradient magnitude remains below the HD reference. No VSR scores were computed.

## Kitchen Nightmares US S06E11

[Original scene](https://www.youtube.com/watch?v=FayGQYszBJY&t=409s) from 409.284 through 415.498 seconds. We reused the same 150 NVIDIA captures with the VSR indicator active and their matched 640 × 360 source PNGs. The driver quality level is unknown. The right side comes from replaying the corresponding inputs through the 0.7 WebAssembly renderer with their media timestamps. The two paths use a window capture and an engine canvas respectively. The MP4s run at the original 23.976 fps without audio. The offline render is separate from the playback benchmark.

## Source notes

The Rust workspace builds as described in README.md. The standalone comparison scripts expect the original work directory layout and local captures. In the archive, move metric8.mjs, render8.mjs and compare8.rs beside the StreamSharp source folder to use them. Reference media, NVIDIA captures, the older app and optional Real-ESRGAN runtime are excluded from the source archive. See DISTILLATION.md for the earlier model training and offline mode.
On the RTX 3070, the final 0.7 desktop build played a repeated 640 × 360 30 fps Johnny encode to a 1920 × 1080 canvas. Each of 30 one-second readings showed 30 fps. Chrome reported 903 additional frames over 30.084 seconds with zero dropped frames. This measures callbacks and browser counters, without a monitor presentation trace.
