# StreamSharp 0.5 · Two-frame preview

For the sharpest hair and facial lines in the two Kitchen Nightmares frames, I would still choose RTX VSR. StreamSharp 0.5 makes small changes to 0.4. The stronger sharpening and new resampling affect the displayed result independently of training.

## What changed

The model starts from 0.4, adding two identity-initialized 3 × 3 convolutions and a second input containing the previous frame's luminance difference. The difference d is limited using 4d / (1 + 144d²) to suppress large changes. There is no optical flow. Seeking, changing dimensions and large timestamp jumps reset history. The noise reduction slider scales the history signal and also adjusts chroma cleanup and detail suppression. Try 0% for moving faces or 35% for the tested default. The lightweight path is unchanged. Fractional resizing uses bounded Catmull-Rom interpolation for reconstructed luminance.

## Training and selection

On the RTX 3070, all nine convolution layers and seven PReLU activations were trained, totaling 15,700 parameters. An additional 67 crops from Tears of Steel brought training to 97 excerpts and 7,048 frames. Some training intervals overlap and reuse the same production. See [the 0.4 report](VIDEO-TRAINING.md) for source credits, preparation, and splits. No episode frames were used for training.

- The first run took 64,000 steps. The validation criterion selected step 38,000. This is the model shipped in the preview. See fusion.log.
- A 42,000-step run with more face samples and a lower learning rate selected step 1, effectively the starting model. See balanced.log.
- A 48,000-step run focused on temporal weights and excluded a wider border. It also selected step 1. See temporal.log. These were separate runs starting from 0.4.

The first two runs used the previous 7-pixel exclusion margin. The expanded network has a 9-pixel radius. The final audit excludes 10 input pixels at each side to protect the gradient measurements too. It reloads the exported weights, checks a round trip through the shader format, and evaluates both models on the same central 12 × 12 input positions per patch. Use audit5.log for comparisons. Earlier test results informed later experiments and slider settings, so these are exploratory estimates. The clips were excluded from weight updates.

## Matched evaluation

| Luminance PSNR in dB | 0.4 | 0.5 at 35% | 0.5 without history |
|---|---:|---:|---:|
| Film close-up | 35.3220 | 35.3134 | 35.3191 |
| Johnny | 33.5506 | 33.5629 | 33.5656 |
| Motion | 37.3048 | 37.3175 | 37.3183 |
| Outdoors | 33.9477 | 33.9784 | 33.9773 |
| Aggregate | 34.7961 | 34.7974 | 34.7994 |

Aggregate draws are separate from per-clip draws. The aggregate difference is negligible. Frame-difference RMSE rose from 4.10292 to 4.10533 and edge RMSE rose from 3.86331 to 3.87367 at 35%. Lower is better for both. Full history scored 34.7922 dB. No overall benefit from frame history has been established. This measures 2× neural reconstruction before final resizing, sharpening or color processing.

## Visible results

The three-way offline comparison uses the same earlier NVIDIA and 0.4 captures documented in VIDEO-TRAINING.md. The new 0.5 extension captured the same episode at 06:49.784 and 06:54.289. Both input PNG hashes matched the old captures. NVIDIA used a Windows display capture with VSR active at an unknown quality level. Both extension images came from the 1080p canvas using 65% detail and 35% noise reduction. No HD reference or matched NVIDIA motion recording was available.

The separate six-second Johnny demonstration uses 144 consecutive frames from a 640 × 360, 24 fps H.264 CRF 26 encode. Browser scaling and both WebAssembly builds are shown as synchronized crops, rendered offline then encoded together. It is a visual aid, not a playback benchmark.

## Reproduction

Follow VIDEO-TRAINING.md through data preparation, using a dedicated directory. From the source root run the following with the NVRTC directory on PATH. The training tools require the RTX 3070 used for this experiment. Test files and training data remain external.

~~~powershell
./tools/expand.ps1 -Data ../video-data
rustc -O --edition 2024 tools/initial.rs -o first.exe
./first.exe ../video-data 64000
rustc -O --edition 2024 tools/temporal.rs -o audit.exe
./audit.exe ../video-data 0 selected5.glsl
Copy-Item ../video-data/selected5.glsl engine/vendor/StreamSharp-0.5.glsl
./build.ps1
cargo test --workspace
~~~

To audit the supplied checkpoint directly, copy engine/vendor/StreamSharp-0.5.glsl to ../video-data/selected5.glsl in a fresh prepared directory and skip first.exe. Optional trials use tools/fusion.rs with 42000 steps and tools/temporal.rs with 48000. Their outputs are separate. GPU and codec differences can affect results.
