# StreamSharp improvement plan

**Goal** — Make older YouTube footage more pleasant to watch at 1920 × 1080 on an RTX 3070. Preserve facial expressions, keep background detail stable in motion and sustain a live 30 fps workload with synchronized audio.

**First decision** — Freeze FaceMotion Clean as the control. Spend the next experiment finding out how much detail the source and neighboring frames can support. Keep the existing presets available for comparison and pause work on extra sharpening, grain and new presets.

The primary input for this plan is 640 × 360, matching the Kitchen Nightmares upload. Keep the [PRD](PRD.md) test at 480p as a separate follow-up. A 1080p output size alone says nothing about recovered detail.

## What the last tests tell us

| Observation on the RTX 3070 | Consequence for the next experiment |
|---|---|
| [FaceMotion Clean](FACEMOTION.md) achieved 29.97 fps over 22 seconds after warmup. Startup stuttered and the two face tests showed weaker fine-edge correlation. | Use it as the live baseline. Measure startup, fine detail and motion separately. |
| [Scene](SCENE.md) increased contrast on the fence and foliage. The trees still looked soft. [RCAS](RCAS.md) increased error on both reference faces. | Test whether aligned frames contain additional structure before emphasizing edges. |
| [RealBasicVSR](nr/realbasicvsr/README.md) processed 150 frames in 33.442 seconds, or 4.485 fps. The eye and cheek showed artificial lines. | It would need about 6.7× the throughput for 30 fps. Keep it offline for diagnosis. Exclude its artificial texture from training targets. |
| The same episode has no verified HD reference here. The earlier VSR capture used an unknown quality level. | Use the episode for visual regression and recapture VSR before making a comparison claim. |

## 1. Establish what can be recovered

**Deliverable** — One matched comparison reel and a short error report. Complete this before training another model.

1. Keep the existing 150-frame Mill Street Bistro sample starting at 6m49.284s. Review the fence, foliage, moving goat, eyes, cheek and shirt at normal speed. Include full frames and equal-size crops. Save lossless stills for checking compression introduced by the reel.
2. Collect eight licensed, redistributable HD clips of 10–15 seconds each. Cover speaking faces, fast turns, foliage, fabric, low light, text, pans and heavy compression. Include one shot where the background is intentionally out of focus. Reserve two clips unseen until final evaluation. Keep all shots of the same person or scene in one split.
3. From the HD masters, make matched 360p inputs with several levels of blur, downsampling and compression. Include a second encode to mimic reuploads. Keep the master, degradation settings and timestamps together. Compare the original upload separately because its processing history is unknown.
4. Run Clean with the current frame alone, then with one and three previous frames. On the same crops compare those outputs with a slower, carefully aligned offline reference. Inspect whether thin fence bars separate, individual leaf edges persist across frames and eye contours stay in place. Check for trails at cuts and on newly revealed backgrounds.
5. Record luma PSNR, edge correlation and motion-compensated temporal error in visible regions. Also score face and background crops separately. Review flicker at normal speed. An unusually smooth result can have low temporal error while losing useful detail.

| Finding | Decision |
|---|---|
| Better offline alignment reveals real detail that Clean misses | Prioritize alignment and confidence estimation in step 2. |
| Clean loses texture even on stationary shots with a sharp HD reference | Test the cleanup stage separately and reduce unnecessary smoothing before changing the network. |
| The HD master itself shows defocus or motion blur | Preserve it. Treat added outlines and patterned skin as defects. |
| The source lacks repeatable detail across frames | Prefer a higher-quality upload when available. Keep uncertain areas soft and avoid generating false detail. |

## 2. Test a compact video model

**Hypothesis** — A model that carries aligned features between frames can preserve more real structure than the current local patch predictions at a similar cost. Test one change at a time.

