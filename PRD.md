# StreamSharp
## Product requirements document

[Project overview](README.md)

**Local draft 0.5 · Rust desktop player and companion Chrome extension**

### 1. Product decision

See [the local preview notes](README.md) for implemented features, hardware coverage and test results. This document lists product goals and future release gates. The Windows player and Chrome extension share one Rust/WebAssembly engine and a local preset bridge. The standalone player opens user-selected files. Chrome works even when the player is closed. GPU support is capability-based, with a reduced CPU fallback. Cinema 0.8 uses fine-tuned FSRCNNX 16-channel super-resolution and learned two-frame reconstruction on compatible WebGL 2 devices. This is independent of NVIDIA DLSS. See the README for current limitations and test results.

Build a one-click way to improve soft, compressed live-action YouTube videos while keeping the normal player controls. Prove that viewers prefer the result to both ordinary browser scaling and NVIDIA RTX Video Super Resolution before investing in a larger AI pipeline.

The first test machine is a Windows PC with a GeForce RTX 3070 and a 1920 × 1080 display. The initial target is 480p video at 24–30 fps displayed fullscreen at 1080p. All performance and preference targets below are proposed release criteria. The initial smoke tests do not establish release readiness.

### 2. Problem and audience

People watching older TV uploads sometimes see smeared faces, blocky shadows and indistinct textures even after enabling GPU upscaling. Strong sharpening can make outlines more obvious while skin still looks unnatural. Viewers need a quick way to compare treatments in motion and switch back when the original looks better.

Use a redistributable outdoor scene with moving faces, patterned clothing and foliage as a stress test. Record the decoded resolution and frame rate before testing. Compare frames in motion to distinguish compression artifacts from motion blur and filter artifacts.

**Primary user story** — As a viewer, I want to improve a low-quality episode in a couple of clicks without downloading it, uploading frames or changing players.

**Contributor story** — As a developer, I want to run the same test clips through different filters and compare quality, timing and dropped frames on my GPU.

### 3. First-use experience

1. The viewer opens a regular YouTube video in Chrome and selects the extension icon.
2. The popup shows the decoded source dimensions, displayed output dimensions and availability of GPU processing. It recommends choosing the highest available YouTube stream first.
3. The viewer clicks **Enhance**. The extension starts in **Natural** mode and keeps playback at the current timestamp.
4. **Compare** shows an adjustable divider between the untreated and processed versions of the same frame. The viewer can also switch the entire picture between **Original** and **Enhanced**.
5. The viewer adjusts **Strength**, checks playback statistics or turns processing off. Switching videos resets enhancement to off for the first release.

The comparison tool covers the extension's own processing. NVIDIA VSR is a separate benchmark pass. The extension must not claim to control or detect NVIDIA driver settings without a verified mechanism.

### 4. Release scope

| Priority | Requirement | Acceptance check |
|---|---|---|
| P0 | Support ordinary, non-protected YouTube videos in current stable Chrome on Windows with WebGL available. | A 480p test clip plays in normal, theater and fullscreen modes. Unsupported playback stays native with a short explanation. |
| P0 | Provide a lightweight cleanup and scaling pipeline. | Natural mode reduces visible artifacts where possible. Strength zero bypasses all filters. Output follows the displayed video area up to 1920 × 1080, preserving aspect ratio. |
| P0 | Preserve the YouTube player. | Pause, seek, playback speed, captions, subtitles, keyboard shortcuts, volume and fullscreen work. Controls remain sharp and clickable. No duplicate audio. |
| P0 | Offer an immediate comparison. | Both halves of the divider use the same decoded frame. Switching off restores normal playback without a reload or seek. |
| P0 | Handle overload and errors. | Reduce work when processing falls behind. On GPU loss, inaccessible frames or repeated overload, restore native playback, show the reason and offer retry. |
| P0 | Show local diagnostics. | Display source and output sizes, measured processed fps, missed frames, active mode and fallback reason. Mark unavailable measurements as unknown. |
| P0 | Respect privacy and user control. | Start off. Request only necessary permissions. Send no frames, audio, titles, URLs or diagnostics off-device. Stop on navigation, ad transitions and tab closure. |
| P1 | Add a lightweight neural restoration option. | Ship only after it beats the shader baseline in blind comparisons and meets the same playback targets. |
| P1 | Extend coverage to 360p and 720p. | Report benchmarks separately for each resolution. Avoid promising equivalent quality across inputs. |

**Outside v0.1** — Downloading or exporting videos, live streams, Shorts, DRM bypass, face generation, HDR processing, frame interpolation, 4K output, mobile browsers and a required native companion app.

### 5. Technical approach and risks

**Feasibility milestone** — First prove that Chrome can supply usable frames from the target YouTube player and display a GPU-rendered overlay in fullscreen with captions and controls intact. Use a moving test pattern with a frame counter to check that the output is visible, advances and matches the source timestamp. A frame callback alone cannot detect a black or frozen overlay. Test seeking, resolution switches, ads and navigation between videos. If access fails, leave the player untouched. Use a local test player to isolate processing issues. Revisit the extension scope before committing to a native application.

**Rendering path** — Keep YouTube responsible for decoding, audio and timing. Schedule processing on new video frames. Use a WebGL surface aligned with the visible picture, below player controls and captions. Avoid CPU copies where supported. Process the newest available frame and discard stale work. Never build an unbounded queue.

