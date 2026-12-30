# StreamSharp Live Detail on this RTX 3070

## Start and compare

1. Stop the previous companion with Ctrl+C. Run `Start-Live-Detail.cmd` in this directory. Keep its window open. It checks both local pairing files before loading the GPU models.
2. At `chrome://extensions`, reload the unpacked extension from the **extension** directory beside this file. Disable older copies. Refresh the YouTube watch page.
3. Choose 360p on a regular 640 × 360 SDR video. Select **Live Detail** in StreamSharp and enable it. The popup should change from **Connecting** to **Connected** and the companion should print **Extension connected on 48739**.
4. Enable **Compare A / B**. The left side is the original decoded frame enlarged with bicubic interpolation. The right side uses the same pixels plus enhancement. Drag the handle, use the popup slider or focus the handle and use the arrow keys. Home and End move to 10% and 90%. Pausing or seeking requests a fresh reference for that exact frame. Wait for **detail ready**. A missing neural reference is labeled **WAITING FOR DETAIL**.

## Connection diagnostics

I reproduced the old start-companion prompt by loading an extension with a different key while the host was listening. The workspace keys matched when inspected. The cause in the original browser profile remains unknown. The old popup kept a stale status and mapped a failed handshake to the same message as an offline companion.

The new host distinguishes a listener from an authenticated session. An extension-origin WebSocket on loopback exchanges the private capability before video is accepted. The new Live Detail path keeps it out of URLs. Only one tab may use the GPU worker. The popup refreshes while open. Transient failures restore the native player and retry with backoff. **Retry connection** restarts the bridge immediately.

| Message | Action |
| --- | --- |
| Pairing mismatch or missing pairing file | Check the unpacked extension path printed by the launcher. Reload the matching copy, then refresh the video. Keep the key files private. |
| Busy | Turn off Live Detail in the other tab, including paused tabs. |
| No handshake, timeout or WebSocket 1006 | Check the launcher output, the updated host executable, loopback access and Chrome permissions. 1006 alone cannot identify the cause. |
| Bridge did not load | Reload the unpacked extension and refresh the watch page. |
| Connected, wrong input size | Select 360p and wait for the resolution switch. |
| No frames returned | Check the companion window for GPU errors. Restart it if necessary. |

## Image processing

The paired Rust companion accepts local requests on loopback. Mode 18 sends RGBA source frames to the local companion. A PyTorch CUDA graph runs GFPGAN 1.4 on the largest detected face. A TensorRT FP16 Real-ESRGAN general x4v3 network builds background detail. The two results form a signed luma adjustment. OpenCV DIS estimates motion. The companion identifies the age of the neural reference in the first motion sample's alpha byte. The extension keeps a short history of source frames and matches responses by frame ID. It discards stale references after seeks and cuts. No video frames go to a remote enhancement service.

The renderer now draws with the browser's video frame callback instead of waiting in a fixed 36 ms queue. WebGL 2 refines motion at 160 × 90, estimates subpixel displacement and confidence at 320 × 180, then blends reliable detail onto a bicubic 1920 × 1080 base. When a reference is unavailable, the current frame can still be drawn using the base alone.

The 30 FPS figure refers to the renderer. Neural updates arrive less often, typically every 2–3 frames on the studio clip. Live mode substitutes a single-frame background model for the bidirectional RealBasicVSR passes used offline. It can lose fine eye and mouth detail during motion. Texture and lettering can be invented. It does not promise pixel parity with the offline version.

The face blend uses local contrast to constrain GFPGAN luminance changes. It attenuates low-frequency shading changes and smoothly limits extreme residuals. It applies less detail to flat skin than to supported edges. The model weights and background enhancement are unchanged.

## Verification

Tests ran in temporary Chrome profiles. For performance and comparison captures the test disabled DirectComposition and accelerated video decoding. Chrome reported `directComposition=false`, `video_decode=disabled_software` and ANGLE on the NVIDIA GeForce RTX 3070. This excluded the NVIDIA video-processor VSR path for these runs. The global driver toggle and regular browser profile were left alone. Audio was muted during the throughput tests.

| Approximately 10 s per run | Source FPS | Draw FPS | Captured FPS | Neural reference | Source drops | Submission median / p95 | Latest reply median / p95 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Public YouTube, run 1 | 29.97 | 29.97 | 29.87 | 293/300 | 0 | 3 / 4 ms | 41 / 64 ms |
| Public YouTube, run 2 | 29.95 | 29.95 | 29.95 | 290/300 | 2 | 3 / 4 ms | 41 / 69 ms |
| Local studio fixture | 29.99 | 29.99 | 29.99 | 300/300 | 0 | 2 / 3 ms | 21 / 30 ms |

