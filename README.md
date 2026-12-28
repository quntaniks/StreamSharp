# StreamSharp · 0.20

The experimental [Real-ESRGAN TensorRT FP16 mode](nr/trt/README.md) uses a local Rust companion to enhance 640 × 360 YouTube video to 1920 × 1080. Two 10-second Chrome tests on an RTX 3070 displayed 29.2 and 29.8 enhanced fps with a 23.976 fps episode playing at 1.25×. Skin can look smooth and fine background textures can flicker. The overlay adds latency while audio remains on the original player.

The extension also includes the 0.19 Evidence Bank and Compact CNN modes for 360p input. These run without the TensorRT companion.

## Earlier models

[FaceMotion Clean](FACEMOTION.md) remains the default. To try the experimental [Wide 3× model](WIDE.md), build and load the extension, select 360p on a 640 × 360 YouTube video and choose **Wide 3×** at 65% strength. It uses the current frame and three earlier frames to reconstruct a 1920 × 1080 image. The JEPA-inspired training objective adds no playback lookahead.

On an RTX 3070, Wide averaged 29.91 fps in a 10-second YouTube test at 1.25× playback after warmup. Preparation took 24 seconds. Face detail improved slightly on reference crops, while foliage results were mixed. The tests do not establish a quality advantage over RTX VSR. See [training and measurements](WIDE.md) and the earlier [Direct 3× design](DIRECT3.md).

For separate Veyra workflows see [clip export](nr/README.md), [cached previews](nr/INLINE.md) and [external 720p playback](nr/LIVE.md). Direct 3× runs independently of Veyra.

See [texture and face tests](TEXTURE.md) for 0.7 results and [model training](DISTILLATION.md) for the underlying 0.6 network.

A Windows video player and Chrome extension powered by one Rust/WebAssembly renderer. This preview uses a trained FSRCNNX super-resolution network, two-frame processing and a lighter spatial filter. Playback requires no CUDA installation. The optional training tools use CUDA. No DLSS, RTX Video SDK or TensorRT is included.

## Windows

Run **StreamSharp.exe** on 64-bit Windows with a current Edge or Chrome installation. No Rust installation is needed to run the packaged build. The executable is an unsigned development build. It starts a loopback server and opens its embedded player in a separate browser app window using a dedicated profile under %LOCALAPPDATA%/StreamSharp/Player.

- Try the included eight-second landscape, open a browser-supported video, or drop a file into the window. For broad compatibility try an H.264 MP4 or a WebM.
- Use **Compare** and drag the line. The left side is bilinear scaling, the right side is filtered. Turning enhancement off exposes the native video. Driver-level enhancements are outside this control.
- **Temporal** combines reconstructed luminance with a motion-adaptive previous-frame blend. Start with modest noise reduction for moving faces. **Lightweight** uses single-frame sharpening. Try it if you see trailing edges.
- Use Space for playback, F for fullscreen and Esc to exit fullscreen. Click the video to pause in fullscreen. Close the window to stop the app. Allow a few seconds before reopening. If an abnormal exit leaves the port occupied, the host times out after 150 seconds.
- Run `StreamSharp.exe --cpu` for the lower-resolution CPU path. It processes a maximum of 853 × 480. CPU mode uses a spatial filter.

## Chrome extension

1. Run the [source build](#build-from-the-source-folder) to generate the WebAssembly files in **extension**. Open `chrome://extensions`, enable **Developer mode**, choose **Load unpacked** and select the folder containing manifest.json.
2. Open or refresh a regular www.youtube.com watch page. Play the video, open StreamSharp from Chrome's extensions menu and switch it on.
3. Use **Use desktop settings** to copy the two sliders and processing mode from the running desktop app. This is a one-time import. The extension can run by itself.
4. Switch the enhancement off to return to native playback. Ads, protected video and navigation can reset enhancement. Re-enable it after returning to the video.

The extension runs on YouTube watch pages. Desktop preset import uses loopback port 48736. Only the optional external Veyra mode sends silent video to a local helper on port 48737. In-page rendering keeps the video in Chrome.

## What the engine does

Rust runs the desktop host, controls, frame history, WebGL dispatch and CPU fallback. WebAssembly runs the shared engine inside both browser contexts. GLSL executes on the graphics backend. JavaScript handles browser events, Chrome APIs and generated WebAssembly bindings. The project is not literally 100% Rust.

On WebGL 2 with floating point render targets, Temporal mode uses a fine-tuned 16-channel FSRCNNX 1.1 model for sources up to 1280 × 720. Its 34 passes reconstruct luminance at 2× source size before fractional scaling and detail adjustment. For 640 × 360 inputs, the new Direct 3× network also predicts nine output pixels per input pixel using motion-aligned history. The extension reports Direct 3× or Portrait depending on the input size. Larger videos or unsupported configurations use a simpler residual filter trained on synthetic edges. For lower latency choose Lightweight. First use can pause briefly while the GPU compiles the model. The CNN receives a second channel with attenuated frame differences. Noise reduction scales this channel. At 0% it is disabled. The fallback uses a five-position history search. Seeking and source changes clear the history. There is no generation of missing faces. It can sharpen compression artifacts or smear movement.

GPU output fits within 1920 × 1080, preserving source aspect ratio. The displayed size depends on the player. WebGL capabilities determine support, without a GPU model allowlist. If WebGL is absent the engine tries the CPU path. A driver, codec or shader failure can still prevent enhancement. If that happens disable the extension, or use the desktop CPU flag. Browser-accessible playback is required. There is no claim of support for every NVIDIA card or superiority over NVIDIA VSR.

## Verification

See DISTILLATION.md for live playback results, the full Real-ESRGAN offline command and limitations.

## Build from the source folder

Use Rust stable for Windows x64, the wasm32-unknown-unknown target and wasm-bindgen-cli 0.2.105. The tested Rust toolchain was 1.100.1 on x86_64-pc-windows-gnu. Run in PowerShell from this folder.

```powershell
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.105 --locked
./build.ps1
cargo test --workspace
```

The build writes target/release/streamsharp.exe and the unpacked extension. The shipped sample and learned coefficients are included. The FSRCNNX shader comes from igv. To regenerate the sample and fallback model, compile tools/sample.rs or tools/train.rs with rustc -O and run the resulting utility from the source root. The sample generator needs FFmpeg with libx264. Changes to embedded assets require rebuilding the executable.

Optional integration tests use Node.js, playwright-core 1.57.0 and Chrome in temporary profiles. Close StreamSharp first so the tests can bind its port.

```powershell
npm install --no-save --package-lock=false playwright-core@1.57.0
node tests/player.mjs
node tests/extension.mjs
node tests/extension.mjs --live
```

The final command visits a public YouTube video. Ads, sign-in requirements and site changes can affect that test. For the short 480p sample use FFmpeg to transcode ui/lake.mp4 at 854 × 480 and 30 fps, use a clip at least 35 seconds long and run node tests/player.mjs sample.mp4 30.

See [third-party notices](THIRD-PARTY.md) for FSRCNNX and rebuild instructions. This local experimental combination includes GPL-3.0-only Veyra shader code. See LICENSE, VEYRA-NOTICE.md and the included source. The source includes Cargo.lock for dependency versions. See [PRD.md](PRD.md) for goals beyond this preview.
