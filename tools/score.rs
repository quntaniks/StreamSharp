//! Quality of 2x luminance reconstruction before the presentation shader.
//! Each photo contributes equally. Evaluate non-overlapping 8x8 SSIM tiles.
#![allow(dead_code)]
include!("fit_body.rs");
#[derive(Clone, Copy, Default)]
struct Scores {
    psnr: f64,
    ssim: f64,
    grad: f64,
    texture: f64,
}
impl Scores {
    fn record(&mut self, t: &[u8], p: &[u8]) {
        let mut se = 0.;
        let mut ss = 0.;
        let mut grad = 0.;
        let mut energy = 0.;
        let span = 2 * W;
        for y in (24..span - 24).step_by(8) {
            for x in (24..span - 24).step_by(8) {
                let (mut a, mut b, mut c, mut d, mut e) = (0., 0., 0., 0., 0.);
                for yy in y..y + 8 {
                    for xx in x..x + 8 {
                        let i = yy * span + xx;
                        let m = t[i] as f64;
                        let n = p[i] as f64;
                        a += m;
                        b += n;
                        c += m * m;
                        d += n * n;
                        e += m * n;
                        se += (m - n).powi(2);
                        for j in [i + 1, i + span] {
                            let dp = n - p[j] as f64;
                            let dt = m - t[j] as f64;
                            grad += (dp - dt).powi(2);
                            energy += dp * dp;
                        }
                    }
                }
                a /= 64.;
                b /= 64.;
                c = c / 64. - a * a;
                d = d / 64. - b * b;
                e = e / 64. - a * b;
                ss += (2. * a * b + 6.5025) * (2. * e + 58.5225)
                    / ((a * a + b * b + 6.5025) * (c + d + 58.5225));
            }
        }
        let size = ((span - 48) * (span - 48)) as f64;
        self.psnr += 10. * (65025. * size / se.max(0.0001)).log10();
        self.ssim += ss * 64. / size;
        self.grad += (grad / (2. * size)).sqrt();
        self.texture += (energy / (2. * size)).sqrt();
    }
}
fn main() {
    let args = env::args().collect::<Vec<_>>();
    let dir = Path::new(&args[1]);
    let group = &args[2];
    let (layers, base) = parse(SRC);
    let mut heads = vec![base];
    for name in args.iter().skip(3) {
        heads.push(parse(&fs::read_to_string(dir.join(name)).unwrap()).1)
    }
    let hr = fs::read(dir.join(format!("{group}.hr"))).unwrap();
    let n = hr.len() / 4 / P;
    for q in [21, 28, 34] {
        let low = fs::read(dir.join(format!("{group}{q}.lr"))).unwrap();
        assert_eq!(low.len(), n * P);
        let mut totals = vec![Scores::default(); heads.len()];
        thread::scope(|scope| {
            let mut jobs = vec![];
            for worker in 0..WORKERS {
                let (low, hr, layers, heads) = (&low, &hr, &layers, &heads);
                jobs.push(scope.spawn(move || {
                    let mut scores = vec![Scores::default(); heads.len()];
                    let mut outputs = vec![vec![0u8; 4 * P]; heads.len()];
                    for photo in (worker..n).step_by(WORKERS) {
                        let z = extract(&low[photo * P..][..P], layers);
                        let truth = &hr[photo * 4 * P..][..4 * P];
                        for y in 10..W - 10 {
                            for x in 10..W - 10 {
                                let i = y * W + x;
                                let f = row(&z, i);
                                for (h, out) in heads.iter().zip(outputs.iter_mut()) {
                                    for (j, c) in predict(&f, h).into_iter().enumerate() {
                                        out[high(i, j)] = (c * 255.).round() as u8
                                    }
                                }
                            }
                        }
                        for (s, p) in scores.iter_mut().zip(outputs.iter()) {
                            s.record(truth, p)
                        }
                    }
                    scores
                }));
            }
            for j in jobs {
                for (total, v) in totals.iter_mut().zip(j.join().unwrap()) {
                    total.psnr += v.psnr;
                    total.ssim += v.ssim;
                    total.grad += v.grad;
                    total.texture += v.texture;
                }
            }
        });
        for (idx, s) in totals.iter().enumerate() {
            let m = n as f64;
            println!(
                "{group},{q},{},{:.5},{:.6},{:.5},{:.5}",
                if idx == 0 { "0.2" } else { &args[2 + idx] },
                s.psnr / m,
                s.ssim / m,
                s.grad / m,
                s.texture / m
            );
        }
    }
}
