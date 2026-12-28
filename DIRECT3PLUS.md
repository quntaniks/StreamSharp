# StreamSharp Direct 3×+ 0.11

In Chrome, disable older StreamSharp builds at chrome://extensions, enable Developer mode and choose Load unpacked. Select the StreamSharp-Direct3Plus folder, reload the YouTube watch page and enable StreamSharp in its popup. No desktop helper is needed. The tested browser profile was temporary.

Try the episode at https://www.youtube.com/watch?v=FayGQYszBJY&t=406s with YouTube set to 360p. Start with detail 65, noise reduction 35 and Compare off. Direct 3×+ runs on 640 × 360 input. Other sizes use the earlier fallback paths. Prefer a genuine HD source when available.

- Balanced is the default. It adds a small amount of synthetic grain to warm midtones.
- Clean uses reconstruction alone and scored closest to the high-resolution face references.
- Texture uses stronger grain. Its fixed pattern can show up during motion. The color mask can affect other warm surfaces too.

## Measurements

A 15-second YouTube run on an RTX 3070 measured 450 canvas frames at 30.00 fps and zero browser-reported drops out of 450. The source runs at 23.976 fps, so the test used 1.25× playback. A separate local 30 fps replay gave 449 captured frames, 450 callbacks and no browser-reported drops. These are short browser tests. The player retains YouTube audio. No frame interpolation is active.

The 150-frame comparison uses the same saved source frames processed with the unpacked extension renderer, the prior RTX VSR screen capture at an unknown driver quality setting, and separately aligned episode audio. The normal-speed clip has no known HD reference.

## Independent color footage

Luma PSNR in dB on 24 frames per crop, downsampled 3× and compressed at H.264 CRF 23. Higher values indicate closer agreement with the reference. This test does not rank RTX VSR.

| Face crop | Direct 3× | Clean | Balanced | Texture |
|---|---:|---:|---:|---:|
| Film | 34.41 | 34.75 | 34.53 | 34.10 |
| Johnny | 32.88 | 33.32 | 33.11 | 32.78 |

## Training

The new branch has 10,649 parameters, a 7 × 7 input patch, motion-aligned prior-frame residuals, local contrast normalization and a directional gradient loss. Training used 1.48 million patches, 36,000 updates and 8,192 validation samples. The normalized validation score selected step 35,000. Kitchen Nightmares was excluded. See DIRECT3.md for data preparation. Compile tools/direct3plus.rs with rustc --edition 2024 -O, run from the project root with NVRTC on PATH and rebuild with build.ps1. Training writes engine/vendor/direct3plus.bin.
