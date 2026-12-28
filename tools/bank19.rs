mod gpu;
use gpu::*;
use std::fs;
const B: usize = 1024;
fn rand(s: &mut u64) -> usize {
    *s ^= *s << 13;
    *s ^= *s >> 7;
    *s ^= *s << 17;
    (*s >> 16) as usize
}
fn samples(train: bool, seed: &mut u64) -> (u64, usize) {
    let mut paths = fs::read_dir("target/sr3")
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "18"))
        .collect::<Vec<_>>();
    paths.sort();
    let mut rows = vec![];
    for path in paths {
        let name = path.file_stem().unwrap().to_str().unwrap();
        if !name.starts_with(if train { "train_" } else { "val_" }) {
            continue;
        }
        let hr = fs::read(format!("../video-data/{name}.hr")).unwrap();
        for q in ["18", "28", "vp9", "av1", "re24"] {
            let lr = fs::read(path.with_extension(q)).unwrap();
            let n = lr.len() / (256 * 210);
            assert_eq!(hr.len(), n * 768 * 640);
            for _ in 0..if train {
                if n > 100 { 52000 } else { 18000 }
            } else {
                3072
            } {
                let t = rand(seed) % n;
                let x = 4 + rand(seed) % 248;
                let y = 4 + rand(seed) % 202;
                let p = (t * 210 + y) * 256 + x;
                let mut row = [0f32; 58];
                for i in 0..49 {
                    row[i] = (lr[p + 256 * (i / 7) + i % 7 - 771] as f32 - lr[p] as f32) / 25.5;
                }
                for k in 0..9 {
                    let x1 = k % 3;
                    let y1 = k / 3;
                    let bil = (4. * lr[p] as f32
                        + 2. * lr[p + x1 - 1] as f32
                        + 2. * lr[p + 256 * y1 - 256] as f32
                        + lr[p + 256 * y1 + x1 - 257] as f32)
                        / 9.;
                    let r = (t * 640 + 3 * y + y1) * 768 + 3 * x + x1;
                    let h = hr[r] as f32;
                    let high = h - 0.25
                        * (hr[r + 1] as f32
                            + hr[r - 1] as f32
                            + hr[r - 768] as f32
                            + hr[r + 768] as f32);
                    row[49 + k] = (h + if train {
                        0.16 * high.clamp(-10., 10.)
                    } else {
                        0.
                    } - bil)
                        / 25.5;
                }
                rows.push(row);
            }
        }
    }
    for i in (1..rows.len()).rev() {
        rows.swap(i, rand(seed) % (i + 1));
    }
    let data = alloc(rows.len() * 58);
    write(data, rows.as_flattened());
    (data, rows.len())
}
fn main() {
    let dev = Device::new(concat!(
        "#define INPUT 120\n#define ROW 129\n",
        include_str!("facemotion.cu"),
        "\n",
        include_str!("bank19.cu")
    ));
    let [patch, conv, forward, loss, back, update, shared] = [
        "patches",
        "conv",
        "forward",
        "loss",
        "back",
        "update",
        "shared_update",
    ]
    .map(|k| dev.kernel(k));
    let mut seed = 71931;
    let (train, n) = samples(true, &mut seed);
    let (test, count) = samples(false, &mut seed);
    println!("train {n} validation {count}");
    let d = [216, 96, 48, 9];
    let sizes = [624, 217 * 96, 97 * 48, 49 * 9];
    let w = sizes.map(alloc);
    let m = sizes.map(alloc);
    let v = sizes.map(alloc);
    for (i, c) in [25, 216, 96, 48].into_iter().enumerate() {
        write(
            w[i],
            &(0..c * [24, 96, 48, 9][i])
                .map(|_| {
                    (rand(&mut seed) as u32 as f32 / 2147483648. - 1.)
                        * ((if i == 3 { 0.02 } else { 4. }) / c as f32).sqrt()
                })
                .collect::<Vec<_>>(),
        );
    }
    let h = d.map(|c| alloc(c * B));
    let grad = d.map(|c| alloc(c * B));
    let input = alloc(225 * B);
    let truth = alloc(9 * B);
    let predict = |source, offset| {
        patch.run(225 * 8, &mut [source, input, truth, offset]);
        conv.run(216 * 8, &mut [input, w[0], h[0]]);
        for i in 1..4 {
            forward.run(
                d[i] * 8,
                &mut [h[i - 1], w[i], h[i], d[i - 1] as u64, d[i] as u64],
            );
        }
    };
    let mut best = f64::MAX;
    for step in 0..=48000 {
        if step % 2000 == 0 {
            let mut err = 0.;
            let mut base = 0.;
            for b in 0..count / B {
                predict(test, (b * B) as u64);
                for (a, b) in read(h[3], 9 * B).into_iter().zip(read(truth, 9 * B)) {
                    err += ((a - b) as f64).powi(2);
                    base += (b as f64).powi(2);
                }
            }
            println!(
                "{step} validation {:.4} bilinear {:.4}",
                10. * (900. * count as f64 / err).log10(),
                10. * (900. * count as f64 / base).log10()
            );
            if err < best {
                best = err;
                let bytes = (0..4)
                    .flat_map(|i| read(w[i], sizes[i]))
                    .flat_map(f32::to_le_bytes)
                    .collect::<Vec<_>>();
                fs::write("engine/vendor/bank19.bin", bytes).unwrap();
            }
        }
        if step == 48000 {
            break;
        }
        predict(train, (rand(&mut seed) % (n - B)) as u64);
        loss.run(72, &mut [h[3], truth, grad[3]]);
        let rate = (if step < 30000 {
            0.00065f32
        } else if step < 40000 {
            0.00023
        } else {
            0.00007
        })
        .to_bits() as u64;
        for i in (1..4).rev() {
            let (c, o) = (d[i - 1] as u64, d[i] as u64);
            back.run(
                d[i - 1] * 8,
                &mut [h[i - 1], w[i], grad[i], grad[i - 1], c, o],
            );
            update.run(
                sizes[i],
                &mut [h[i - 1], grad[i], w[i], m[i], v[i], c, o, rate],
            );
        }
        shared.run(624, &mut [input, grad[0], w[0], m[0], v[0], rate]);
        if step % 100 == 0 {
            sync()
        }
    }
}
