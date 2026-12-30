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
fn main() {
    let dev = Device::new(concat!("#define DIRECT360\n", include_str!("poly21.cu")));
    let kernel = dev.kernel("apply");
    let sharp = weights("../v22/weights.bin");
    let raw = weights("weights.bin");
    // Shrink directional differences to avoid abrupt changes across adjacent regions.
    let soft: Vec<f32> = raw
        .iter()
        .enumerate()
        .map(|(i, value)| {
            let mean = (0..5).map(|k| raw[i % 324 + 324 * k]).sum::<f32>() / 5.;
            0.48 * value + 0.52 * mean
        })
        .collect();
    fs::write(
        "soft.bin",
        soft.iter()
            .flat_map(|v| v.to_le_bytes())
            .collect::<Vec<_>>(),
    )
    .unwrap();
    let (src, w, dst) = (alloc(L), alloc(sharp.len()), alloc(H));
    let mut lr = vec![0; L * 3 / 2];
    let mut hr = vec![0; H * 3 / 2];
    let mut orig = hr.clone();
    for scene in ["episode", "face", "motion", "soft-face", "soft-motion"] {
        let name = scene.trim_start_matches("soft-");
        let dir = if name == scene { "../v22" } else { "." };
        let mut input = File::open(format!("{dir}/{name}.lr")).unwrap();
        let mut base = File::open(format!("{dir}/{name}.base")).ok();
        let mut truth = File::open(format!("../v21/{name}.yuv")).ok();
        let mut output = if scene == "episode" {
            Some(File::create("episode.y").unwrap())
        } else {
            None
        };
        let mut alpha = -1.;
        let mut total = 0.;
        let mut losses = [0f64; 2];
        let mut wins = 0;
        let frames = input.metadata().unwrap().len() as usize / lr.len();
        for _ in 0..frames {
            input.read_exact(&mut lr).unwrap();
            alpha = strength(&lr, alpha);
            total += alpha;
            write(
                w,
                &sharp
                    .iter()
                    .zip(&soft)
                    .map(|(a, b)| a + alpha * (b - a))
                    .collect::<Vec<_>>(),
            );
            write(src, &lr[..L].iter().map(|&v| v as f32).collect::<Vec<_>>());
            kernel.run(H / 128, &mut [src, w, dst]);
            sync();
            let y: Vec<u8> = read(dst, H).into_iter().map(|v| v.round() as u8).collect();
            if let Some(f) = &mut output {
                f.write_all(&y).unwrap();
                continue;
            }
            base.as_mut().unwrap().read_exact(&mut hr).unwrap();
            truth.as_mut().unwrap().read_exact(&mut orig).unwrap();
            let mut err = [0f64; 2];
            for i in 0..hr.len() {
                let a = orig[i] as f64;
                err[0] += (hr[i] as f64 - a).powi(2);
                err[1] += ((if i < H { y[i] } else { hr[i] }) as f64 - a).powi(2);
            }
            if err[1] < err[0] {
                wins += 1;
            }
            losses[0] += err[0];
            losses[1] += err[1];
        }
        if name == "episode" {
            println!("episode mix {:.3}", total / frames as f32);
            continue;
        }
        println!(
            "{scene} mix {:.3}, wins {wins}/{frames} MSE {:?}",
            total / frames as f32,
            losses.map(|x| x / (frames * hr.len()) as f64)
        );
    }
}
