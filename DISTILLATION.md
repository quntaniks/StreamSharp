# StreamSharp 0.6 · RTX 3070 results

## Live playback

Select Temporal. Look for **Distilled 0.6**. The Rust/WebAssembly engine runs a 15,700-parameter two-frame network in WebGL. It learned from Real-ESRGAN x4plus predictions and HD video. It does not execute the full x4plus network live. A capped local contrast correction helps keep facial contours visible. It can exaggerate compression. Start with 65% detail and 35% noise reduction.

In a 30-second desktop playback test on the RTX 3070, a looping 30 fps encode of Johnny at 640 × 360 rendered to 1920 × 1080. The UI reported 30 fps in all 30 samples. Chrome reported zero dropped video frames. This measures browser callbacks and decode drops, without a monitor presentation trace. The Chrome extension passed a separate playback and preset test.

## Full Real-ESRGAN offline

The Windows package includes the x4plus model and Vulkan runner under real6. Run this command from the extracted folder in PowerShell with a folder containing only lowercase .png input frames. Choose a new output directory. Use the first Vulkan GPU and supply small input frames such as 640 × 360. Outputs are 4× PNGs and a timing file. This batch mode does not process audio.

~~~powershell
Start-Process -WindowStyle Hidden -Wait -PassThru -FilePath ./StreamSharp.exe -ArgumentList '--x4plus','frames','upscaled'
~~~

Exit code 0 indicates success. Full x4plus remains too slow for live playback. A 12-frame test of 360p PNGs took 15.02 seconds with 192-pixel tiles and 15.20 seconds with 320-pixel tiles. The 640-pixel run took 12.37 seconds and avoids internal tile boundaries at 360p. These short runs include file I/O and startup. Tests were sequential, with some CPU activity during comparison encoding.

## Training

The initial 62% teacher experiment reduced face fidelity. The final model starts at 0.5. It uses 97 training excerpts, two validation excerpts, and the existing four test clips. For 18 training and two validation excerpts we generated six consecutive x4plus predictions per compression level. 216 training and 24 validation predictions were reduced to 2× using Lanczos. We use 28% of the teacher correction clipped to ±32 gray levels, keeping the original HD target dominant. Other clips use pure HD targets. Validation selected step 10,000 of 14,000. All layers changed and the export round trip passed. Kitchen Nightmares was excluded from training.

| Sample | 0.5 PSNR | 0.6 PSNR |
|---|---:|---:|
| Film close-up | 35.3134 | 35.3459 |
| Johnny | 33.5629 | 33.6770 |
| Motion | 37.3175 | 37.3515 |
| Outdoors | 33.9784 | 33.9586 |
| Aggregate | 34.7974 | 34.8290 |

These are exploratory dB scores on 2× luminance patches before display processing. The test clips informed changes across runs. The face scores cover whole sampled scenes. They do not measure facial identity or establish an advantage over NVIDIA.

## Video comparison

150 matched frames from [Kitchen Nightmares US S06E11](https://www.youtube.com/watch?v=FayGQYszBJY&t=409s) run from 409.283875 to 415.498416 seconds, at 24000/1001 fps. The earlier RTX VSR window capture had its indicator active, quality level unknown. We replayed the matching lossless 360p inputs through the released WebAssembly renderer at the original timestamps. The MP4s are silent and rendered offline. Each 1080p view uses the same source frame index. Some neighboring frames look very similar. The cropped and full versions matched by frame index on both sides. No original HD reference exists in the test.

## Reproduction

Follow VIDEO-TRAINING.md and FUSION.md for the source data and preparation steps. Place the Windows real6 runtime beside the source root. With NVRTC on PATH, run from the source root.

~~~powershell
./tools/teacher.ps1
rustc --edition 2024 -O tools/student.rs -o student.exe
./student.exe ../video-data 14000 ../teacher
Copy-Item ../video-data/student6.glsl engine/vendor/StreamSharp-0.6.glsl
./build.ps1
~~~

The source archive excludes the runtime, data and original captures. See student.log for the final measurements.
