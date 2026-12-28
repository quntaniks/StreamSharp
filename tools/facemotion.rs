mod gpu;
use gpu::*;
use std::{fs, path::Path};
const B: usize = 1024;
const OLD: [usize; 4] = [88, 112, 96, 9];
const JEPA: bool = cfg!(jepa);
const WIDE: bool = cfg!(wide) || JEPA;
const D: [usize; 4] = if WIDE { [120, 160, 128, 9] } else { OLD };
const ROW: usize = D[0] + 9 + if JEPA { 121 } else { 0 };
// The teacher gets an independent spatial view at t+1. The student only sees t and older frames.
fn future_view(lr: &[u8], p: usize, out: &mut [f32]) {
    let center = lr[p] as f32;
    let sample = |i: usize| (lr[i] as f32 - center) / 25.5;
    let gain = 1.
        / (0.42
            + 0.11
                * [p - 1, p + 1, p - 256, p + 256]
                    .map(|i| sample(i).abs())
                    .iter()
                    .sum::<f32>());
    for k in 0..49 {
        out[k] = sample(p + 256 * (k / 7) + k % 7 - 771) * gain;
    }
    out[79] = gain - 1.;
    let mut j = 88;
    for y in -4i32..=4 {
        for x in -4i32..=4 {
            if x.abs().max(y.abs()) == 4 {
                out[j] = (sample((p as i32 + 256 * y + x) as usize) * gain).clamp(-3., 3.);
                j += 1;
            }
        }
    }
    out[120] = 1.;
}
#[test]
fn teacher_is_spatial_and_independent_of_past_frames() {
    let frame = 256 * 210;
    let mut lr = vec![80; frame * 2];
    let p = frame + 100 * 256 + 120;
    let mut a = [0.; 121];
    future_view(&lr, p, &mut a);
    assert_eq!(a[120], 1.);
    assert!(a[..79].iter().all(|&v| v == 0.));
    lr[..frame].fill(255);
    let mut b = [0.; 121];
    future_view(&lr, p, &mut b);
    assert_eq!(a, b);
    lr[p + 4] = 240;
    future_view(&lr, p, &mut b);
    assert_eq!(a[..88], b[..88]);
    assert_ne!(a[88..120], b[88..120]);
}
fn rand(seed: &mut u64) -> usize {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    (*seed >> 16) as usize
}
fn samples(train: bool, reupload: bool, seed: &mut u64) -> Vec<[f32; ROW]> {
    let mut out = Vec::new();
    let mut paths = fs::read_dir("target/sr3")
        .unwrap()
        .map(|x| x.unwrap().path())
        .collect::<Vec<_>>();
    paths.sort();
    for file in paths {
        if file.extension().unwrap() != "18" {
            continue;
        }
        let name = file.file_stem().unwrap().to_str().unwrap();
        if train != name.starts_with("train_") || name.starts_with("test_") {
            continue;
        }
        let hr = fs::read(Path::new("../video-data").join(format!("{name}.hr"))).unwrap();
        let qualities: &[&str] = if WIDE {
            &["18", "28", "re24"]
        } else if reupload {
            &["18", "28", "re24", "re31"]
        } else {
            &["18", "28"]
        };
        for q in qualities {
            let lr = fs::read(file.with_extension(q)).unwrap();
            let n = lr.len() / (256 * 210);
            assert_eq!(hr.len(), n * 768 * 640);
            for _ in 0..if train {
                if reupload {
                    if n > 100 { 78000 } else { 26000 }
                } else if n > 100 {
                    145000
                } else {
                    42000
                }
            } else {
                4096
            } {
                let t = 1 + rand(seed) % (n - 1);
                let x = 7 + rand(seed) % 242;
                let y = 7 + rand(seed) % 196;
                // Regions in the 256 by 210 training crops. Keep full-scene samples too.
                let roi = match name {
                    "train_145" => Some((60, 8, 118, 134)),
                    "train_194" => Some((90, 8, 89, 106)),
                    "train_215" => Some((56, 8, 142, 164)),
                    "train_275" => Some((85, 12, 105, 98)),
                    "train_295" => Some((80, 25, 90, 96)),
                    "train_34" => Some((42, 8, 194, 86)),
                    "train_345" => Some((91, 8, 156, 189)),
                    "train_385" => Some((37, 8, 191, 190)),
                    "train_404" => Some((8, 8, 112, 168)),
                    "train_454" => Some((20, 8, 115, 144)),
                    "train_four" => Some((7, 59, 237, 80)),
                    "train_kristen" => Some(if t % 2 == 0 {
                        (7, 31, 74, 92)
                    } else {
                        (199, 45, 49, 98)
                    }),
                    _ => None,
                };
                let (x, y) = match roi {
                    Some((a, b, w, h))
                        if train && rand(seed) % (if reupload { 2 } else { 3 }) != 0 =>
                    {
                        (a + rand(seed) % w, b + rand(seed) % h)
                    }
                    _ => (x, y),
                };
                let p = (t * 210 + y) * 256 + x;
                let mut z = [0f32; ROW];
                let c = lr[p] as f32;
                for k in 0..49 {
                    z[k] = (lr[p + 256 * (k / 7) + k % 7 - 771] as f32 - c) / 25.5;
                }
                // Follow each input location backwards, independently comparing
                // the candidate in each older frame to the current patch.
                let mut shift = 0i32;
                let history = if train && rand(seed) % 12 == 0 {
                    rand(seed) % 3
                } else {
                    3
                };
                for lag in 1..=3 {
                    let mut best = f32::MAX;
                    let mut chosen = shift;
                    let start = 49 + (lag - 1) * 10;
                    let age = lag.min(t).min(history);
                    for d in [0, -1, 1, -256, 256, -257, -255, 255, 257, -2, 2, -512, 512] {
                        let delta = shift + d;
                        let mut diff = [0.; 9];
                        let mut cost = 0.;
                        for j in 0..9 {
                            let a = p + (j / 3) * 256 + j % 3 - 257;
                            let b = ((a - age * 256 * 210) as i32 + delta) as usize;
                            diff[j] = (lr[b] as f32 - lr[a] as f32) / 25.5;
                            cost += diff[j].abs();
                        }
                        if cost < best {
                            best = cost;
                            chosen = delta;
                            z[start..start + 9].copy_from_slice(&diff);
                        }
                    }
                    shift = chosen;
                    // Regularized Lucas-Kanade correction around the discrete patch match.
                    let (mut a, mut b, mut d, mut u, mut v) = (0.04, 0., 0.04, 0., 0.);
                    let mut g = [(0., 0.); 9];
                    for j in 0..9 {
                        let r = 16 + 7 * (j / 3) + j % 3;
                        let gx = (z[r + 1] - z[r - 1]) * 0.5;
                        let gy = (z[r + 7] - z[r - 7]) * 0.5;
                        g[j] = (gx, gy);
                        a += gx * gx;
                        b += gx * gy;
                        d += gy * gy;
                        u -= gx * z[start + j];
                        v -= gy * z[start + j];
                    }
                    let det = a * d - b * b;
                    let dx = ((d * u - b * v) / det).clamp(-0.65, 0.65);
                    let dy = ((a * v - b * u) / det).clamp(-0.65, 0.65);
                    let mut aligned = 0.;
                    for j in 0..9 {
                        z[start + j] += g[j].0 * dx + g[j].1 * dy;
                        aligned += z[start + j].abs();
                    }
                    let trust = 1. / (1. + 0.35 * aligned * aligned + 0.09 * best * best);
                    z[80 + 2 * (lag - 1)] = dx * trust;
                    z[81 + 2 * (lag - 1)] = dy * trust;
                    z[86] = (a - d) / (a + d);
                    z[87] = 2. * b / (a + d);
                    for j in start..start + 9 {
                        z[j] *= trust
                    }
                    z[start + 9] = trust;
                }
                let gain = 1.0
                    / (0.42
                        + z[17].abs() * 0.11
                        + z[23].abs() * 0.11
                        + z[25].abs() * 0.11
                        + z[31].abs() * 0.11);
                for (j, v) in z[..79].iter_mut().enumerate() {
                    if matches!(j, 58 | 68 | 78) {
                        continue;
                    }
                    *v *= gain;
                }

                z[79] = gain - 1.;
                if WIDE {
                    let mut j = 88;
                    for y in -4i32..=4 {
                        for x in -4i32..=4 {
                            if x.abs().max(y.abs()) == 4 {
                                z[j] = ((lr[(p as i32 + 256 * y + x) as usize] as f32 - c) * gain
                                    / 25.5)
                                    .clamp(-3., 3.);
                                j += 1;
                            }
                        }
                    }
                }
                for k in 0..9 {
                    let a = k % 3;
                    let b = k / 3;
                    let xx = if a == 1 { 0 } else { a as i32 - 1 };
                    let yy = if b == 1 { 0 } else { b as i32 - 1 };
                    let at = |u: i32, v: i32| lr[(p as i32 + u + 256 * v) as usize] as f32;
                    let bil = (4. * c + 2. * at(xx, 0) + 2. * at(0, yy) + at(xx, yy)) / 9.;
                    let idx = (t * 640 + 3 * y + b) * 768 + 3 * x + a;
                    let h = hr[idx] as f32;
                    let hp = h - 0.25
                        * (hr[idx - 1] as f32
                            + hr[idx + 1] as f32
                            + hr[idx - 768] as f32
                            + hr[idx + 768] as f32);
                    z[D[0] + k] = (h + if train {
                        if WIDE {
                            0.09 * hp.clamp(-10., 10.)
                        } else if reupload {
                            0.
                        } else {
                            0.24 * hp.clamp(-12., 12.)
                        }
                    } else {
                        0.
                    } - bil)
                        * gain
                        / 25.5;
                }
                if JEPA && t + 1 < n {
                    future_view(&lr, p + 256 * 210, &mut z[D[0] + 9..]);
                }
                out.push(z);
            }
        }
    }
    for i in (1..out.len()).rev() {
        let j = rand(seed) % (i + 1);
        out.swap(i, j)
    }
    out
}
fn main() {
    let early = JEPA && std::env::args().any(|s| s == "--early");
    let reupload = WIDE || std::env::args().any(|s| s == "--reupload");
    let destination = if early {
        "target/jepa-3000.bin"
    } else if JEPA {
        "target/jepa.bin"
    } else if WIDE {
        "engine/vendor/wide.bin"
    } else if reupload {
        "engine/vendor/reupload.bin"
    } else {
        "engine/vendor/facemotion.bin"
    };
    let mut seed = 17839;
    let device = Device::new(&format!(
        "#define INPUT {}\n#define ROW {}\n{}",
        D[0],
        ROW,
        include_str!("facemotion.cu")
    ));
    let gather = device.kernel("gather");
    let fwd = device.kernel("forward");
    let back = device.kernel("back");
    let loss = device.kernel("loss");
    let update = device.kernel("update");
    let train = samples(true, reupload, &mut seed);
    let val = samples(false, reupload, &mut seed);
    println!("train {} validation {}", train.len(), val.len());
    let upload = |a: &[[f32; ROW]]| {
        let p = alloc(a.len() * ROW);
        write(p, a.as_flattened());
        p
    };
    let data = upload(&train);
    let check = upload(&val);
    let x = D.map(|d| alloc(d * B));
    let dx = D.map(|d| alloc(d * B));
    let target = alloc(9 * B);
    let sizes = [0, 1, 2].map(|i| (D[i] + 1) * D[i + 1]);
    let w = sizes.map(alloc);
    let m = sizes.map(alloc);
    let v = sizes.map(alloc);
    for i in 0..3 {
        write(
            w[i],
            &(0..D[i] * D[i + 1])
                .map(|_| {
                    ((rand(&mut seed) % 20001) as f32 / 10000. - 1.)
                        * (if i == 2 { 0.25 } else { 5. } / D[i] as f32).sqrt()
                })
                .collect::<Vec<_>>(),
        );
    }
    if reupload {
        let bytes = fs::read("engine/vendor/facemotion.bin").unwrap();
        let floats = bytes
            .chunks_exact(4)
            .map(|a| f32::from_le_bytes(a.try_into().unwrap()))
            .collect::<Vec<_>>();
        let mut start = 0;
        for i in 0..3 {
            let (c, d) = (OLD[i], OLD[i + 1]);
            let mut layer = read(w[i], sizes[i]);
            for r in 0..d {
                let row = &mut layer[r * D[i]..(r + 1) * D[i]];
                row[..c].copy_from_slice(&floats[start + r * c..start + (r + 1) * c]);
                row[c..].fill(0.);
            }
            layer[D[i] * D[i + 1]..].fill(0.);
            layer[D[i] * D[i + 1]..][..d]
                .copy_from_slice(&floats[start + c * d..start + c * d + d]);
            write(w[i], &layer);
            start += (c + 1) * d;
        }
        assert_eq!(start, floats.len());
    }
    let teacher = [alloc(sizes[0]), alloc(sizes[1])];
    let views = D.map(|d| alloc(d * B));
    let head_size = 129 * 128;
    let [head, hm, hv] = [head_size; 3].map(alloc);
    let [embedding, embedding_grad] = [128 * B; 2].map(alloc);
    let future = device.kernel("future");
    let latent = device.kernel("latent");
    let merge = device.kernel("merge");
    let ema = device.kernel("ema");
    if JEPA {
        for i in 0..2 {
            write(teacher[i], &read(w[i], sizes[i]));
        }
        let mut identity = vec![0.; head_size];
        for i in 0..128 {
            identity[i * 129] = 1.;
        }
        write(head, &identity);
    }
    let predict = |source, offset| {
        gather.run((D[0] + 9) * 8, &mut [source, x[0], target, offset]);
        for i in 0..3 {
            fwd.run(
                D[i + 1] * 8,
                &mut [x[i], w[i], x[i + 1], D[i] as u64, D[i + 1] as u64],
            );
        }
    };
    let mut best = f32::MAX;
    let steps = if early {
        3000
    } else if WIDE {
        26000
    } else if reupload {
        24000
    } else {
        54000
    };
    for step in 0..=steps {
        if step % 1000 == 0 {
            let mut err = 0.;
            let mut base = 0.;
            for k in 0..val.len() / B {
                predict(check, (k * B) as u64);
                let pred = read(x[3], B * 9);
                let truth = read(target, B * 9);
                for (p, t) in pred.iter().zip(truth) {
                    err += (p - t).powi(2);
                    base += t * t;
                }
            }
            // Local contrast gain scales both predictions and targets. This score is only for checkpoint selection.
            let weighted_score = |e: f32| 10. * (val.len() as f32 * 900. / e).log10();
            println!(
                "{step}: normalized {:.4} normalized baseline {:.4}",
                weighted_score(err),
                weighted_score(base)
            );
            if err < best {
                best = err;
                let mut bytes = vec![];
                for i in 0..3 {
                    for f in read(w[i], sizes[i]) {
                        bytes.extend(f.to_le_bytes());
                    }
                }
                fs::write(destination, bytes).unwrap();
            }
        }
        if step == steps {
            break;
        }
        let offset = (rand(&mut seed) % (train.len() - B)) as u64;
        predict(data, offset);
        if JEPA {
            future.run(120 * 8, &mut [data, views[0], offset]);
            for i in 0..2 {
                fwd.run(
                    D[i + 1] * 8,
                    &mut [
                        views[i],
                        teacher[i],
                        views[i + 1],
                        D[i] as u64,
                        D[i + 1] as u64,
                    ],
                );
            }
            fwd.run(128 * 8, &mut [x[2], head, embedding, 128, 128]);
            latent.run(B, &mut [embedding, views[2], embedding_grad, data, offset]);
        }
        loss.run(9 * 8, &mut [x[3], target, dx[3]]);
        for i in (0..3).rev() {
            let c = D[i] as u64;
            let d = D[i + 1] as u64;
            if i != 0 {
                back.run(D[i] * 8, &mut [x[i], w[i], dx[i + 1], dx[i], c, d]);
            }
            if JEPA && i == 2 {
                merge.run(128 * 8, &mut [x[2], head, embedding_grad, dx[2]]);
                update.run(
                    head_size,
                    &mut [
                        x[2],
                        embedding_grad,
                        head,
                        hm,
                        hv,
                        128,
                        128,
                        0.0006f32.to_bits() as u64,
                    ],
                );
            }
            let lr = if WIDE {
                if step < 18000 { 0.00028 } else { 0.000045 }
            } else if reupload {
                if step < 14000 { 0.00018 } else { 0.000045 }
            } else if step < 35000 {
                0.00075f32
            } else if step < 47000 {
                0.00035
            } else {
                0.0001
            };
            update.run(
                sizes[i],
                &mut [x[i], dx[i + 1], w[i], m[i], v[i], c, d, lr.to_bits() as u64],
            );
            if JEPA && i < 2 {
                ema.run(
                    sizes[i].div_ceil(128),
                    &mut [teacher[i], w[i], sizes[i] as u64],
                );
            }
        }
        if step % 100 == 0 {
            sync()
        }
    }
}
