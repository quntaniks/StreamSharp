# StreamSharp 0.15 • RealBasicVSR

In Chrome disable older StreamSharp builds at chrome://extensions. Turn on Developer mode, load the unpacked StreamSharp-RealBasicVSR folder and refresh [Kitchen Nightmares S06E11](https://www.youtube.com/watch?v=FayGQYszBJY&t=383s). Select 360p and enable RealBasicVSR (cached clip) or RealBasicVSR blend (cached). Start at 6m23s to give the fallback shader time to compile. The restored clip covers 6m49.284s through 6m55.540s. Outside this interval StreamSharp falls back to live FaceMotion Clean at 360p. Audio and seeking stay with YouTube. Clean remains the default.

## Measurements

The [authors’ RealBasicVSR x4 checkpoint](https://github.com/ckkelvinchan/RealBasicVSR#inference) loaded 320 EMA tensors in the local Rust runner. The implementation follows [OpenMMLab BasicVSR](https://github.com/open-mmlab/mmagic/blob/main/mmagic/models/editors/basicvsr/basicvsr_net.py) and [RealBasicVSR](https://github.com/open-mmlab/mmagic/blob/main/mmagic/models/editors/real_basicvsr/real_basicvsr_net.py). It uses a single cleaning pass, six SPyNet levels in float32, mixed precision bidirectional propagation, and 4× reconstruction followed by antialiased bicubic resizing to 1080p. We used 50-frame chunks with two context frames either side where available. This is a Rust port using PyO3 with PyTorch 2.6 CUDA 12.4 as its tensor runtime. Numerical parity with the upstream Python implementation has not been established.

- On the RTX 3070, 150 frames took 33.442 seconds including GPU readback and RGB writes, excluding loading and video encoding. Throughput was 4.485 fps. Peak allocated tensor memory was 2,961 MiB.
- In a temporary Chrome profile the prepared raw model clip displayed all 150 distinct frame indices at 29.97 fps. The blend displayed 148 at 29.59 fps, with two browser-reported drops. Both were measured after warmup at 1.25× on a 23.976 fps source. Startup stutter remains. The test counted canvas updates, not physical display refreshes. YouTube was muted during testing.
- The comparison movies use the original 150 saved 640 × 360 frames at native cadence, the prior RTX VSR capture at an unknown quality setting and separately aligned audio. The original panel is enlarged using bilinear filtering. The blend mixes 32% RealBasicVSR with 68% FaceMotion Clean. Video exports use the RGB render. The extension cache uses high-quality JPEG.

The raw model creates artificial lines on the cheek and eye. The blend reduces them. No HD reference exists in this test.

## Prepare other clips locally

Use PowerShell from the StreamSharp repository root. The current workspace has the runtime, checkpoint and executable prepared under target. To rebuild use Python 3.12, FFmpeg and Rust with Cargo.

~~~powershell
python -m venv target/rbenv
target/rbenv/Scripts/python -m pip install torch==2.6.0 --index-url https://download.pytorch.org/whl/cu124
$env:PYO3_PYTHON=(Get-Command python).Source
cargo build --release --locked --manifest-path nr/realbasicvsr/Cargo.toml --target-dir target/rbcargo
~~~

Use the authors’ Dropbox RealBasicVSR.pth file named target/rbAuthor.pth. The preparation script checks the SHA-256 recorded for this version. Supply a short constant-rate 640 × 360 clip, its YouTube ID and the episode time of its first frame. The tool stores raw intermediates under target. Allow roughly 1 GB per 150 frames plus JPEG cache space. Reload the unpacked extension after preparing it.

~~~powershell
./nr/realbasicvsr/prepare.ps1 -VideoId FayGQYszBJY -InputVideo ./clip.mp4 -FirstFrameSeconds 409.283875 -ExtensionDirectory ./extension -Checkpoint target/rbAuthor.pth
~~~
