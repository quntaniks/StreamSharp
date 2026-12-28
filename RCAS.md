# StreamSharp 0.14.0 • FaceMotion + RCAS

In Chrome, disable previous StreamSharp builds under chrome://extensions, enable Developer mode and load the unpacked StreamSharp-RCAS folder. Refresh the [episode](https://www.youtube.com/watch?v=FayGQYszBJY&t=409s) and choose 360p. Enable StreamSharp and select FaceMotion + RCAS. Start at detail 65 and cleanup 35. Lower detail if hair or outlines look too hard. Clean is still the default. Both modes require 640 × 360 input for the FaceMotion network.

## Source and changes

[AMD FidelityFX FSR 1, FsrRcasF](https://github.com/GPUOpen-Effects/FidelityFX-FSR/blob/a21ffb8f6c13233ba336352bdff293894c706575/ffx-fsr/ffx_fsr1.h) supplies the adaptive sharpening algorithm. The MIT notice is in engine/src/rcas.glsl and extension/AMD-NOTICE.txt. StreamSharp ports the ring limits, noise attenuation and resolve to luma in WebGL. The shader samples adjacent 1080p predictions, attenuates changes where temporal matches are weak and limits overshoot. FaceMotion still performs reconstruction. RCAS does not generate skin or add grain.

## Local checks

The RTX 3070 rendered 657 canvas frames at 29.87 fps in 22 seconds after warmup. Chrome reported 0 dropped frames out of 658 during that window and 171 since page load before the window. Collecting 120 warmup frames took 11.6 seconds from activation. This was a temporary headless Chrome profile at 1.25× playback of a 23.976 fps episode. Audio was muted and lip sync was not measured.

Two 24-frame checks against HD face references gave 34.75 and 33.21 dB luma PSNR with RCAS versus 34.86 and 33.52 dB with Clean. Frame-difference RMSE rose from 4.28 and 5.06 to 4.33 and 5.20. Use Clean for fidelity. RCAS is optional for viewers who prefer higher local contrast. Six saved frames matched the previous Clean build byte for byte with RCAS off, including after toggling it on and back off.

The videos use 150 matching timestamps from 6m49.284s and the earlier NVIDIA RTX VSR capture with unknown quality level. The original panel is enlarged with bilinear filtering. Playback is at source cadence with separately aligned audio. There is no native HD reference for the episode.
