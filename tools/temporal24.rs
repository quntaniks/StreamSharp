mod gpu;
use gpu::*;
use std::{
    fs::{self, File},
    io::{Read, Write},
};
const L: usize = 640 * 360;
const H: usize = 1920 * 1080;
fn weights(path: &str) -> Vec<f32> {
    let b = fs::read(path).unwrap();
    assert_eq!(b.len(), 45 * 36 * 4);
    b.chunks_exact(4)
        .map(|v| f32::from_le_bytes(v.try_into().unwrap()))
        .collect()
}
// Ratio of third and second differences estimates how quickly edges roll off.
fn strength(src: &[u8], prev: f32) -> f32 {
    let (mut d, mut e) = (0f64, 0f64);
    for row in src[..L].chunks_exact(640).step_by(4) {
        for p in row.windows(4).step_by(2) {
            let a = p[0] as f64 - 2. * p[1] as f64 + p[2] as f64;
            let b = p[1] as f64 - 2. * p[2] as f64 + p[3] as f64;
            d += a * a + b * b;
            e += (a - b) * (a - b);
        }
    }
    let r = (2. * e / d.max(1.)).sqrt() as f32;
    let target = if d < 100000. {
        0.
    } else {
        ((1.46 - r) / 0.33).clamp(0., 0.78)
    };
    if (prev - target).abs() > 0.32 {
        target
    } else {
        prev * 0.78 + target * 0.22
    }
}
mod motion24;
fn solve(a: &[f64], clean: bool) -> Vec<f32> {
    let mut q = [[0.; 41]; 40];
    for j in 0..40 {
        for k in 0..40 {
            q[j][k] = a[j.min(k) * 41 + j.max(k)];
        }
        q[j][j] += 20000.
            + a[1680]
                * if j >= 36 {
                    if clean { 5000. } else { 2. }
                } else {
                    if clean { 4. } else { 1.5 }
                };
        q[j][40] = a[j * 41 + 40];
    }
    for j in 0..40 {
        let scale = q[j][j];
        assert!(scale > 0.);
        for k in j..41 {
            q[j][k] /= scale;
        }
        for i in 0..40 {
            if i != j {
                let s = q[i][j];
                for k in j..41 {
                    q[i][k] -= s * q[j][k];
                }
            }
        }
    }
    q.iter().map(|v| v[40] as f32).collect()
}
fn blend(a: &[f32], b: &[f32], alpha: f32) -> Vec<f32> {
    a.iter().zip(b).map(|(x, y)| x + alpha * (y - x)).collect()
}
fn feed(history: &mut motion24::History, src: u64, f: u64, input: &[u8]) {
    history.current.copy_from_slice(&input[..L]);
    history.step();
    write(
        src,
        &input[..L].iter().map(|&v| v as f32).collect::<Vec<_>>(),
    );
    write(
        f,
        &history
            .features
            .iter()
            .map(|&v| (v as f32 - 128.) * 0.1)
            .collect::<Vec<_>>(),
    );
}
fn main() {
    let dev = Device::new(concat!(
        "#define DIRECT360\n",
        include_str!("poly21.cu"),
        "\n",
        include_str!("temporal24.cu")
    ));
    let fit = dev.kernel("learn24");
    let infer = dev.kernel("infer24");
    let sharp = weights("../v22/weights.bin");
    let soft = weights("../v23/soft.bin");
    let (src, w, f, h, g, m, out) = (
        alloc(L),
        alloc(45 * 36),
        alloc(L * 4),
        alloc(H),
        alloc(45 * 1681),
        alloc(45 * 40),
        alloc(3 * H),
    );
    let mut lr = vec![0; L * 3 / 2];
    let mut hr = vec![0; H * 3 / 2];
    let mut baseline = hr.clone();
    let mut banks = vec![];
    let mut history = motion24::History::new();

    for suffix in ["lr", "soft"] {
        let mut stats = vec![0f64; 45 * 1681];
        let mut frames = 0;
        let mut sample_count = 0u64;
        write(
            w,
            &blend(&sharp, &soft, if suffix == "lr" { 0. } else { 0.78 }),
        );
        for scene in [
            "AnnWagner",
            "CoryGardner",
            "Beauty215",
            "Jockey215",
            "ReadySteadyGo300",
            "shot34",
            "shot205",
            "shot244",
            "shot295",
            "shot365",
            "shot395",
            "shot455",
            "shot485",
            "shot550",
        ] {
            history.reset();
            let mut input = File::open(format!("{scene}.{suffix}")).unwrap();
            let mut label = File::open(format!("{scene}.yuv")).unwrap();
            let n = input.metadata().unwrap().len() as usize / lr.len();
            assert_eq!(label.metadata().unwrap().len() as usize, n * hr.len());
            write(g, &vec![0.; 45 * 1681]);
            for frame in 0..n {
                input.read_exact(&mut lr).unwrap();
                label.read_exact(&mut hr).unwrap();
                feed(&mut history, src, f, &lr);
                if frame == 0 {
                    continue;
                }
                write(h, &hr[..H].iter().map(|&v| v as f32).collect::<Vec<_>>());
                fit.run(
                    H.div_ceil(128 * 13),
                    &mut [src, f, w, h, g, (frames % 13) as u64],
                );
                frames += 1;
            }
            let sums = read(g, 45 * 1681);
            sample_count += sums.chunks(1681).map(|c| c[1680] as u64).sum::<u64>();
            for (v, t) in stats.iter_mut().zip(sums) {
                // Prevent a single bright, busy pan from dominating the fit.
                let balance = if scene.starts_with("shot") {
                    0.35
                } else if scene.ends_with("215") || scene.ends_with("300") {
                    0.4
                } else {
                    1.
                };
                *v += balance * t as f64;
            }
            println!("{suffix} {scene} {n} frames");
        }
        let coeff: Vec<f32> = stats
            .chunks(1681)
            .flat_map(|s| solve(s, suffix == "lr"))
            .collect();
        println!("fit {suffix}: {frames} targets, {} samples", sample_count);
        banks.push(coeff);
    }
    fs::write(
        "temporal.bin",
        banks
            .iter()
            .flatten()
            .flat_map(|x| x.to_le_bytes())
            .collect::<Vec<_>>(),
    )
    .unwrap();
    for scene in [
        "face",
        "motion",
        "trees",
        "soft-face",
        "soft-motion",
        "soft-trees",
        "episode",
    ] {
        let name = scene.trim_start_matches("soft-");
        let degraded = name != scene;
        let dir = if degraded { "../v23" } else { "../v22" };
        let paths = if name == "trees" {
            if degraded {
                (
                    "trees.soft".into(),
                    "trees.softbase".into(),
                    "trees.yuv".into(),
                )
            } else {
                ("trees.lr".into(), "trees.base".into(), "trees.yuv".into())
            }
        } else {
            (
                format!("{dir}/{name}.lr"),
                format!("{dir}/{name}.base"),
                format!("../v21/{name}.yuv"),
            )
        };
        let mut input = File::open(paths.0).unwrap();
        let mut base = File::open(paths.1).ok();
        let mut truth = File::open(paths.2).ok();
        let mut dest = if scene == "episode" {
            Some(File::create("episode.y").unwrap())
        } else {
            None
        };
        let mut mix = -1.;
        let mut err = [0f64; 4];
        let mut wins = 0;
        let mut change = 0f64;
        let n = input.metadata().unwrap().len() as usize / lr.len();
        history.reset();
        for _ in 0..n {
            input.read_exact(&mut lr).unwrap();
            feed(&mut history, src, f, &lr);
            mix = strength(&lr, mix);
            write(w, &blend(&sharp, &soft, mix));
            write(m, &blend(&banks[0], &banks[1], mix / 0.78));
            infer.run(H / 128, &mut [src, f, w, m, out]);
            sync();
            let vals = read(out, 3 * H / 4);
            let pixels: &[u8] = unsafe { std::slice::from_raw_parts(vals.as_ptr().cast(), 3 * H) };
            if let Some(file) = &mut dest {
                file.write_all(&pixels[2 * H..]).unwrap();
                change += pixels[..H]
                    .iter()
                    .zip(&pixels[2 * H..])
                    .map(|(x, y)| x.abs_diff(*y) as u64)
                    .sum::<u64>() as f64;
                continue;
            }
            base.as_mut().unwrap().read_exact(&mut baseline).unwrap();
            truth.as_mut().unwrap().read_exact(&mut hr).unwrap();
            let mut frame = [0u64; 4];
            for i in 0..hr.len() {
                let e = (baseline[i] as i32 - hr[i] as i32).pow(2) as u64;
                frame[0] += e;
                for j in 0..3 {
                    frame[j + 1] += if i < H {
                        (pixels[j * H + i] as i32 - hr[i] as i32).pow(2) as u64
                    } else {
                        e
                    };
                }
            }
            if frame[3] < frame[0] {
                wins += 1;
            }
            for j in 0..4 {
                err[j] += frame[j] as f64;
            }
        }
        if dest.is_some() {
            println!("episode mean change {}", change / (n * H) as f64);
        } else {
            println!(
                "{scene} wins {wins}/{n} Lanczos, Adaptive, no history, temporal {:?}",
                err.map(|e| e / (n * hr.len()) as f64)
            );
        }
    }
}
