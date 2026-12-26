# StreamSharp Live for RTX 3070

1. Set VEYRA_APP to the absolute path of the Veyra 2.2.7 portable app folder. From the repository root run `rustc --edition 2024 -O nr/live.rs -o nr/live.exe` and then `.\nr\live.exe`. A console prints Ready. Keep it open.
2. In Chrome open chrome://extensions, disable any older StreamSharp extension, enable Developer mode, choose Load unpacked and select the repository extension folder after running build.ps1. Reload the YouTube watch page.
3. Play a regular video. Wait for ads to finish. Turn on StreamSharp, leave Compare off, then click External Veyra · 720p delayed. A separate Veyra window should show the StreamSharp preset and an active NR enhancement layer. Allow several seconds for startup.
4. End the feed with the same button and close the player. Start the helper again for each new session. Ads, protected content, navigation or a long pause can end the stream.

The extension sends silent 1280x720 VP9 video over loopback only. YouTube audio stays in Chrome and leads the picture. Mute it for visual testing. The native player buffers approximately 3.5 seconds plus startup and transport overhead. One active feed is supported. Each temporary profile includes a log and can contain a local session URL.

## Measurement

Kitchen Nightmares S06E11, YouTube video FayGQYszBJY, 640x360 input, Cinema then Veyra 2.2.7, Ampere performance preset 2, 1280x720, no generated frames. The 23.976 fps episode ran at 1.25x to feed approximately 29.97 fps. Veyra logged 1187 presentation calls over 39.766 seconds (29.85 fps), including a seek and recording. These count player presentations, not physical monitor scanout. At normal speed the source supplies about 24 fps. A separate 1080p playback trial had repeated resets.

Comparison uses 150 consecutive frames starting at zero-based frame 378 of the native player's NVENC recording. The original and prior RTX VSR display capture are matched by scene and motion, with possible single-frame differences. The VSR quality setting was unknown. Enlarged face crops compare the same region. No clean HD reference was available.
