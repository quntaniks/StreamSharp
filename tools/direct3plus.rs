mod gpu;
use gpu::*;
use std::{fs, path::Path};
const B: usize = 1024;
const D: [usize; 4] = [60, 80, 64, 9];
fn rand(seed: &mut u64) -> usize {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    (*seed >> 16) as usize
}
fn samples(train: bool, seed: &mut u64) -> Vec<[f32; 69]> {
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
        for q in ["18", "28"] {
            let lr = fs::read(file.with_extension(q)).unwrap();
            let n = lr.len() / (256 * 210);
            assert_eq!(hr.len(), n * 768 * 640);
            for _ in 0..if train {
                if n > 100 { 100000 } else { 30000 }
            } else {
                4096
            } {
                let t = 1 + rand(seed) % (n - 1);
                let x = 4 + rand(seed) % 248;
                let y = 4 + rand(seed) % 202;
                let p = (t * 210 + y) * 256 + x;
                let mut z = [0f32; 69];
                let c = lr[p] as f32;
                for k in 0..49 {
                    z[k] = (lr[p + 256 * (k / 7) + k % 7 - 771] as f32 - c) / 25.5;
                }
                let mut best = 1e8;
                for (dx, dy) in [
                    (0, 0),
                    (-1, 0),
                    (1, 0),
                    (0, -1),
                    (0, 1),
                    (-1, -1),
                    (1, 1),
                    (-1, 1),
                    (1, -1),
                ] {
                    let mut diff = [0.; 9];
                    let mut cost = 0.;
                    for j in 0..9 {
                        let a = p + (j / 3) * 256 + j % 3 - 257;
                        let b = (a as i32 - 256 * 210 + dx + dy * 256) as usize;
                        diff[j] = (lr[b] as f32 - lr[a] as f32) / 25.5;
                        cost += diff[j].abs();
                    }
                    if cost < best {
                        best = cost;
                        z[49..58].copy_from_slice(&diff)
                    }
                }
                let trust = 1. / (1. + best * best * 0.55);
                for j in 49..58 {
                    z[j] *= trust
                }
                let gain = 1.0
                    / (0.42
                        + z[17].abs() * 0.11
                        + z[23].abs() * 0.11
                        + z[25].abs() * 0.11
                        + z[31].abs() * 0.11);
                for v in &mut z[..58] {
                    *v *= gain;
                }
                z[58] = trust;
                z[59] = gain - 1.;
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
                    z[60 + k] = (h + if train {
                        0.45 * hp.clamp(-15., 15.)
                    } else {
                        0.
                    } - bil)
                        * gain
                        / 25.5;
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
    let mut seed = 17839;
    let device = Device::new(include_str!("direct3plus.cu"));
    let gather = device.kernel("gather");
    let fwd = device.kernel("forward");
    let back = device.kernel("back");
    let loss = device.kernel("loss");
    let update = device.kernel("update");
    let train = samples(true, &mut seed);
    let val = samples(false, &mut seed);
    println!("train {} validation {}", train.len(), val.len());
    let upload = |a: &[[f32; 69]]| {
        let p = alloc(a.len() * 69);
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
    let predict = |source, offset| {
        gather.run(69 * 8, &mut [source, x[0], target, offset]);
        for i in 0..3 {
            fwd.run(
                D[i + 1] * 8,
                &mut [x[i], w[i], x[i + 1], D[i] as u64, D[i + 1] as u64],
            );
        }
    };
    let mut best = f32::MAX;
    for step in 0..=36000 {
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
                fs::write("engine/vendor/direct3plus.bin", bytes).unwrap();
            }
        }
        if step == 36000 {
            break;
        }
        predict(data, (rand(&mut seed) % (train.len() - B)) as u64);
        loss.run(9 * 8, &mut [x[3], target, dx[3]]);
        for i in (0..3).rev() {
            let c = D[i] as u64;
            let d = D[i + 1] as u64;
            if i != 0 {
                back.run(D[i] * 8, &mut [x[i], w[i], dx[i + 1], dx[i], c, d]);
            }
            let lr = if step < 24000 {
                0.00075f32
            } else if step < 32000 {
                0.00035
            } else {
                0.0001
            };
            update.run(
                sizes[i],
                &mut [x[i], dx[i + 1], w[i], m[i], v[i], c, d, lr.to_bits() as u64],
            );
        }
        if step % 100 == 0 {
            sync()
        }
    }
}