**First algorithm** — Start with optional mild artifact reduction, edge-aware scaling and adjustable sharpening. Test each step independently against plain scaling. Pay particular attention to skin texture, halos on shirt patterns, shimmering leaves and ghosting around moving hands.

**AI experiment** — Benchmark a compact general-purpose restoration model against the shader pipeline. Real-ESRGAN general-x4v3 is a candidate. Its fixed 4× output may waste work at the target display size. Test a smaller 2× alternative before choosing. Verify model weight redistribution terms, browser compatibility, memory use and measured throughput before bundling.

**Temporal experiment** — Try previous frames first. Future-frame processing would require a separate design for delayed playback, synchronization and seeking. A buffer can absorb timing spikes but cannot compensate for sustained processing below the source frame rate.

### 6. Proposed release gates

Measure on the reference RTX 3070 PC at 1× playback speed. Log Chrome version, GPU driver, source codec, actual decoded dimensions and fps, display size and enhancement settings. Use a stable source and exclude network stalls from rendering metrics.

| Measure | Target |
|---|---|
| Playback | Over 10 minutes of 480p30 playback after warm-up, present at least 99% of eligible source frames enhanced, with no automatic fallback. |
| Processing | 95th percentile processing time at or below 25 ms per frame at 30 fps. Report GPU timing only when measured, separately from CPU submission time. |
| Sync | Added audio/video offset no greater than 50 ms versus native playback, measured with a flash-and-click test clip. |
| Responsiveness | Restore the native picture within 250 ms of switching off. No page reload, timestamp jump or audio interruption. |
| Reliability | Complete 20 seeks, 10 fullscreen toggles and 5 video changes with no persistent black frame, stale overlay or duplicate controls. |
| Privacy | Verify that extension code generates no external network requests during normal playback. |
| Visual quality | Meet the blind preference threshold below before describing the extension as an improvement over RTX VSR. |

### 7. Quality evaluation

Use eight redistributable 10–15 second clips covering talking faces, rapid motion, foliage, patterned clothing, dark scenes, text, camera pans and heavy compression. Produce repeatable 480p inputs from high-quality masters. Reserve two clips until final evaluation. Validate in actual YouTube playback as well.

Run three conditions at matching source quality, viewport and timestamps.

- **A** — Native Chrome scaling with NVIDIA VSR and StreamSharp off.
- **B** — NVIDIA VSR alone at the highest available quality. Confirm activation using the NVIDIA indicator, then hide the indicator for judging.
- **C** — StreamSharp alone with NVIDIA VSR off. Record the exact preset and strength.

Use randomized, unlabeled pairs on the same display. If using recordings, verify first that capture includes the driver's enhancement. Otherwise use live playback with an operator switching settings out of sight. Each of five viewers compares C against A and C against B for all eight clips. Allow ties. Ask which version they would watch for a full episode and record objectionable artifacts.

**Decision rule** — Require at least 24 wins out of 40 judgments against each baseline, counting ties as non-wins. Treat this small panel as a pilot. Report the results for these clips and viewers only. Rework any clip where three or more viewers report distracting flicker, ghosting or distorted faces. If StreamSharp only beats native scaling, publish the measured trade-offs and avoid claiming superiority to NVIDIA VSR.

### 8. Delivery plan

| Milestone | Deliverable | Exit decision |
|---|---|---|
| 0 · Playback proof | Unpacked Chrome extension with a passthrough overlay and frame counters | Continue if normal and fullscreen playback preserve controls, timing and frame access. |
| 1 · Working prototype | Natural mode, strength control, split view, diagnostics and automatic fallback | Run the reference performance tests. Fix playback issues before adding a model. |
| 2 · Quality trial | Repeatable clip set, benchmark report and blind comparisons | Keep the simplest approach that meets quality and playback gates. If quality falls short, test one compact neural model. |
| 3 · Public preview | Source, reproducible build, installation guide, test results and known limitations | Release as an experimental preview with supported configurations and measured results clearly identified. |

### 9. Open-source deliverables

- Proposed project license is Apache-2.0 for original code, pending dependency review. Document third-party code, model weights and test media separately.
- Include a one-command local build, unpacked-extension instructions, troubleshooting guide and a sample benchmark report.
- Provide a filter interface with input dimensions, output dimensions, timing and cleanup hooks so contributors can compare implementations.
- Include an issue template that asks for hardware, browser version, source resolution, settings and reproduction steps. Never require a user's viewing history or video upload.
- Use [quntaniks/StreamSharp](https://github.com/quntaniks/StreamSharp) as the canonical repository in release notes and distribution links.

### 10. Starting references

- [Chrome Video Upscaler](https://github.com/havokentity/chrome-video-upscaler) — Reference implementation for WebGPU and WebGL2 video overlays.
- [Sharpview](https://github.com/skateddu/sharpview-fsr-video-upscaler) — Browser-based scaling and comparison point for the shader implementation.
- [Real-ESRGAN](https://github.com/xinntao/Real-ESRGAN) — Candidate general-purpose restoration models.
- [NVIDIA App release highlights](https://www.nvidia.com/en-us/software/nvidia-app/release-highlights/) — Driver enhancement settings and status indicator for baseline testing.
