# StreamSharp Four-frame 0.12.0

Disable older StreamSharp extensions in chrome://extensions, turn on Developer mode and choose Load unpacked. Select the StreamSharp-FourFrame folder. Refresh the [YouTube episode](https://www.youtube.com/watch?v=FayGQYszBJY&t=409s), select 360p, then enable StreamSharp from the popup. Check that the status shows Four-frame at 1920 × 1080. This build uses the new model for 640 × 360 video only. Other input sizes use existing fallbacks.

Start with detail 65, noise reduction 35 and Compare off. Clean shows reconstruction alone. Balanced, the default, adds light synthetic grain to warm midtones. Texture increases the grain. The mask also affects other warm surfaces and the pattern can look stationary. Use Clean to evaluate skin.

## Reconstruction

The Rust and CUDA trainer processed 1,480,000 training patches and 8,192 validation patches on an RTX 3070. The best validation checkpoint occurred at step 46,000 out of 48,000. The 16,185-parameter network takes a current 7 × 7 luma patch and confidence-weighted differences from three previous frames. It searches nine positions per frame around the last displacement, reusing a 5 × 5 sample grid. Fast movement can exceed this search range. There is no lookahead or frame interpolation. The Rust engine generates a WebGL shader that predicts all nine 3× residuals in one pass. The compositor combines them with the existing reconstruction pipeline.

## Quality

Against two held-out face crops with HD references, Clean luma PSNR moved from 34.746 to 34.751 dB and 33.321 to 33.402 dB versus Direct 3×+ Clean. These small changes do not establish an advantage over NVIDIA. Each test used 24 frames. Balanced scored 34.533 and 33.200 dB.

The Kitchen Nightmares comparison begins at 6m49.284s and uses 150 saved 360p frames, bilinear enlargement for the original panel, the prior timestamp-matched RTX VSR capture with unknown driver quality, and the extension renderer. The optimization produced byte-identical PNGs on the first ten frames in both modes. The videos preserve source cadence at 23.976 fps with separately aligned episode audio. There is no HD reference for this clip. Hair and facial edges look clearer than the original, but skin remains smooth.

## Playback

Headless Chrome loaded the unpacked extension in a temporary profile on the RTX 3070. After seven seconds of warmup, the 30-second live YouTube test delivered 900 canvas frames at 1920 × 1080 with zero browser-reported drops out of 900. The episode played at 1.25× to supply approximately 30 fps. YouTube retained audio playback and decoded audio while muted. The 95th percentile difference between video callback timestamps and the player clock was 19.3 ms. This does not measure audible lip sync or monitor presentation. The initial build before sample reuse delivered 29.46 fps over 15 seconds with 7 of 450 frames dropped. The retest had a longer warmup, so the change cannot be attributed solely to sample reuse.

A separate 30-second local replay with a 30 fps file at 1× delivered 899 canvas frames at 29.98 fps and zero browser-reported drops. It crossed a loop boundary. Both tests measure short runs in Balanced mode.
