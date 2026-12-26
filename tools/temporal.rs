#![allow(dead_code)]
include!("fit_body.rs");
mod gpu;
use gpu::{Device, Kernel, alloc, read, write};
const INIT: &str = include_str!("../engine/vendor/StreamSharp-0.4.glsl");
const S: usize = 32;
const AREA: usize = S * S;
const PIX: usize = AREA * 8;
const NUM: usize = 4 * 8 * 12 * 12;
const WIDTH: usize = 384;
const FRAME: usize = WIDTH * 320;
#[derive(Clone)]
struct Clip {
    id: String,
    low: [Vec<u8>; 2],
    hi: Vec<u8>,
}
fn clips(dir: &Path, split: &str) -> Vec<Clip> {
    let mut files = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| {
            p.extension().is_some_and(|s| s == "hr")
                && p.file_name().unwrap().to_string_lossy().starts_with(split)
        })
        .collect::<Vec<_>>();
    files.sort();
    assert!(!files.is_empty());
    files
        .into_iter()
        .map(|p| {
            let hi = fs::read(&p).unwrap();
            let low = ["22", "31"].map(|s| fs::read(p.with_extension(s)).unwrap());
            assert_eq!(hi.len(), low[0].len() * 4);
            assert_eq!(low[0].len(), low[1].len());
            Clip {
                id: p.file_stem().unwrap().to_string_lossy().to_string(),
                low,
                hi,
            }
        })
        .collect()
}
struct Rand(u64);
impl Rand {
    fn pick(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 as usize) % n
    }
}
struct Batch {
    lo: Vec<f32>,
    hi: Vec<f32>,
}
fn batch(clips: &[Clip], rng: &mut Rand, train: bool) -> Batch {
    let mut lo = vec![0.; PIX * 2];
    let mut hi = vec![0.; PIX * 4];
    for pair in 0..4 {
        let clip = if train && pair == 1 && rng.pick(3) == 0 {
            let id = if rng.pick(2) == 0 {
                "train_four"
            } else {
                "train_kristen"
            };
            clips.iter().find(|c| c.id == id).unwrap()
        } else {
            &clips[rng.pick(clips.len())]
        };
        let src = &clip.low[rng.pick(2)];
        let frame = rng.pick(src.len() / FRAME - 1);
        let flip = train && rng.pick(2) == 1;
        // Mix uniform, central and motion-biased samples of the actual adjacent frames.
        let mut best = (0, 0, 0);
        let tries = if train && pair % 2 == 0 { 5 } else { 1 };
        for k in 0..tries {
            let (x, y) = if train && pair == 1 {
                (64 + rng.pick(224), 24 + rng.pick(156))
            } else {
                (rng.pick(WIDTH - S + 1), rng.pick(320 - S + 1))
            };
            let mut activity = 0;
            for j in (1..S).step_by(5) {
                for i in (1..S).step_by(5) {
                    let a = frame * FRAME + (y + j) * WIDTH + x + i;
                    activity += src[a].abs_diff(src[a + FRAME]).min(35) as u32;
                }
            }
            if k == 0 || activity > best.0 {
                best = (activity, x, y);
            }
        }
        for f in 0..2 {
            for y in 0..S {
                for x in 0..S {
                    let xx = best.1 + if flip { S - 1 - x } else { x };
                    let yy = best.2 + y;
                    let index = (pair * 2 + f) * AREA + y * S + x;
                    lo[index] = src[(frame + f) * FRAME + yy * WIDTH + xx] as f32 / 255.;
                    let prior =
                        src[(frame + f).saturating_sub(1) * FRAME + yy * WIDTH + xx] as f32 / 255.;
                    let delta = prior - lo[index];
                    lo[index + PIX] = delta * 4.0 / (1.0 + 144.0 * delta * delta);
                    for j in 0..4 {
                        let dx = if flip { 1 - j / 2 } else { j / 2 };
                        let dy = j % 2;
                        let h = (frame + f) * 4 * FRAME + (yy * 2 + dy) * WIDTH * 2 + 2 * xx + dx;
                        hi[index + j * PIX] = clip.hi[h] as f32 / 255.;
                    }
                }
            }
        }
    }
    Batch { lo, hi }
}
fn kernels(src: &str) -> Vec<Vec<f32>> {
    let (l, head) = parse(src);
    let mut result = vec![];
    for (i, layer) in l.into_iter().enumerate() {
        let mut w: Vec<f32> = layer.weights.into_iter().flatten().collect();
        w.extend(layer.bias);
        if i != 0 {
            w.extend(layer.alpha)
        }
        result.push(w)
    }
    result.push(head.into_iter().flatten().map(|v| v as f32).collect());
    result
}
fn expand(mut w: Vec<Vec<f32>>) -> Vec<Vec<f32>> {
    let old = w[0].clone();
    w[0] = vec![0.; 816];
    for i in 0..=25 {
        w[0][i * 32..i * 32 + 16].copy_from_slice(&old[i * 16..i * 16 + 16]);
    }
    let mut identity = vec![0.; 2336];
    for c in 0..16 {
        identity[1024 + 17 * c] = 1.;
        identity[2320 + c] = 1.;
    }
    w.insert(5, identity.clone());
    w.insert(6, identity);
    w
}
fn export(weights: &[Vec<f32>]) -> String {
    let mut code = String::from(
        "// StreamSharp 0.5: all CNN layers and PReLU slopes fine-tuned on HD video. LGPL-3.0-or-later.\n",
    );
    let mut block = 0;
    let mut at = 0;
    let blocks = INIT.split("//!HOOK LUMA").collect::<Vec<_>>();
    let mut template = blocks[..21].join("//!HOOK LUMA");
    for b in blocks[13..].iter() {
        template.push_str("//!HOOK LUMA");
        template.push_str(b);
    }
    for line in template.lines() {
        if line.starts_with("//!BIND LUMA") {
            code.push_str("//!BIND LUMA\n//!BIND HISTORY\n");
            continue;
        }
        if block > 0 && block <= 4 && line.starts_with("res += vec4") {
            let out = (block - 1) * 4;
            for c in 0..2 {
                let a = at * 16 + out;
                let values = weights[0][a..a + 4]
                    .iter()
                    .map(|v| format!("{v:.12}"))
                    .collect::<Vec<_>>()
                    .join(",");
                let tail = &line[line.find(") *").unwrap()..];
                code.push_str(&format!(
                    "res += vec4({values}{}\n",
                    if c == 0 {
                        tail.to_string()
                    } else {
                        tail.replace("LUMA", "HISTORY")
                    }
                ));
                at += 1;
            }
            continue;
        }
        if line.starts_with("//!HOOK LUMA") {
            block += 1;
            at = 0
        }
        if block == 0 || block > 33 {
            code.push_str(line);
            code.push('\n');
            continue;
        }
        let i = (block - 1) / 4;
        let out = (block - 1) % 4 * 4;
        let co = if i == 8 { 4 } else { 16 };
        let w = &weights[i];
        let count = w.len() - co * (if i == 8 || i == 0 { 1 } else { 2 });
        let (lo, indices) = if line.starts_with("vec4 res = vec4") {
            (
                line.find('(').unwrap() + 1,
                (0..4).map(|j| count + out + j).collect::<Vec<_>>(),
            )
        } else if line.starts_with("res = max") {
            (
                line.find("+ vec4(").unwrap() + 7,
                (0..4).map(|j| count + co + out + j).collect::<Vec<_>>(),
            )
        } else if line.starts_with("res += mat4") || line.starts_with("res += vec4") {
            let rows = if i == 0 { 1 } else { 4 };
            let ids = (0..rows * 4)
                .map(|n| (at + n / 4) * co + out + n % 4)
                .collect::<Vec<_>>();
            at += rows;
            (line.find('(').unwrap() + 1, ids)
        } else {
            code.push_str(line);
            code.push('\n');
            continue;
        };
        let end = lo + line[lo..].find(')').unwrap();
        code.push_str(&line[..lo]);
        code.push_str(
            &indices
                .iter()
                .map(|&j| format!("{:.12}", w[j]))
                .collect::<Vec<_>>()
                .join(","),
        );
        code.push_str(&line[end..]);
        code.push('\n');
    }
    assert_eq!(block, 34);
    code
}
struct Stage {
    ci: usize,
    co: usize,
    k: usize,
    params: usize,
    w: u64,
    prior: u64,
    m: u64,
    v: u64,
    dw: u64,
    z: u64,
    y: u64,
    dy: u64,
    dz: u64,
}
struct Net {
    layers: Vec<Stage>,
    x: u64,
    truth: u64,
    loss: u64,
    fwd: Kernel,
    obj: Kernel,
    back: Kernel,
    act: Kernel,
    grad: Kernel,
    step: Kernel,
}
impl Net {
    fn new(d: &Device, base: &[Vec<f32>]) -> Self {
        let mut layers = vec![];
        for (i, ws) in base.iter().enumerate() {
            let (ci, co, k) = match i {
                0 => (2, 16, 5),
                7 => (16, 16, 1),
                8 => (16, 4, 3),
                _ => (16, 16, 3),
            };
            let params = ws.len();
            let len = co * PIX;
            assert_eq!(
                params,
                co * (ci * k * k + if i == 0 || i == 8 { 1 } else { 2 })
            );
            let w = alloc(params);
            let prior = alloc(params);
            write(w, ws);
            write(prior, ws);
            layers.push(Stage {
                ci,
                co,
                k,
                params,
                w,
                prior,
                m: alloc(params),
                v: alloc(params),
                dw: alloc(params),
                z: alloc(len),
                y: alloc(len),
                dy: alloc(len),
                dz: alloc(len),
            });
        }
        Self {
            layers,
            x: alloc(PIX * 2),
            truth: alloc(4 * PIX),
            loss: alloc(12 * PIX),
            fwd: d.kernel("forward"),
            obj: d.kernel("objective"),
            back: d.kernel("backward"),
            act: d.kernel("activation"),
            grad: d.kernel("weight_grad"),
            step: d.kernel("update"),
        }
    }
    fn forward(&self, b: &Batch) {
        write(self.x, &b.lo);
        write(self.truth, &b.hi);
        for (i, l) in self.layers.iter().enumerate() {
            let x = if i == 0 { self.x } else { self.layers[i - 1].y };
            self.fwd.run(
                l.co * PIX / 128,
                &mut [
                    x,
                    l.w,
                    l.z,
                    l.y,
                    self.layers[0].y,
                    l.ci as u64,
                    l.co as u64,
                    l.k as u64,
                    i as u64,
                ],
            );
        }
        self.obj.run(
            4 * PIX / 128,
            &mut [self.layers[8].y, self.truth, self.layers[8].dy, self.loss],
        );
    }
    fn train(&self, b: &Batch, it: usize, steps: usize) {
        self.forward(b);
        for i in (0..9).rev() {
            let l = &self.layers[i];
            let x = if i == 0 { self.x } else { self.layers[i - 1].y };
            let dz = if i == 0 || i == 8 {
                l.dy
            } else {
                self.act.run(
                    l.co * PIX / 128,
                    &mut [l.dy, l.z, l.w, l.dz, (l.params - l.co) as u64],
                );
                l.dz
            };
            self.grad.run(
                l.params,
                &mut [x, dz, l.z, l.dy, l.dw, l.ci as u64, l.co as u64, l.k as u64],
            );
            if i != 0 {
                self.back.run(
                    l.ci * PIX / 128,
                    &mut [
                        dz,
                        l.w,
                        self.layers[i - 1].dy,
                        self.layers[7].dz,
                        l.ci as u64,
                        l.co as u64,
                        l.k as u64,
                        i as u64,
                    ],
                )
            }
            self.step.run(
                l.params.div_ceil(128),
                &mut [
                    l.w,
                    l.dw,
                    l.m,
                    l.v,
                    l.prior,
                    l.params as u64,
                    it as u64,
                    steps as u64,
                ],
            );
        }
    }
    fn weights(&self) -> Vec<Vec<f32>> {
        self.layers.iter().map(|l| read(l.w, l.params)).collect()
    }
    fn load(&self, ws: &[Vec<f32>]) {
        for (w, l) in ws.iter().zip(&self.layers) {
            write(l.w, w)
        }
    }
    fn evaluate(&self, clips: &[Clip], n: usize) -> [f64; 3] {
        let mut rng = Rand(20261225);
        let mut sum = [0.; 3];
        for _ in 0..n {
            let data = batch(clips, &mut rng, false);
            self.forward(&data);
            for (j, v) in read(self.loss, 12 * PIX).chunks(4 * PIX).enumerate() {
                sum[j] += v.iter().map(|&x| x as f64).sum::<f64>();
            }
        }
        sum.map(|x| (x / (n * NUM) as f64).sqrt() * 255.)
    }
}
fn display(id: &str, s: [f64; 3]) -> f64 {
    let psnr = 20. * (255. / s[0]).log10();
    println!(
        "{id}: PSNR {psnr:.4} dB; RMSE luma {:.5}, motion {:.5}, edge {:.5}",
        s[0], s[1], s[2]
    );
    s[0] + 0.24 * s[1] + 0.44 * s[2]
}
fn parse5(src: &str) -> (Vec<Layer>, Head) {
    let mut layers = Vec::new();
    let mut head = [[0.; 4]; N];
    for (i, b) in src.split("//!HOOK LUMA").skip(1).take(33).enumerate() {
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
                0 => 50,
                7 => 16,
                _ => 144,
            }
        );
        if group == 8 {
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
fn kernels5(src: &str) -> Vec<Vec<f32>> {
    let (l, head) = parse5(src);
    let mut result = vec![];
    for (i, layer) in l.into_iter().enumerate() {
        let mut w: Vec<f32> = layer.weights.into_iter().flatten().collect();
        w.extend(layer.bias);
        if i != 0 {
            w.extend(layer.alpha)
        }
        result.push(w)
    }
    result.push(head.into_iter().flatten().map(|v| v as f32).collect());
    result
}

fn main() {
    let args = env::args().collect::<Vec<_>>();
    let dir = Path::new(&args[1]);
    let steps: usize = args[2].parse().unwrap();
    let timer = std::time::Instant::now();
    let dev = Device::new(include_str!("temporal.cu"));
    let base = expand(kernels(INIT));
    let net = Net::new(&dev, &base);
    println!(
        "{} parameters in 9 convolutions and 7 PReLUs",
        base.iter().map(Vec::len).sum::<usize>()
    );
    if steps == 0 {
        let val = clips(dir, "val_");
        let test = clips(dir, "test_");
        for name in &args[3..] {
            let ws = kernels5(&fs::read_to_string(dir.join(name)).unwrap());
            assert_eq!(kernels5(&export(&ws)), ws);
            net.load(&base);
            display("validation prior", net.evaluate(&val, 128));
            net.load(&ws);
            display(name, net.evaluate(&val, 128));
            for set in test.chunks(1).chain(std::iter::once(test.as_slice())) {
                let id = if set.len() == 1 {
                    set[0].id.as_str()
                } else {
                    "aggregate"
                };
                let n = if set.len() == 1 { 128 } else { 512 };
                net.load(&base);
                display(&format!("{id} 0.4"), net.evaluate(set, n));
                net.load(&ws);
                display(&format!("{id} candidate"), net.evaluate(set, n));
                let mut reduced = ws.clone();
                for pos in 0..25 {
                    for x in &mut reduced[0][32 * pos + 16..32 * pos + 32] {
                        *x *= 0.35;
                    }
                }
                net.load(&reduced);
                display(&format!("{id} default 35%"), net.evaluate(set, n));
                let mut single = ws.clone();
                for pos in 0..25 {
                    single[0][32 * pos + 16..32 * pos + 32].fill(0.);
                }
                net.load(&single);
                display(&format!("{id} history disabled"), net.evaluate(set, n));
            }
        }
        return;
    }
    let train = clips(dir, "train_");
    let val = clips(dir, "val_");
    println!(
        "{} training clips, {} source frames",
        train.len(),
        train.iter().map(|c| c.hi.len() / 4 / FRAME).sum::<usize>()
    );
    let mut best = display("val 0.4", net.evaluate(&val, 128));
    let mut selected = 0;
    let mut rng = Rand(5182831);
    let mut ws = base.clone();
    for it in 1..=steps {
        net.train(&batch(&train, &mut rng, true), it, steps);
        if it == 1 || it % 2000 == 0 || it == steps {
            gpu::sync();
            let score = display(
                &format!("val step {it} ({:.1}s)", timer.elapsed().as_secs_f32()),
                net.evaluate(&val, 128),
            );
            assert!(score.is_finite());
            if score < best {
                best = score;
                selected = it;
                ws = net.weights();
                fs::write(dir.join("bestTemporal.glsl"), export(&ws)).unwrap()
            }
        }
    }
    println!("Selected step {selected}");
    for (i, (w, prior)) in ws.iter().zip(&base).enumerate() {
        let delta = w
            .iter()
            .zip(prior)
            .map(|(a, b)| (a - b).powi(2))
            .sum::<f32>()
            .sqrt();
        println!("Layer {i} parameter count {} L2 delta {delta:.8}", w.len());
        if selected == 0 {
            println!("No validation gain");
            return;
        }
        assert!(delta > 0.);
    }
    if steps < 200 {
        return;
    }
    let test = clips(dir, "test_");
    for set in test.chunks(1).chain(std::iter::once(test.as_slice())) {
        let id = if set.len() == 1 {
            &set[0].id
        } else {
            "aggregate"
        };
        let n = if set.len() == 1 { 128 } else { 512 };
        net.load(&base);
        display(&format!("{id} 0.4"), net.evaluate(set, n));
        net.load(&ws);
        display(&format!("{id} 0.5"), net.evaluate(set, n));
        let mut reduced = ws.clone();
        for pos in 0..25 {
            for x in &mut reduced[0][32 * pos + 16..32 * pos + 32] {
                *x *= 0.35;
            }
        }
        net.load(&reduced);
        display(&format!("{id} default 35%"), net.evaluate(set, n));
        let mut single = ws.clone();
        for pos in 0..25 {
            single[0][32 * pos + 16..32 * pos + 32].fill(0.);
        }
        net.load(&single);
        display(&format!("{id} history disabled"), net.evaluate(set, n));
    }
    fs::write(dir.join("temporal5.glsl"), export(&ws)).unwrap();
}
