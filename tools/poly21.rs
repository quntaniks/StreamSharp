mod gpu;
use gpu::*;
use std::{
    fs::{self, File},
    io::{Read, Write},
    time::Instant,
};
const N: usize = 1920 * 1080;
const DIRECT: bool = cfg!(direct360);
const L: usize = if DIRECT { 640 * 360 } else { 854 * 480 };
const B: usize = if DIRECT { 3 * 3 * 5 } else { 32 * 9 * 5 };
fn reference(name: &str) -> File {
    let root = if DIRECT { "../v21" } else { "." };
    File::open(format!("{root}/{name}.yuv")).unwrap()
}
const M: usize = 37 * 37;
fn sinc(x: f64) -> f64 {
    let a = x * std::f64::consts::PI;
    if x.abs() < 1e-8 { 1. } else { a.sin() / a }
}
fn taps(f: f64) -> [f64; 6] {
    let v: [f64; 6] = std::array::from_fn(|i| {
        let x = i as f64 - 2. - f;
        sinc(x) * sinc(x / 3.)
    });
    let sum: f64 = v.iter().sum();
    v.map(|x| x / sum)
}
// Solve each regularized least-squares system around the analytic Lanczos prior.
// The center sample absorbs the DC constraint, preserving constant patches.
fn solve(b: usize, a: &[f32]) -> Vec<f32> {
    let x = if DIRECT {
        taps(((b + 2) % 3) as f64 / 3.)
    } else {
        taps(((b % 32) as f64 + 0.5) / 32.)
    };
    let y = if DIRECT {
        taps(((b / 3 + 2) % 3) as f64 / 3.)
    } else {
        taps((((b / 32 % 9) * 8 + 13) % 18) as f64 / 18.)
    };
    let mut q = [[0f64; 37]; 36];
    let lambda = 100000. + 25. * a[M - 1] as f64;
    for j in 0..36 {
        for k in 0..36 {
            q[j][k] = a[j.min(k) * 37 + j.max(k)] as f64;
        }
        q[j][j] += lambda;
        q[j][36] = a[j * 37 + 36] as f64 + lambda * x[j % 6] * y[j / 6];
    }
    for j in 0..36 {
        let scale = q[j][j];
        assert!(scale > 0.);
        for k in j..37 {
            q[j][k] /= scale;
        }
        for i in 0..36 {
            if i != j {
                let s = q[i][j];
                for k in j..37 {
                    q[i][k] -= s * q[j][k];
                }
            }
        }
    }
    let mut w: Vec<f32> = q.iter().map(|v| v[36] as f32).collect();
    w[14] += 1. - w.iter().sum::<f32>();
    w
}
fn upload(ptr: u64, b: &[u8]) {
    write(ptr, &b.iter().map(|&x| x as f32).collect::<Vec<_>>())
}
fn main() {
    let dev = Device::new(if DIRECT {
        concat!("#define DIRECT360\n", include_str!("poly21.cu"))
    } else {
        include_str!("poly21.cu")
    });
    let fit = dev.kernel("fit");
    let apply = dev.kernel("apply");
    let (s, h, g, w) = (alloc(L), alloc(N), alloc(B * M), alloc(B * 36));
    let mut lr = vec![0u8; L * 3 / 2];
    let mut hr = vec![0u8; N * 3 / 2];
    let mut input = File::open("train.lr").unwrap();
    let mut truth = reference("train");
    let start = Instant::now();
    let frames = truth.metadata().unwrap().len() as usize / hr.len();
    assert!(frames > 0);
    let zeros = vec![0.; B * M];
    let mut sum = vec![0f64; B * M];
    for i in 0..frames {
        input.read_exact(&mut lr).unwrap();
        truth.read_exact(&mut hr).unwrap();
        upload(s, &lr[..L]);
        upload(h, &hr[..N]);
        if DIRECT {
            // Fit every phase of every pixel. Accumulate per-frame systems in f64.
            write(g, &zeros);
            for offset in 0..7 {
                fit.run(N.div_ceil(7 * 128), &mut [s, h, g, offset]);
            }
            for (dst, val) in sum.iter_mut().zip(read(g, B * M)) {
                *dst += val as f64;
            }
        } else {
            fit.run(N.div_ceil(7 * 128), &mut [s, h, g, (i % 7) as u64]);
        }
    }
    let stats = if DIRECT {
        sum.into_iter().map(|x| x as f32).collect()
    } else {
        read(g, B * M)
    };
    let samples = stats.chunks(M).map(|c| c[M - 1] as u64).sum::<u64>();
    let weights: Vec<f32> = stats
        .chunks(M)
        .enumerate()
        .flat_map(|(i, a)| solve(i, a))
        .collect();
    println!(
        "fit {} frames {} samples {:?} min bin {}",
        frames,
        samples,
        start.elapsed(),
        stats.chunks(M).map(|c| c[M - 1] as u32).min().unwrap()
    );
    fs::write(
        "weights.bin",
        weights
            .iter()
            .flat_map(|x| x.to_le_bytes())
            .collect::<Vec<_>>(),
    )
    .unwrap();
    write(w, &weights);
    for name in ["face", "motion"] {
        let mut input = File::open(format!("{name}.lr")).unwrap();
        let mut base = File::open(format!("{name}.base")).unwrap();
        let mut truth = reference(name);
        let mut out = File::create(format!("{name}.out")).unwrap();
        let mut refbuf = hr.clone();
        let mut ms = vec![];
        let mut mse = [0f64; 2];
        let mut wins = 0;
        for _ in 0..truth.metadata().unwrap().len() as usize / hr.len() {
            input.read_exact(&mut lr).unwrap();
            base.read_exact(&mut hr).unwrap();
            truth.read_exact(&mut refbuf).unwrap();
            upload(s, &lr[..L]);
            sync();
            let t = Instant::now();
            apply.run(N / 128, &mut [s, w, h]);
            sync();
            ms.push(t.elapsed().as_secs_f64() * 1000.);
            let values = read(h, N);
            let mut err = [0f64; 2];
            for i in 0..hr.len() {
                let orig = hr[i];
                if i < N {
                    hr[i] = values[i].round() as u8;
                }
                for (j, v) in [orig, hr[i]].iter().enumerate() {
                    err[j] += (*v as f64 - refbuf[i] as f64).powi(2);
                }
            }
            if err[1] < err[0] {
                wins += 1;
            }
            for j in 0..2 {
                mse[j] += err[j];
            }
            out.write_all(&hr).unwrap();
        }
        ms.sort_by(f64::total_cmp);
        println!(
            "{name} frames {} wins {wins} MSE {:?} kernel p95 {} ms",
            ms.len(),
            mse.map(|a| a / (hr.len() * ms.len()) as f64),
            ms[ms.len() * 95 / 100]
        );
    }
}
