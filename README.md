# StreamSharp

**Sharper streams. Better viewing.**

StreamSharp is a planned Chrome extension for improving low-resolution YouTube videos during playback. The first goal is to make compressed 480p footage look clearer on a 1080p screen while keeping faces natural and motion smooth.

> **Project status** · Design stage. This repository contains the [product requirements](PRD.md). There is no installable extension yet.

## How it will work

1. **Enhance** a video from the extension popup. Processing stays on your GPU.
2. **Compare** the original and enhanced picture with a draggable divider. Both sides show the same moment.
3. **Adjust** the strength or return to the original picture without losing your place.

YouTube will handle playback, audio, captions and seeking. StreamSharp will process the picture locally. If the GPU falls behind, the extension will reduce processing or return to native playback.

## What we're building first

| Milestone | What we'll check |
| --- | --- |
| Playback prototype | A moving picture stays visible and in sync through seeks, fullscreen changes and navigation. |
| GPU filters | Gentle artifact reduction, scaling and sharpening keep up with 480p video at 30 fps. |
| Quality comparison | Viewers compare the same clips with native Chrome scaling, NVIDIA RTX Video Super Resolution and StreamSharp. |
| Public preview | Publish a reproducible build, installation instructions, benchmark results and known limitations. |

The first test setup is Chrome on Windows with a GeForce RTX 3070 and a 1080p display. These are test targets. We haven't established whether StreamSharp can outperform RTX Video Super Resolution.

We'll start with lightweight shaders. A neural restoration mode will follow only if it improves picture quality while meeting the same playback targets.

## Help shape the project

Read the [test plan and release criteria](PRD.md#6-proposed-release-gates) or [open an issue](https://github.com/quntaniks/StreamSharp/issues) with a playback problem worth testing. Describe the source resolution, motion and visible artifacts. Share only footage you have permission to redistribute.

## License

Apache-2.0 is proposed for original code. The project license is pending review.
