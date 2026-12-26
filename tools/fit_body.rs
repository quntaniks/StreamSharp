// Fine-tune the last FSRCNNX convolution using ridge regression around upstream weights.
// The 16-channel feature extractor remains frozen. For training only, use native f32.
use std::{env, fs, path::Path, thread};
const W: usize = 160;
const P: usize = W * W;
const N: usize = 145;
const WORKERS: usize = 6;
const SRC: &str = include_str!("../engine/vendor/FSRCNNX.glsl");
type V = [f32; 16];
type Head = [[f64; 4]; N];
fn nums(s: &str) -> Vec<f32> {
    s.split_once('(')
        .unwrap()
        .1
        .split(')')
        .next()
        .unwrap()
        .split(',')
        .map(|v| v.trim().parse().unwrap())
        .collect()
}
fn offset(k: usize, side: usize) -> isize {
    (k % side) as isize * W as isize + (k / side) as isize - (side / 2 * (W + 1)) as isize
}
struct Layer {
    bias: V,
    alpha: V,
    weights: Vec<V>,
}
fn parse(src: &str) -> (Vec<Layer>, Head) {
    let mut layers = Vec::new();
    let mut head = [[0.; 4]; N];
    for (i, b) in src.split("//!HOOK LUMA").skip(1).take(25).enumerate() {
        let group = i / 4;
        let j = i % 4 * 4;
        if j == 0 {
            layers.push(Layer {
                bias: [0.; 16],
                alpha: [1.; 16],
                weights: vec![],
            })
        }
        let l = layers.last_mut().unwrap();
        let mut k = 0;
        for line in b.lines() {
            if line.starts_with("vec4 res = vec4") {
                l.bias[j..j + 4].copy_from_slice(&nums(line));
            }
            if line.starts_with("res = max") {
                l.alpha[j..j + 4].copy_from_slice(&nums(line.split_once(" + vec4").unwrap().1));
            }
            if line.starts_with("res += mat4") || line.starts_with("res += vec4") {
                let vals = nums(line);
                for part in vals.chunks_exact(4) {
                    if j == 0 {
                        l.weights.push([0.; 16])
                    }
                    l.weights[k][j..j + 4].copy_from_slice(part);
                    k += 1;
                }
            }
        }
        assert_eq!(
            k,
            match group {
                0 => 25,
                5 => 16,
                _ => 144,
            }
        );
        if group == 6 {
            for j in 0..4 {
                head[N - 1][j] = l.bias[j] as f64;
                for i in 0..144 {
                    head[i][j] = l.weights[i][j] as f64
                }
            }
        }
    }
    layers.pop();
    (layers, head)
}
#[inline(always)]
fn add(acc: &mut V, x: f32, w: &V) {
    for j in 0..16 {
        acc[j] = x.mul_add(w[j], acc[j]);
    }
}
fn extract(src: &[u8], layers: &[Layer]) -> Vec<V> {
    let mut skip = vec![[0.; 16]; P];
    let mut a = skip.clone();
    let mut b = a.clone();
    for i in 2 * W..P - 2 * W {
        if i % W < 2 || i % W >= W - 2 {
            continue;
        }
        let mut r = layers[0].bias;
        for k in 0..25 {
            add(
                &mut r,
                src[i.wrapping_add_signed(offset(k, 5))] as f32 / 255.,
                &layers[0].weights[k],
            );
        }
        skip[i] = r;
    }
    a.copy_from_slice(&skip);
    for (idx, l) in layers.iter().enumerate().skip(1) {
        let last = idx == 5;
        for y in 3..W - 3 {
            for x in (4..W - 4).step_by(4) {
                let i = y * W + x;
                let mut sum = [l.bias; 4];
                for k in 0..if last { 1 } else { 9 } {
                    let p = if last {
                        i
                    } else {
                        i.wrapping_add_signed(offset(k, 3))
                    };
                    let pixels = &a[p..p + 4];
                    for (j, kernel) in l.weights[16 * k..16 * k + 16].iter().enumerate() {
                        for t in 0..4 {
                            add(&mut sum[t], pixels[t][j], kernel);
                        }
                    }
                }
                for t in 0..4 {
                    for j in 0..16 {
                        let v = sum[t][j] + if last { skip[i + t][j] } else { 0. };
                        b[i + t][j] = if v < 0. { v * l.alpha[j] } else { v };
                    }
                }
            }
        }
        std::mem::swap(&mut a, &mut b);
    }
    a
}
fn row(z: &[V], i: usize) -> [f64; N] {
    let mut f = [1.; N];
    for k in 0..9 {
        let v = &z[i.wrapping_add_signed(offset(k, 3))];
        for j in 0..16 {
            f[k * 16 + j] = v[j] as f64
        }
    }
    f
}
fn predict(f: &[f64; N], w: &Head) -> [f64; 4] {
    let mut v = [0.; 4];
    for i in 0..N {
        for k in 0..4 {
            v[k] += w[i][k] * f[i]
        }
    }
    v
}
fn high(i: usize, j: usize) -> usize {
    (i / W * 2 + j % 2) * W * 2 + i % W * 2 + j / 2
}
struct Stats {
    cov: Vec<[f64; N]>,
    target: Head,
    count: usize,
}
impl Stats {
    fn new() -> Self {
        Self {
            cov: vec![[0.; N]; N],
            target: [[0.; 4]; N],
            count: 0,
        }
    }
    fn observe(&mut self, f: &[f64; N], y: [f64; 4]) {
        self.count += 1;
        for i in 0..N {
            let r = &mut self.cov[i];
            for j in 0..=i {
                r[j] += f[i] * f[j]
            }
            for k in 0..4 {
                self.target[i][k] += f[i] * y[k]
            }
        }
    }
    fn combine(&mut self, b: Self) {
        self.count += b.count;
        for i in 0..N {
            for j in 0..N {
                self.cov[i][j] += b.cov[i][j]
            }
            for k in 0..4 {
                self.target[i][k] += b.target[i][k]
            }
        }
    }
    fn solve(&self, prior: &Head, lambda: f64) -> Head {
        let mut m = self.cov.clone();
        let mut y = self.target;
        for i in 0..N {
            let reg = lambda * self.count as f64;
            m[i][i] += reg;
            for k in 0..4 {
                y[i][k] += reg * prior[i][k]
            }
            for j in 0..=i {
                let mut s = m[i][j];
                for k in 0..j {
                    s -= m[i][k] * m[j][k]
                }
                m[i][j] = if i == j {
                    assert!(s > 0.);
                    s.sqrt()
                } else {
                    s / m[j][j]
                };
            }
            for k in 0..4 {
                for j in 0..i {
                    y[i][k] -= m[i][j] * y[j][k]
                }
                y[i][k] /= m[i][i];
            }
        }
        for i in (0..N).rev() {
            for k in 0..4 {
                for j in i + 1..N {
                    y[i][k] -= m[j][i] * y[j][k]
                }
                y[i][k] /= m[i][i]
            }
        }
        y
    }
}
fn emit(w: &Head) -> String {
    let mut model = String::from(
        "// StreamSharp 0.3: output layer adapted on BSDS500 training split. LGPL-3.0-or-later.\n",
    );
    let mut active = false;
    let mut at = 0;
    for line in SRC.lines() {
        if line.starts_with("//!DESC sub-pixel") {
            active = true
        }
        if active && line.starts_with("return") {
            active = false
        }
        if active && (line.starts_with("res += mat4") || line.starts_with("vec4 res = vec4")) {
            let n = if line.starts_with("vec4") { 1 } else { 4 };
            let start = if n == 1 { N - 1 } else { at };
            let a = line.find('(').unwrap();
            let b = line.find(')').unwrap();
            let vals = w[start..start + n]
                .iter()
                .flatten()
                .map(|x| format!("{x:.10}"))
                .collect::<Vec<_>>();
            model.push_str(&format!(
                "{}{}{}\n",
                &line[..=a],
                vals.join(","),
                &line[b..]
            ));
            if n == 4 {
                at += n
            }
        } else {
            model.push_str(line);
            model.push('\n');
        }
    }
    assert_eq!(at, 144);
    model
}
fn fit() {
    let args = env::args().collect::<Vec<_>>();
    let dir = Path::new(&args[1]);
    let (layers, base) = parse(SRC);
    let variant: usize = args.get(2).map(|s| s.parse().unwrap()).unwrap_or(0);
    let boost = [0., 0.12, 0.28, 0.0][variant];
    let train = fs::read(dir.join("train.hr")).unwrap();
    let mut total = Stats::new();
    for q in [21, 28, 34] {
        let low = fs::read(dir.join(format!("train{q}.lr"))).unwrap();
        assert_eq!(low.len(), P * 200);
        assert_eq!(train.len(), low.len() * 4);
        thread::scope(|scope| {
            let mut jobs = vec![];
            for worker in 0..WORKERS {
                let (low, train, layers) = (&low, &train, &layers);
                jobs.push(scope.spawn(move || {
                    let mut data = Stats::new();
                    for photo in (worker..200).step_by(WORKERS) {
                        let features = extract(&low[photo * P..][..P], layers);
                        let hr = &train[photo * 4 * P..][..4 * P];
                        for y in (10 + photo % 4..W - 10).step_by(4) {
                            for x in (10 + (photo / 4 + y) % 4..W - 10).step_by(4) {
                                let i = y * W + x;
                                let f = row(&features, i);
                                let truth = std::array::from_fn(|k| hr[high(i, k)] as f64 / 255.);
                                if variant == 0 {
                                    data.observe(&f, truth);
                                } else {
                                    let mut sum = 0.;
                                    let mut sq = 0.;
                                    for dy in 0..8 {
                                        for dx in 0..8 {
                                            let value = hr
                                                [high(i, 0) + (dy + 1) * 2 * W + dx - 4 - 5 * 2 * W]
                                                as f64;
                                            sum += value;
                                            sq += value * value;
                                        }
                                    }
                                    // Reduce the influence of highly textured patches when fitting low-contrast areas.
                                    let rms = (sq / 64. - (sum / 64.).powi(2)).max(0.).sqrt();
                                    let factor = (30. / (14. + rms)).clamp(0.45, 1.65).sqrt();
                                    let goal = std::array::from_fn(|k| {
                                        let p = high(i, k);
                                        let average = (hr[p - 2] as f64
                                            + hr[p + 2] as f64
                                            + hr[p - 4 * W] as f64
                                            + hr[p + 4 * W] as f64)
                                            / (4. * 255.);
                                        factor
                                            * (truth[k]
                                                + boost * (truth[k] - average).clamp(-0.20, 0.20))
                                    });
                                    data.observe(&f.map(|v| v * factor), goal)
                                }
                            }
                        }
                    }
                    data
                }));
            }
            for job in jobs {
                total.combine(job.join().unwrap())
            }
        });
        println!(
            "Training CRF {q} complete. Cumulative patches {}",
            total.count
        );
    }
    for (offset, lambda) in [0.000001, 0.00002, 0.0003].into_iter().enumerate() {
        let idx = variant * 3 + offset;
        let w = total.solve(&base, lambda);
        let delta = w
            .iter()
            .flatten()
            .zip(base.iter().flatten())
            .map(|(a, b)| (a - b).powi(2))
            .sum::<f64>()
            .sqrt();
        assert!(delta.is_finite() && delta > 0.);
        println!("Candidate {idx} lambda {lambda} weight delta {delta:.6}");
        fs::write(dir.join(format!("candidate{idx}.glsl")), emit(&w)).unwrap();
    }
}
