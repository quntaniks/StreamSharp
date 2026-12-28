//! Offline search ablation. Only decoded low-res pixels enter the predictors.
//! rustc -O --edition 2021 tools/alignment.rs -o target/alignment.exe
use std::process::Command;
const W: usize = 640;
const F: usize = W * 360;
fn decode(file: &str) -> Vec<f32> {
    let o = Command::new("ffmpeg")
        .args([
            "-v",
            "error",
            "-threads",
            "1",
            "-ss",
            "3",
            "-i",
            file,
            "-frames:v",
            "18",
            "-filter_threads",
            "1",
            "-pix_fmt",
            "rgb24",
            "-f",
            "rawvideo",
            "-",
        ])
        .output()
        .unwrap();
    assert!(o.status.success());
    o.stdout
        .chunks_exact(3)
        .map(|a| 0.299 * a[0] as f32 + 0.587 * a[1] as f32 + 0.114 * a[2] as f32)
        .collect()
}
fn search(l: &[f32], p: usize, q: usize, wide: bool, prior: i32) -> i32 {
    let mut best = f32::MAX;
    let mut result = 0;
    let radius = if wide { 3 } else { 1 };
    let stride = W as i32;
    let mut test = |offset: i32| {
        let mut cost = 0.;
        for y in -radius..=radius {
            for x in -radius..=radius {
                let k = y * stride + x;
                cost += (l[(p as i32 + k) as usize] - l[(q as i32 + offset + k) as usize]).abs();
            }
            if cost >= best {
                return;
            }
        }
        best = cost;
        result = offset;
    };
    if wide {
        test(0);
        for y in -8..=8 {
            for x in -8..=8 {
                test(y * stride + x)
            }
        }
    } else {
        for s in [
            0,
            -1,
            1,
            -stride,
            stride,
            -stride - 1,
            1 - stride,
            stride - 1,
            stride + 1,
            -2,
            2,
            -2 * stride,
            2 * stride,
        ] {
            test(prior + s)
        }
    }
    result
}
fn layer<const N: usize>(input: &[f32], params: &mut &[f32], hidden: bool) -> [f32; N] {
    let n = input.len();
    let (weights, rest) = params.split_at(n * N);
    let (bias, rest) = rest.split_at(N);
    *params = rest;
    std::array::from_fn(|i| {
        let mut x = bias[i];
        for j in 0..n {
            x += weights[i * n + j] * input[j];
        }
        if hidden {
            x.max(0.1 * x)
        } else {
            x
        }
    })
}
#[derive(Clone, Copy, Default)]
struct Tile {
    value: [f32; 9],
    detail: [f32; 9],
    shift: i32,
    confidence: f32,
}
fn predict(l: &[f32], p: usize, mut weights: &[f32], history: usize, wide: bool) -> Tile {
    let mut tile = Tile::default();
    let mut z = [0f32; 88];
    for k in 0..49 {
        z[k] = (l[p + (k / 7) * W + k % 7 - 3 * W - 3] - l[p]) / 25.5
    }
    let mut shift = 0;
    for age in 1..=3 {
        let s = 49 + 10 * (age - 1);
        let q = p - age.min(history) * F;
        shift = search(l, p, q, wide, shift);
        let valid = !wide || {
            let back = search(l, (q as i32 + shift) as usize, p, true, 0);
            let diff = back + shift;
            diff.abs() <= 1 || (diff.abs() - W as i32).abs() <= 1
        };
        let (mut a, mut b, mut d, mut u, mut v, mut cost) = (0.04, 0., 0.04, 0., 0., 0.);
        let mut grad = [(0., 0.); 9];
        for j in 0..9 {
            let i = (j / 3) * W + j % 3;
            let r = 16 + 7 * (j / 3) + j % 3;
            let x = (z[r + 1] - z[r - 1]) * 0.5;
            let y = (z[r + 7] - z[r - 7]) * 0.5;
            grad[j] = (x, y);
            z[s + j] = (l[((q + i - W - 1) as i32 + shift) as usize] - l[p + i - W - 1]) / 25.5;
            cost += z[s + j].abs();
            a += x * x;
            b += x * y;
            d += y * y;
            u -= x * z[s + j];
            v -= y * z[s + j];
        }
        let dx = ((d * u - b * v) / (a * d - b * b)).clamp(-0.65, 0.65);
        let dy = ((a * v - b * u) / (a * d - b * b)).clamp(-0.65, 0.65);
        let mut error = 0.;
        for j in 0..9 {
            z[s + j] += grad[j].0 * dx + grad[j].1 * dy;
            error += z[s + j].abs()
        }
        let conf = if valid {
            1. / (1. + 0.35 * error * error + 0.09 * cost * cost)
        } else {
            0.
        };
        for v in &mut z[s..s + 9] {
            *v *= conf
        }
        z[s + 9] = conf;
        if age == 1 {
            tile.shift = shift;
            tile.confidence = conf * (1. - dx.abs() - dy.abs()).max(0.);
        }
        z[78 + 2 * age] = dx * conf;
        z[79 + 2 * age] = dy * conf;
        z[86] = (a - d) / (a + d);
        z[87] = 2. * b / (a + d);
    }
    let gain = 1. / (0.42 + 0.11 * (z[17].abs() + z[23].abs() + z[25].abs() + z[31].abs()));
    for i in 0..79 {
        if !matches!(i, 58 | 68 | 78) {
            z[i] *= gain
        }
    }
    z[79] = gain - 1.;
    let h = layer::<112>(&z, &mut weights, true);
    let h = layer::<96>(&h, &mut weights, true);
    let out = layer::<9>(&h, &mut weights, false);
    assert!(weights.is_empty());
    for k in 0..9 {
        let x = k % 3;
        let y = k / 3;
        let base =
            (4. * l[p] + 2. * l[p + x - 1] + 2. * l[p + y * W - W] + l[p + x + y * W - W - 1]) / 9.;
        tile.detail[k] = (out[k] * 89.6 / gain).round().clamp(-120., 120.) * 255. / 896.;
        tile.value[k] = (base + tile.detail[k]).clamp(0., 255.);
    }
    tile
}
// Reuse nine low-resolution phase features only on consistent tracks. Start each clip cold.
fn recurrent(l: &[f32], hd: &[f32], weights: &[f32]) -> f64 {
    let mut prev = vec![Tile::default(); F];
    let mut next = prev.clone();
    let mut se = 0.;
    for t in 0..18 {
        for y in 136..224 {
            for x in 238..402 {
                let i = y * W + x;
                let p = t * F + i;
                let mut tile = predict(l, p, weights, t.min(3), false);
                if t > 0 && tile.confidence > 0.25 {
                    let q = (i as i32 + tile.shift) as usize;
                    let old = prev[q];
                    if old.confidence > 0. && search(l, (t - 1) * F + q, p, false, 0) == -tile.shift
                    {
                        for k in 0..9 {
                            let delta = (old.detail[k] - tile.detail[k]).clamp(-6., 6.)
                                * 0.4
                                * tile.confidence;
                            tile.detail[k] += delta;
                            tile.value[k] = (tile.value[k] + delta).clamp(0., 255.);
                        }
                    }
                }
                next[i] = tile;
                if t >= 3 && y < 222 && x < 400 && y % 4 == 2 && x % 4 == 0 {
                    for k in 0..9 {
                        let r = t * 9 * F + (3 * y + k / 3) * 3 * W + 3 * x + k % 3;
                        se += ((tile.value[k] - hd[r]) as f64).powi(2);
                    }
                }
            }
        }
        std::mem::swap(&mut prev, &mut next);
    }
    se
}
fn main() {
    let weights = include_bytes!("../engine/vendor/facemotion.bin")
        .chunks_exact(4)
        .map(|x| f32::from_le_bytes(x.try_into().unwrap()))
        .collect::<Vec<_>>();
    println!("clip,input,current,one,three,wide,recurrent");
    for name in [
        "foliage", "titles", "shadows", "motion", "pan", "face", "reserve1", "reserve2",
    ] {
        let dir = format!("target/qa17/{name}");
        let hd = decode(&format!("{dir}/hd.mp4"));
        assert_eq!(hd.len(), 18 * 9 * F);
        for kind in ["360", "reupload"] {
            let l = decode(&format!("{dir}/{kind}.mp4"));
            assert_eq!(l.len(), 18 * F);
            let mut se = [0f64; 4];
            let mut n = 0.;
            for t in 3..18 {
                for y in (138..222).step_by(4) {
                    for x in (240..400).step_by(4) {
                        let p = t * F + y * W + x;
                        for (idx, h) in [0, 1, 3, 3].into_iter().enumerate() {
                            let result = predict(&l, p, &weights, h, idx == 3).value;
                            for k in 0..9 {
                                let r = t * 9 * F + (3 * y + k / 3) * 3 * W + 3 * x + k % 3;
                                se[idx] += ((result[k] - hd[r]) as f64).powi(2);
                            }
                        }
                        n += 9.;
                    }
                }
            }
            print!("{name},{kind}");
            for e in se {
                print!(",{:.5}", 10. * (65025. * n / e).log10())
            }
            let error = recurrent(&l, &hd, &weights);
            println!(",{:.5}", 10. * (65025. * n / error).log10());
        }
    }
}
