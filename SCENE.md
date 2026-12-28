# StreamSharp Scene 0.16

Disable earlier builds at chrome://extensions, enable Developer mode and load the StreamSharp-Scene folder unpacked. Refresh the [episode](https://www.youtube.com/watch?v=FayGQYszBJY&t=383s), select 360p, enable the extension and choose FaceMotion Scene. Start with detail 65 and cleanup 35. Choose Clean to return to the default. This package has no cached video.

Scene applies a limited local contrast adjustment to the live four-frame output on 640 × 360 video. It favors foliage colors and reduces the adjustment on warm tones, flat patches, strong edges and uncertain motion. It uses color and local structure to estimate where to apply the effect. It does not segment people, reconstruct true leaf texture or use RealBasicVSR. The effect can also affect clothing and foreground objects.

On the RTX 3070 the YouTube canvas averaged 29.91 fps at 1920 × 1080 for 22 seconds after warmup. Chrome reported one dropped frame out of 659 during measurement and 195 since page load before the test window. The episode played at 1.25× to provide a 29.97 fps workload. The videos retain native cadence and separately aligned audio. The NVIDIA reference is the same saved capture with unknown quality level. All comparisons use the same 150 source timestamps.
