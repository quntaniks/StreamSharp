# Cached preview test · 0.9

These results describe a local test build. The repository excludes episode footage. Generate your own cache as described below and load the built extension folder in Chrome. The current live fallback uses Direct 3× on 640 × 360 inputs.

## Verification on RTX 3070

The 360p source is 23.976 fps. In temporary accelerated Chrome at 1.25x, the live Portrait canvas delivered 29.64 fps over a 15 second test. The second run with the cached layer enabled measured 29.82 fps on the underlying Portrait canvas. The preview was visible on 149 of 149 samples taken inside the cache window. These are browser measurements, not physical monitor scanout. Native Veyra took 8.729 seconds to generate 150 frames offline. Continuous 1080p Veyra inference inside Chrome remains unavailable.

The comparison clips use the original 150 frames and a previous VSR display capture at an unknown driver quality setting. Portrait comes from running the same browser renderer on those input frames. The NR comparison uses the local cached images. Audio was recorded separately from the playing episode and aligned to the source timeline. No original HD master was available for reference.

Developers can create a local cache with nr/preview.ps1 using a constant frame rate 1080p rendered clip, its YouTube video ID, its first frame time in seconds, and an unpacked extension folder. FFmpeg and ffprobe are required for cache generation.
