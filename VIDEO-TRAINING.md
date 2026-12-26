# StreamSharp 0.4 · Video training and comparison

## Result

The local RTX 3070 run selected step 15,500 of 16,000. All seven convolution layers changed. The main improvement was on Johnny. The film close-up got slightly worse. Keep the old weights for comparisons.

| Held-out sample | 0.3 luma PSNR (dB) | 0.4 luma PSNR (dB) |
|---|---:|---:|
| Johnny | 33.1992 | 33.5531 |
| Film outdoors | 33.6650 | 33.8716 |
| Film motion | 37.1385 | 37.2028 |
| Film close-up | 35.4053 | 35.3643 |
| Aggregate | 34.6292 | 34.7963 |

Aggregate frame-difference RMSE fell from 4.17330 to 4.13318. Edge RMSE fell from 3.94910 to 3.87391. Lower is better for both. These measure 2× neural luminance reconstruction before display resizing and history blending. Aggregate sampling uses 512 batches of four pairs. Individual rows use separate 128-batch evaluations. Results are estimates on correlated patches. No NVIDIA score is implied. See [the run log](video-training.log).

## Kitchen Nightmares US S06E11

[YouTube episode](https://www.youtube.com/watch?v=FayGQYszBJY&t=409s) was used only for visual comparison. The separate offline comparison shows 06:49.784 and 06:54.289. Both methods used the same decoded 640 × 360 frames and rendered at 1920 × 1080. The raw PNGs matched byte for byte across passes. SHA-256 values in time order follow.

    F597443E072DDAEA6DAF85D393FE4F261CDEAE972945E0F8965DB9AE3D48EBEE
    2D9447B19EFDE9CC8C68F89F98159C5C51347468D2CD1D919FC873564343457D

The first NVIDIA image comes from a previous matched capture. The second was captured during this run. Both show the VSR indicator with StreamSharp disabled. NVIDIA images came from Windows display captures with unknown driver quality level. StreamSharp images came directly from the extension canvas in Temporal mode with 65% detail and 35% noise reduction. Capture paths may affect texture and color. VSR looks sharper in foliage, forehead lines and hair. StreamSharp looks smoother. Neither resolves the outdoor motion blur. Without an HD reference we cannot determine which details are accurate. These stills cannot establish flicker, motion stability or relative performance.

## Training

Started from StreamSharp 0.3. The Rust trainer used CUDA kernels on an NVIDIA GeForce RTX 3070 to optimize all 10,628 parameters across seven convolutions and five PReLU activations. The browser's temporal blend and fallback filters are separate fixed stages. Each Adam step sampled four adjacent-frame pairs of 32 × 32 input patches. Training combined reconstruction, spatial gradient and temporal difference errors. Validation used two separate film segments to select a checkpoint. See tools/finetune.rs and tools/learn.cu for the exact calculations.

FFmpeg prepared 2,224 frames from 30 training excerpts at 24 fps. Reference crops were 768 × 640. Inputs were 384 × 320 H.264 encodes at CRF 22 with Lanczos scaling and CRF 31 with bicubic scaling. Training included 28 film excerpts plus FourPeople and KristenAndSara. Some training excerpts overlap. The film test intervals are separate but share the production and actors. Johnny is a separate held-out source. This is a small dataset with simulated degradation.

## Reproduce on Windows

Use the README build prerequisites, FFmpeg with libx264, an RTX 3070 with a compatible NVIDIA driver and NVRTC 12.9. Place the following files in a dedicated data directory. No training videos are included in the package.

- [Tears of Steel](https://download.blender.org/demo/movies/ToS/) by Blender Foundation, 1920 × 800. Extract tears_of_steel_1080p.mov from the 1080p MOV archive.
- [Xiph test media](https://media.xiph.org/video/derf/) at 1280 × 720. Save the 60 fps WebM files [FourPeople](https://media.xiph.org/video/derf/webm/FourPeople_1280x720_60.webm), [KristenAndSara](https://media.xiph.org/video/derf/webm/KristenAndSara_1280x720_60.webm) and [Johnny](https://media.xiph.org/video/derf/webm/Johnny_1280x720_60.webm) as FourPeople.webm, KristenAndSara.webm and Johnny.webm.

From the extracted source root, with the inputs in a sibling video-data directory, run the following in PowerShell. Preparation replaces generated clips and training replaces selected.glsl. Copy the trained shader only after checking the log. GPU and encoder differences may affect the result.

~~~powershell
pip install --target ../cuda nvidia-cuda-nvrtc-cu12==12.9.86
$env:Path = "$(Resolve-Path ../cuda/nvidia/cuda_nvrtc/bin);$env:Path"
./tools/prepare-video.ps1 -Data ../video-data
rustc -O --edition 2024 tools/finetune.rs -o learn.exe
./learn.exe ../video-data 16000
Copy-Item ../video-data/selected.glsl engine/vendor/StreamSharp-0.4.glsl
./build.ps1
cargo test --workspace
~~~
