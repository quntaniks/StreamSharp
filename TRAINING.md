# StreamSharp 0.3 · Training report

## What changed

The final subpixel convolution of igv's [16-channel FSRCNNX 1.1](https://github.com/igv/FSRCNN-TensorFlow/releases/tag/1.1) was fine-tuned for compressed material. The feature extractor, inference pass count, temporal blend, and default sliders were held fixed. The GPU uses the adapted model in Temporal mode for sources up to 1280 × 720 on supported devices. Check for **FSRCNNX 0.3** in the player. Lightweight and CPU paths are unchanged.

Native Rust CPU code re-estimated 576 weights and four biases. Each patch contains a 3 × 3 neighborhood of 16 frozen features plus an intercept. The output is four luminance values at twice the input resolution. A regularized least-squares solver pulls the weights toward their pretrained values. The selected run uses local contrast weighting, a bounded high-frequency boost of 0.28 on training targets, and ridge coefficient 0.000001. Prior kernel values and the adapted source are included in engine/vendor.

## Data

[BSDS500](https://github.com/BIDS/BSDS500), revision a04b7c6c3a9f0ace74bf205c72a43d32e1c72722. P. Arbeláez, M. Maire, C. Fowlkes and J. Malik, *Contour Detection and Hierarchical Image Segmentation*, IEEE TPAMI 33(5), 2011.

Use the predefined 200 training, 100 validation and 200 test photos. Each 320 × 320 grayscale center crop yields three 160 × 160 H.264 all-intra variants. CRF 21 uses Lanczos downsampling, CRF 28 uses bicubic and CRF 34 uses a mild pre-blur and bicubic. These settings vary both the resampling and compression. Training used 1,225 patches per variant per training photo, 735,000 total. No episode frames were used for fitting or model selection.

Twelve fits were generated. Eight were scored on the validation set. Candidate 6 had the best average structural similarity of those eight and improved PSNR at every degradation level. Only that candidate was compared against the baseline on the test split. These splits apply to this fine-tuning run. Prior exposure during upstream pretraining is unknown.

## Held-out results

| Degradation | PSNR 0.2 | PSNR 0.3 | SSIM 0.2 | SSIM 0.3 |
|---|---:|---:|---:|---:|
| CRF 21 | 26.8983 | 26.9884 | 0.80621 | 0.80940 |
| CRF 28 | 24.1038 | 24.2224 | 0.65928 | 0.66521 |
| CRF 34 | 22.0383 | 22.0942 | 0.53171 | 0.53596 |
| **Mean** | **24.3468** | **24.4350** | **0.66573** | **0.67019** |

Higher is better. Each number averages per-image scores. The native evaluation uses float32 features, 8-bit luminance predictions, and a 24-pixel border exclusion on each side. SSIM uses non-overlapping 8 × 8 windows with uniform weights. Gradient error fell at all three levels, as did overall gradient energy. Some detail may look smoother. The measurements cover the 2× reconstruction stage before the display shader and temporal blend. They do not establish performance on video motion, superiority over RTX VSR or DLSS equivalence.

On a Windows RTX 3070, a separate 30-second 854 × 480 sample rendered to a 1920 × 1080 canvas. All 30 one-second readings were 30 callbacks per second, with zero video frames dropped according to Chrome. A live Chrome check on Kitchen Nightmares at 409.784375 seconds confirmed the same decoded 640 × 360 input as the previous build. The visual change on the face is small. No ground-truth HD reference exists for that check.

## Reproduce the fit

Run in PowerShell at the source root with Rust, Git and FFmpeg with libx264 installed. Training data is separate from the archive.

```powershell
git clone https://github.com/BIDS/BSDS500.git bsds
git -C bsds checkout a04b7c6c3a9f0ace74bf205c72a43d32e1c72722
rustc --edition=2024 -O tools/prepare.rs -o prepare.exe
rustc --edition=2024 -O -C target-cpu=native tools/fit.rs -o fit.exe
rustc --edition=2024 -O -C target-cpu=native tools/score.rs -o score.exe
./prepare.exe bsds/BSDS500/data/images pairs
foreach ($variant in 0,1,2,3) { ./fit.exe pairs $variant }
./score.exe pairs val candidate0.glsl candidate1.glsl candidate2.glsl candidate3.glsl candidate4.glsl candidate6.glsl candidate7.glsl candidate9.glsl
./score.exe pairs test candidate6.glsl
```

To rebuild from the selected fit, copy pairs/candidate6.glsl to engine/vendor/StreamSharp-0.3.glsl and follow README.md. Numerical differences can occur across CPU and encoder versions. The measurements CSV contains the recorded run. The model retains its upstream LGPL terms. See THIRD-PARTY.md.
