# StreamSharp 0.17 · RTX 3070 playback and picture quality

**Keep FaceMotion Clean as the default.** The experimental Reupload model improved reconstruction slightly on double encodes and lost detail on cleaner inputs. In the Kitchen Nightmares comparison the fence and foliage still look soft. I see no convincing improvement over RTX VSR in facial detail. A 1920 × 1080 canvas does not establish native HD quality.

## Try the local build

Open Chrome's extensions page, enable Developer mode and choose **Load unpacked**. Select the StreamSharp-017 folder. Keep just one copy of StreamSharp enabled. For an isolated test turn off NVIDIA video enhancement, reload the episode, select 360p and choose **Reupload test · 360p**. Enable enhancement and allow several seconds for preparation. The new path requires exactly 640 × 360. Keep strength at 65 for the tested setting. Return to Clean for normal viewing.

Open StreamSharp-017-blind.html in Chrome beside the four comparison MP4 files. Vote on six randomized pairs. The page reveals the labels at the end. This is a private viewing aid. Automated tests exercised its buttons and did not contribute viewer votes.

## What changed

The Rust/WASM player uses a direct 3× luma prediction with the current frame and up to three earlier frames. Reupload skips the older 34 processing stages, uses scaled source color and bypasses manual cleanup. The extension keeps native video visible while shaders link and clears the overlay on seeks. Audio remains with YouTube.

The RTX 3070 fine-tuned all FaceMotion weights over 24,000 updates using 2,496,000 training patches and 16,384 validation patches. Training mixed face regions with full scenes, used the HD signal as the target without extra sharpening, and added blur and second encodes to the existing compression variants. The selected checkpoint at 10,000 updates reached 26.6468 on the normalized validation measure, up from 26.5914. The episode was excluded from training.

## What the reference frames show

