# StreamSharp 0.8 third-party notices

## FSRCNNX

Copyright (C) 2017–2021 igv. GNU Lesser General Public License, version 3 or any later version. Provided without warranty.

Upstream [FSRCNNX release 1.1](https://github.com/igv/FSRCNN-TensorFlow/releases/tag/1.1). The unmodified shader FSRCNNX_x2_16-0-4-1.glsl is included as engine/vendor/FSRCNNX.glsl. The modified version in engine/vendor/StreamSharp-0.3.glsl contains locally fitted output weights and is distributed under LGPL-3.0-or-later. See TRAINING.md. The modified StreamSharp-0.4.glsl in the same directory includes full-network video fine-tuning and retains LGPL-3.0-or-later. The expanded two-frame model StreamSharp-0.5.glsl retains LGPL-3.0-or-later. See FUSION.md and VIDEO-TRAINING.md for training media credits. The source archive includes engine/vendor/COPYING and engine/vendor/COPYING.LESSER. StreamSharp converts the shader's mpv bindings for WebGL at runtime in engine/src/network.rs. The original shader license applies to that component.

The accompanying full Rust source and build script allow replacement, modification and relinking. Replace the model source with a compatible version and rerun build.ps1 to generate both the extension and executable. Modification and reverse engineering for debugging such modifications are permitted.

## Rust bindings

The dependency list and resolved versions are in Cargo.lock. The Rust/WebAssembly bindings use wasm-bindgen, js-sys and web-sys under their respective upstream licenses. See https://github.com/wasm-bindgen/wasm-bindgen for license texts.




The 0.6 modified shader retains LGPL-3.0-or-later. The optional offline runner and x4plus weights come from Xintao Wang et al., Real-ESRGAN, https://github.com/xinntao/Real-ESRGAN/releases/tag/v0.2.5.0 (Windows 20220424). See real6/LICENSE for the ncnn Vulkan runner. The live network learns from x4plus training outputs.


Cinema contains a modified GLSL port of the texture and clarity operations from Likely7/Veyra-NRVideo shaders/ColorDetailApply.hlsl (commit 41c34fad845625b09c5c553c6abf6a50da7d90f3). Copyright (c) 2026 Likely7 and Veyra contributors, GPL-3.0-only. See LICENSE, VEYRA-NOTICE.md and tools/ColorDetailApply.hlsl. The original Veyra models and runtimes are absent.