The public runs used [Big Buck Bunny at 120 seconds](https://www.youtube.com/watch?v=aqz-KE-bpKQ&t=120s) at normal speed. Input was 640 × 360 and the canvas was 1920 × 1080. The first development run captured only 25.66 FPS and reconnected twice. Clearing the pending reply timer at scene cuts eliminated those interruptions in both subsequent runs. Each completed with a single connection. These short captures cannot establish sustained 30 FPS on every video.

Submission measures capture start to WebGL draw submission. Latest reply measures the time from starting capture to the latest companion reply sampled at each draw. The renderer reprojects prior detail while work proceeds asynchronously. Some frames use a fallback while waiting. Neither timing measures monitor latency. In a separate 13-event local flash and click test the median absolute gap between native and enhanced flashes was 6.2 ms, p95 9.6 ms. Enhanced flashes led the audio by a median 7.6 ms.

## Matched face comparison

The 120 studio timestamps come from the 360p fixture derived from the 1080p clip in `tools/pairs21.ps1` and `tools/pairs22.ps1`. Each test captured the actual 1920 × 1080 WebGL canvas and used the same H.264 encoder. The four-second side-by-side video remuxes the original audio. It shows an enlarged 360p input on the left and the live output on the right. The 1080p source was only used for evaluation.

Mean absolute error in 8-bit luma levels against the matched 1080p source is lower for a closer match. Fine detail compares high-pass luma after subtracting a Gaussian blur. Temporal error compares consecutive frame differences at fixed pixel positions within the tracked crop. It includes alignment error and motion. It is an indirect check for instability.

| Region and error | Enlarged OG | Previous face blend | Updated face blend |
| --- | ---: | ---: | ---: |
| Face luma | 1.035 | 2.602 | 1.574 |
| Face fine detail | 0.730 | 1.302 | 0.934 |
| Face temporal | 0.941 | 2.037 | 1.351 |
| Eye region luma | 1.253 | 3.561 | 2.215 |
| Forehead luma | 1.376 | 2.042 | 1.426 |
| Cheek luma | 0.999 | 1.881 | 1.198 |
| Helmet luma | 2.180 | 5.209 | 5.263 |

The updated blend tracked this face more closely than the previous one. The enlarged original still had the lowest error. Generated hair, skin and lettering can differ from the source. The helmet metric slightly worsened between runs. Timing, asynchronous reference selection and compression can affect measurements. This single clip cannot establish artifact-free output or a general gain in naturalness.

## Repeating checks

Stop other companions before testing. `Start-Live-Detail.cmd --check` runs the local studio benchmark. From the repository root with the launcher environment set, run these individually.

- `node tests/live-detail.mjs` uses the public YouTube stream and checks the paused split.
- `node tests/live-connection.mjs mismatch` uses a temporary extension with a dummy key.
- `node tests/live-connection.mjs` checks paused activation, drag, arrow keys, paused seek, busy session and companion restart.
- `node tests/playback-matrix.mjs` checks playback and recovery across modes.
- `python tests/live-history.py` checks reference age, scene cuts, stale packets and resets.
- `node tests/live-detail.mjs fixture --capture original` and `node tests/live-detail.mjs fixture --capture candidate` write separate 120-frame captures under `target/qa30`. Decode each capture with FFmpeg using `vflip,scale=in_range=pc:out_range=tv:out_color_matrix=bt709,format=yuv420p` to a raw .yuv file of the same stem. Run `python tests/live-face-quality.py original candidate` with the local 1080p reference and tracked landmarks present.

## Local dependencies

The launcher uses this machine's Python 3.12, the workspace PyTorch, OpenCV, ONNX and TensorRT installations, the existing private extension pairing, target/general20.plan, target/v25/yunet.onnx and target/v25/study/more/fast.onnx. The local GPU plan and weights are not bundled for redistribution. The face graph can be regenerated from this specific GFPGAN export at target/v25/model.onnx using nr/trt/live/prepare_face.py. The background engine uses the existing nr/trt/build_engine.py procedure. Rebuild the Rust host with cargo build --release --locked --manifest-path nr/trt/Cargo.toml --target-dir target/trtbin. Keep the pairing files private.