Eight 10-second excerpts from [Tears of Steel by the Blender Foundation](https://mango.blender.org/about/) provided matched HD references. Each score uses 18 consecutive frames beginning three seconds into a clip, with a 512 × 288 center crop and 16-pixel excluded border. The second encode adds a 0.5 sigma blur and H.264 CRF 29. The two reserve clips were scored after checkpoint selection. Training also used this film, so scene and identity overlap limits generalization. These are diagnostic samples, not independent release validation.

| Input | Clean PSNR → Reupload, dB | Edge correlation ↑ | Motion error ↓ |
|---|---:|---:|---:|
| Single encode | 31.520 → 31.385 | 0.7228 → 0.7215 | 4.938 → 4.940 |
| Double encode | 27.970 → 28.051 | 0.6056 → 0.6077 | 5.792 → 5.807 |

These are equal-weight means across eight crops per input. PSNR compares reconstructed brightness with the HD reference. Motion error tracks changes in reconstruction error using matched HD blocks, excluding flat or unreliable matches. Reupload improved double-encode PSNR in 8/8 crops and edge correlation in 6/8, but worsened motion error in 7/8. Single-encode PSNR fell in 8/8. More edge energy alone can mean exaggerated noise.

| Crop | Single encode, Clean → Reupload | Double encode, Clean → Reupload |
|---|---:|---:|
| Face | 36.577 → 36.402 dB | 31.240 → 31.310 dB |
| Foliage | 30.276 → 30.101 dB | 26.274 → 26.343 dB |

### Which experiments helped?

- Removing cleanup alone changed two face checks by about 0.001 dB. It does not explain most of the missing texture.
- The offline Rust test held the original FaceMotion weights fixed and sampled 840 low-resolution positions per frame over 15 frames per input. Current, one and three prior frames gave 31.38, 31.46 and 31.49 dB on single encodes. Three previous frames helped in all 16 cases versus current alone.
- Exhaustive ±8 pixel matching with 7 × 7 patches, reverse checks and subpixel refinement averaged 31.477 dB versus 31.490 for the local search. A separate coarse search in the browser also failed to give a consistent gain.
- Reusing nine aligned residual features with bounded updates and a confidence threshold changed the single-encode mean by +0.001 dB and the double-encode mean by −0.0004 dB. This offline prototype used fixed blending. A learned recurrent network remains untested. Neither experimental search nor recurrent blending ships in the player.

## Live playback

Windows, RTX 3070, driver 621.47, Chrome 159.0.8154.113, isolated headless profiles. The [episode](https://www.youtube.com/watch?v=FayGQYszBJY&t=409s) runs at approximately 23.976 fps. Both live tests used muted playback with audio decoding, 640 × 360 input, 1920 × 1080 output and 22-second measurement windows after warmup.

| Speed | First enhanced frame | Canvas frames | Captured fps | Browser drops during window |
|---|---:|---:|---:|---:|
| 1× | 7.06 s | 528 | 24.00 | 0 of 528 |
| 1.25× | 8.54 s | 658 | 29.91 | 1 of 660 |

Before measurement Chrome reported 7 and 17 drops respectively since page load. The faster run tests throughput. The extension does not interpolate frames.

### Three 10-minute tests

These used the unpacked extension on a simulated YouTube page with a looping local 30 fps source. Tests began after preparation. Other local work ran during trial 1.

| Trial | Ready | Captured frames | Video callbacks | Canvas fps | Browser drops | Hidden callbacks | Disable |
|---|---:|---:|---:|---:|---:|---:|---:|
| 1 | 6.00 s | 17,946 | 17,947 | 29.91 | 76 | 6 | 3 ms |
| 2 | 6.22 s | 17,997 | 17,995 | 29.99 | 0 | 10 | 14 ms |
| 3 | 5.97 s | 17,997 | 17,994 | 29.99 | 0 | 7 | 13 ms |

Canvas capture and source callbacks use different clocks. Counts can include repeated frames. These runs demonstrate sustained throughput but do not certify 99% unique enhanced frames or per-frame deadline recovery. All ended in Reupload mode. Trial 1 also passed 20 seeks, 10 fullscreen toggles and five source changes with one visible, nonblack overlay at each check. These checks cannot detect every transient stale frame. Across 55 device-wide samples, GPU memory use ranged from 1,736 to 2,200 MiB and temperature from 56.1 to 60.7 °C.

### Separate timing probe

On a 13-second local flash-and-click clip, 386 measured draws had GPU median 2.00 ms, p95 3.02 ms and maximum 7.65 ms. GPU query p95 was 2.98 ms for combined motion and reconstruction and 0.044 ms for composition. The upload query returned effectively zero, so upload cost remains unresolved. CPU submission p95 was 1.60 ms. These measurements exclude display latency, decoding and startup. Across 13 paired clicks, the absolute difference between native and enhanced flash arrival had median 7.6 ms and maximum 8.5 ms. This is a capture proxy for added delay. Speaker-to-screen sync remains unverified.

## Comparison limits and decision

The matched 150-frame reels begin at 6m49.284s. Original uses bilinear scaling. The earlier NVIDIA capture has an unknown quality setting. The episode lacks a verified HD master. The two PNGs show original, NVIDIA and Reupload from left to right, before MP4 encoding. The full-frame MP4 contains Reupload alone.

Do not promote the experimental path. The largest missing evidence is an independent scene and identity split, a fresh verified VSR recording at a documented setting and the planned five-viewer trial. RealBasicVSR parity with upstream remains unverified. Before further training, compare a better source of the same shot and measure how much detail survives at 360p. Preserve natural defocus and avoid adding artificial skin or leaf texture.

## Reproduction files

The repository contains tools/reference_clips.ps1, tools/reencode.ps1, tools/facemotion.rs, tools/alignment.rs and the tests quality.mjs, stability.mjs, flash.ps1 and timing.mjs. They use local source media and build outputs. The output folder includes StreamSharp-017-scores.csv, StreamSharp-017-alignment.csv, StreamSharp-017-stability.jsonl and StreamSharp-017-timing.json.
