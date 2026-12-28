# StreamSharp 0.18 · Wide 3×

**Recommended experiment** — Follow the [build instructions](README.md) and load the extension folder. Select Wide 3× to use the included 3,000-update JEPA checkpoint in engine/vendor/wide.bin. The local test folders and comparison footage mentioned below are excluded from the repository. The local build labeled StreamSharp-018-early corresponds to the included model.

Wide 3× is an optional 640 × 360 to 1920 × 1080 model for Chrome. FaceMotion Clean remains the default. The aim is to preserve weak detail on moving faces and keep background edges stable. Test it with other video enhancements disabled.

## Running the local build

Load the chosen unpacked folder from Chrome's extensions page in Developer mode. Disable older copies first. Reload YouTube, select 360p, choose **Wide 3× · 360p** and enable the extension. The test setting is 65% strength with comparison off. Native playback stays visible during shader preparation. Check for **Wide 3× · 1920 × 1080** in the popup. Other resolutions use the existing fallback paths. Switching off removes the overlay.

## Reconstruction

- The Rust engine expands a 7 × 7 patch to 9 × 9 and retains three frames of motion history. A 120 → 160 → 128 → 9 network has 41,129 parameters. The previous network has 21,689. Each prediction supplies nine brightness corrections for a 3 × 3 output tile. Color comes from the current frame.
- The first motion match is encoded at one-third source-pixel precision with confidence in the fourth channel of the prediction texture. Two GPU textures alternate so the final pass can compare the current prediction to the previous one along that motion. It limits the previous value to a local range and reduces its contribution when predictions disagree. Only the previous raw prediction is reused, avoiding an accumulating feedback loop.
- Model switches clear history. The first frame after a reset skips the temporal pass. Wide does not inject skin grain or run a face generator. Newly visible or heavily blurred features may remain soft.

## Training and selection

The trainer starts from FaceMotion weights and expands both hidden layers. It samples 1,872,000 training patches and 12,288 validation patches from existing paired clips. It mixes face regions and full scenes, single encodes and a blurred re-encode. Kitchen Nightmares was excluded. A first attempt increased local contrast too much. The selected version puts more weight on squared reconstruction error, reduces the gradient penalties and uses a smaller correction to the HD target. Of 26,000 updates the best normalized validation score was 28.3044 at 3,000, up from 28.2684 at initialization.

For local reproduction, prepare the training crops with tools/prepare3.ps1 and tools/reencode.ps1 using the existing HD training files. Compile tools/facemotion.rs with Rust 2024, optimization and the wide configuration flag. Running that trainer writes engine/vendor/wide.bin. Rebuild the WASM extension after changing the checkpoint. The CUDA kernels are training-only.

## Reference quality