| Experiment | Change | Keep it only if |
|---|---|---|
| A · Cleanup | Compare Clean with reduced cleanup on stable, low-noise regions. Keep the same reconstruction weights. | Background edges and hair improve without bringing back block boundaries or crawling noise. |
| B · Motion | Compare the current search with coarse-to-fine motion estimated at reduced resolution. Reject inconsistent matches, occlusions and scene cuts. Reset history on seeks and size changes. | Pans and head turns show fewer trails and better edge alignment than A. |
| C · Reconstruction | Reuse a small set of low-resolution features from the previous frame. Predict a bounded 3× residual and fall back to the current frame where confidence is low. | The improvement remains visible after comparison labels are hidden, and timing stays within budget. |

Train on paired HD sequences with realistic degradations. Balance faces, backgrounds and moving boundaries. Include varied skin tones, lighting, facial hair, glasses, grass and thin repeated patterns. Use the HD master as the target. Begin with reconstruction loss, then test edge and motion consistency terms individually. Reject checkpoints that invent eyelashes, cheek grids, outlines or repeating leaf patterns. Keep the Kitchen Nightmares clip out of training.

Before using RealBasicVSR as a reference, compare the Rust port and upstream inference on identical short sequences. Check RGB order, cleaning iterations, flow direction, warp coordinates, precision and chunk boundaries. If the upstream result also distorts faces, retire it from the face-restoration experiments.

## 3. Make live playback reliable

Keep the Rust engine and YouTube’s playback clock. Start profiling alongside step 1 so the model experiments have a measured time budget.

- **Startup** — Show the native video while the shader compiles and history initializes. Switch only after the first valid enhanced frame. Measure time to first enhanced frame and extra browser drops across five cold starts.
- **Frame budget** — At 30 fps, each frame has 33.3 ms. Target 25 ms or less at the 95th percentile for processing. Measure upload, motion, reconstruction and composition separately. Record GPU time separately from CPU submission and avoid GPU-to-CPU copies during live playback.
- **Playback** — Run three 10-minute tests on real 30 fps material and a separate normal-speed episode test. The episode runs at 23.976 fps. Its 1.25× run is a useful load test. Report unique enhanced frames, missed deadlines, fallbacks, GPU memory and temperature. Exclude cached frames from live inference counts.
- **Recovery** — On a missed deadline, show the current source frame. Never hold an old face over new audio. Clear stale history after a seek, cut, ad transition or resolution change. Verify that disabling enhancement restores native playback immediately.

## 4. Decide whether to ship

Use the [PRD release criteria](PRD.md) for each input resolution independently. The thresholds below are proposed tests. The current builds have only short-run results.

| Area | Pass condition |
|---|---|
| Live playback | Each 10-minute test enhances at least 99% of eligible frames, with no automatic switch to a lower mode. Processing p95 stays at or below 25 ms. |
| Audio and controls | Added A/V offset stays within 50 ms of native playback on a flash-and-click clip. Switching off restores native video within 250 ms. |
| Reliability | Complete 20 seeks, 10 fullscreen toggles and 5 video changes without stale overlays, black frames or duplicate controls. Verify local-only frame processing. |
| Visual preference | Five viewers judge eight randomized, unlabeled clips against native Chrome and RTX VSR separately. Require at least 24 wins out of 40 against each. Ties count as non-wins. |
| Artifacts | Rework any clip where at least three viewers flag distracting flicker, ghosting or face distortion. Inspect foliage and skin separately even if the overall vote passes. |

For every comparison, lock input quality, timestamps, viewport and playback rate. Enable only one enhancement path at a time. Record the driver, browser, preset and VSR quality. Verify VSR activation and confirm that recordings include the effect. If capture misses it, use live blind switching. Ask viewers which version they would watch for a full episode.

**Release decision** — If the candidate wins only against browser scaling, describe that narrower result. If it wins visually but misses the live budget, offer it as an optional offline experiment. If it fails both, keep Clean and stop adding modes. A passing pilot supports a claim about the tested clips, viewers and hardware only.

## Next review

Bring the matched reel, a face and background scorecard, cold-start measurements and a per-stage timing breakdown. Decide whether to invest in cleanup, motion alignment or source quality. Begin another training run only when one of those comparisons identifies a specific failure the model can address.
