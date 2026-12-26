# StreamSharp + Veyra NR • RTX 3070 local preview

This is a local clip workflow. The YouTube page shows StreamSharp Cinema. The separate Rust launcher runs the full neural model through the Veyra 2.2.7 export worker. It does not show NR inside the YouTube player. Build the launcher below and set VEYRA_APP to the absolute path of the portable app directory containing veyra_qml_ui.exe. Do not substitute a different release. The native worker protocol is version-specific.

## Try it

1. Disable previous StreamSharp extensions. In Chrome open chrome://extensions, enable Developer mode and use Load unpacked on the repository extension folder after running build.ps1.
2. Refresh a regular YouTube video. Play it, enable StreamSharp, leave Compare off and choose Temporal. Use 65% detail and 35% noise reduction.
3. Press Save 6s for Veyra NR. Keep the tab playing for 6.25 seconds. Chrome saves a silent WebM in Downloads. Protected media and ads are excluded. The recording is video only and browser callback timing can vary.
4. Drop the saved WebM onto StreamSharp-NR.exe. Wait for a new .StreamSharp-NR.mp4 beside the input. The launcher refuses to overwrite an existing output. Files stay local. The same launcher accepts local MP4 clips.

## Verification

The official Veyra portable package SHA-256 matched both GitHub release metadata and the publisher checksum file. The Ampere model hash matched Veyra's third-party notice. It is an unsigned, community-modified NVIDIA runtime, not an NVIDIA-certified integration. The original portable installation is separate from this package.

- Archive SHA-256 88e885d700775a23e3b74984df49e75db18b2a964aea2383e43f7fdef76a5246
- Ampere DLL SHA-256 CDFA6C1EC784867182164C7836F324F087B5C9F374D0C9FE46F54999FEABF3ED
- Internal resolution 1920 × 1080. Community SF 310.9.16, performance preset 2, skin 1.4, total residual 1.35, frame generation off.
- Matched video uses the 150 original pre-recorded VSR frames and the same 360p inputs previously rendered by Cinema. The 1080p Cinema output was encoded to H.264 CRF 9 and processed through the native worker. NVIDIA used the previous display capture at an unknown quality level. The original frame rate is 23.976 fps. No HD ground truth was available.
- The tested portrait job encoded all 150 frames in 8.203 seconds including startup. The 900-frame export used the same input repeated six times and retimed to 30 fps. It finished in 25.104 seconds including startup. This measures the native export stage only. It excludes browser upscaling and recording. No live 30 fps NR playback claim.
- The extension clip path was tested separately on a local Chrome fixture and produced 150 frames. The final launcher exported all 150 through the same profile in 10.328 s.

## Source

The GPL-3.0-only settings helper derives from the Veyra 2.2.7 ExportJobManager.cpp layout. Download the matching source and portable runtime separately. From the nr directory, set VEYRA_SRC to the source root and VEYRA_APP to the portable app directory. Use Zig 0.13 and Rust on 64-bit Windows.

```powershell
zig c++ -std=c++20 -I "$env:VEYRA_SRC/include" -I "$env:VEYRA_SRC/src/engine" portrait.cpp -o portrait.exe
.\portrait.exe 0 nrFace.bin
rustc --edition 2024 -O launch.rs -o StreamSharp-NR.exe
.\StreamSharp-NR.exe "C:\Videos\clip.webm"
```

Verify the helper reports 278120 62392 259576 259612 261676 before compiling the launcher. The generated settings file contains the fixed worker layout. The runtime and proprietary model files are excluded.
[Official Veyra release](https://github.com/Likely7/Veyra-NRVideo/releases/tag/v2.2.7) · [Runtime provenance](https://github.com/Likely7/Veyra-NRVideo/blob/v2.2.7/THIRD_PARTY_NOTICES.md)