Each value averages eight diagnostic excerpts of [Tears of Steel, Blender Foundation](https://mango.blender.org/about/). See RESULTS-017.md for the matched reference protocol. The same film contributed training material. These measurements cannot establish generalization or a preference over NVIDIA. The tests use 18 frames per crop, not entire scenes.

| Input and method | Luma PSNR ↑ | Edge correlation ↑ | Motion error ↓ |
|---|---:|---:|---:|
| Single encode · Clean | 31.520 | 0.7228 | 4.938 |
| Single encode · first Wide with tracking | 31.429 | 0.7200 | 4.987 |
| Single encode · selected Wide | 31.480 | 0.7240 | 4.947 |
| Double encode · Clean | 27.970 | 0.6056 | 5.792 |
| Double encode · first Wide with tracking | 28.020 | 0.6053 | 5.809 |
| Double encode · selected Wide | 27.998 | 0.6073 | 5.799 |

Wide improved edge correlation over Clean in 11 of 16 cases. For the face crop the changes were +0.00178 and +0.00290. For foliage they were −0.00061 and +0.00170. Single-encode PSNR fell in seven of eight clips. Motion error stayed slightly above Clean on average. Keep Wide experimental.

## Viewing the comparison

The two comparison videos show bilinear scaling of the original, the earlier NVIDIA capture and Wide from left to right. Each uses 150 matched frames beginning at 6m49.284s from [Kitchen Nightmares S06E11](https://www.youtube.com/watch?v=FayGQYszBJY&t=409s), with source audio. The reels use saved frames rendered through the same WASM and WebGL path. The full-frame video contains Wide alone. The local blind page uses the two cropped videos beside it and randomizes the order before revealing the labels.

The earlier NVIDIA recording has an unknown quality level. There is no verified native HD master for this upload. No performance comparison against NVIDIA or blinded viewer preference is implied.

## Learning from future frames

The alternative build uses a small training objective inspired by [Meta's V-JEPA](https://github.com/facebookresearch/jepa). StreamSharp trains its own patch encoder alongside supervised reconstruction. It does not include Meta's pretrained video transformer.

The student sees the current source patch and up to three earlier frames. A separate encoder sees a 9 × 9 patch at the same coordinates one frame later, without motion features. A training-only predictor maps the student representation to a 128-component future embedding. The target is standardized per patch and detached from backpropagation. Teacher parameters move 0.4% toward student parameters per update. The last frame of a clip gets zero predictive loss. The auxiliary gradient enters the second hidden layer with weight 0.016. The student alone goes into the browser.

This fixed-coordinate target can change subject during a pan or a cut. Forecasting its embedding does not guarantee accurate reconstruction of leaves or skin. There is no inference-time lookahead or frame interpolation.

To reproduce, run the following from the repository root with the local training crops, CUDA runtime and NVRTC available. Each invocation runs 26,000 updates from the same FaceMotion initialization. The wide-only run overwrites the live checkpoint, so use a separate working copy for training. Copy the chosen checkpoint to engine/vendor/wide.bin before rebuilding the WASM.

~~~powershell
rustc --edition 2024 -O --cfg wide tools/facemotion.rs -o target/wide.exe
target/wide.exe
rustc --edition 2024 -O --cfg jepa tools/facemotion.rs -o target/jepa.exe
target/jepa.exe
target/jepa.exe --early
~~~

The JEPA experiment writes target/jepa.bin. Its best normalized validation score was 28.3095 at 19,000 updates versus 28.3044 for Wide at 3,000. Both initialized at 28.2684. This tiny change is a checkpoint selection result, not a visual quality claim.

| Input and model | PSNR ↑ | Edge correlation ↑ | Motion error ↓ |
|---|---:|---:|---:|
| Single encode · Wide | 31.480 | 0.7240 | 4.947 |
| Single encode · JEPA at 3k | 31.479 | 0.7239 | 4.942 |
| Single encode · JEPA at 19k | 31.426 | 0.7191 | 4.988 |
| Double encode · Wide | 27.998 | 0.6073 | 5.799 |
| Double encode · JEPA at 3k | 28.000 | 0.6073 | 5.796 |
| Double encode · JEPA at 19k | 28.001 | 0.6048 | 5.814 |

The 19k checkpoint increased motion error in 15 of 16 cases compared with Wide. This comparison includes different amounts of training. Use the --early flag with the JEPA trainer for a matched 3,000-update comparison. The fixed-coordinate future target may cross a moving boundary. A follow-up could compare the same model with a motion-aligned future target and mask occluded areas.

At 3,000 updates the JEPA student lowered motion error versus the matched Wide control in 14 of 16 cases. Average edge accuracy changed by less than 0.0002. The early run writes target/jepa-3000.bin. Use this file for engine/vendor/wide.bin to reproduce the recommended experimental build. The full diagnostic set informed this choice, so an independent check is still needed.

Against the original Clean default, the early student improved edge accuracy on 11 of 16 samples. Both face samples improved slightly in edge accuracy and motion error. On foliage, edge accuracy dropped by 0.00051 on single encodes and increased by 0.00131 on double encodes. Both foliage motion errors increased. The comparison does not show consistent recovery of missing leaf or skin texture.

## Playback on the RTX 3070

Two 10-second windows in Chrome after warmup used the same episode, 360p source and 1080p output, with audio decoded and muted. Measurements began around 6m47s. Normal speed preserves the source cadence of about 23.976 fps. The 1.25× run increases the workload to about 30 fps. Two earlier preliminary runs had player resets and invalid frame counters. They are excluded here.

| Build | Ready | Native speed | 1.25× | Browser drops in measured windows |
|---|---:|---:|---:|---:|
| Wide | 17.01 s | 23.91 fps | 29.91 fps | 0 |
| JEPA at 3k | 24.02 s | 23.92 fps | 29.91 fps | 0 |
| JEPA at 19k | 14.98 s | 23.88 fps | 30.00 fps | 0 |

Chrome reported 16, 21 and 17 dropped frames respectively since page load before measurement. The canvas capture counts are throughput estimates. They cannot guarantee every displayed frame is unique. The local tests below use a looping 30 fps clip and a simulated YouTube player. A separate flash-and-click probe measures relative browser capture timing, which excludes the speakers and display. GPU queries omit decode and display and may miss transfer overhead.

| Build | Local 60 s | Browser drops | GPU p95 | GPU maximum | Max capture difference |
|---|---:|---:|---:|---:|---:|
| Wide | 30.00 fps | 0 | 5.32 ms | 48.99 ms | 8 ms |
| JEPA at 3k | 30.01 fps | 0 | 5.41 ms | 24.36 ms | 11 ms |
| JEPA at 19k | 30.00 fps | 0 | 5.37 ms | 27.63 ms | 11.2 ms |

The selected run had 1,800 decoded frames and 1,801 captured canvas frames with one hidden callback. The slight excess reflects capture timing. All three completed 20 seeks, 10 fullscreen toggles and five changes of source. The blind page was mechanically tested. Its test clicks are excluded from any quality judgment.

The first and last checkpoints in the table are controls. Use StreamSharp-018-early-faces.mp4 and StreamSharp-018-early-background.mp4 to review the matched 3k version. The original columns use bilinear enlargement. In the sampled episode frames NVIDIA appears to retain more cheek texture and grass definition. The wider model preserves the major facial contours and fence edges but does not show a clear overall win.
