// Identical causal motion features for CUDA fitting and Chrome/Wasm playback.
pub const L: usize = 640 * 360;
pub struct History {
    pub current: Vec<u8>,
    past: [Vec<u8>; 2],
    count: usize,
    pub features: Vec<u8>,
}
impl History {
    pub fn new() -> Self {
        Self {
            current: vec![0; L],
            past: [vec![0; L], vec![0; L]],
            count: 0,
            features: vec![128; 4 * L],
        }
    }
    pub fn reset(&mut self) {
        self.count = 0;
    }
    pub fn step(&mut self) {
        let im = &self.current;
        if self.count > 0 {
            let diff: u32 = (0..L)
                .step_by(97)
                .map(|k| im[k].abs_diff(self.past[0][k]) as u32)
                .sum();
            if diff > 34 * (L / 97) as u32 {
                self.count = 0
            }
        }
        self.features.fill(128);
        for h in 0..self.count {
            let prev = &self.past[h];
            for y in (8..352).step_by(8) {
                for x in (8..632).step_by(8) {
                    let idx = y * 640 + x;
                    let (offset, dx, dy, conf) = flow(im, prev, idx);
                    if conf <= 0. {
                        continue;
                    }
                    let sx = if dx >= 0. { 1 } else { -1 };
                    let sy = if dy >= 0. { 640 } else { -640 };
                    let fx = dx.abs();
                    let fy = dy.abs();
                    for j in 0..8 {
                        for i in 0..8 {
                            let k = idx + j * 640 + i;
                            let p = k as i32 + offset;
                            let a = prev[p as usize] as f32;
                            let b = prev[(p + sx) as usize] as f32;
                            let c = prev[(p + sy) as usize] as f32;
                            let d = prev[(p + sx + sy) as usize] as f32;
                            let r = (a + (b - a) * fx) * (1. - fy) + (c + (d - c) * fx) * fy
                                - im[k] as f32;
                            // Compensate fractional-pixel interpolation's loss of edge contrast.
                            let lap =
                                |s: usize| im[k - s] as f32 + im[k + s] as f32 - 2. * im[k] as f32;
                            let detail =
                                r - 0.42 * (fx * (1. - fx) * lap(1) + fy * (1. - fy) * lap(640));
                            let v = conf * detail * (1. - detail.abs() / 32.).max(0.);
                            let f = &mut self.features[k * 4..k * 4 + 4];
                            f[h] = (128. + v * 10. + 0.5) as u8;
                            f[2] = (f[2] as f32 + v * dx * 10. + 0.5) as u8;
                            f[3] = (f[3] as f32 + v * dy * 10. + 0.5) as u8;
                        }
                    }
                }
            }
        }
        self.past.swap(0, 1);
        std::mem::swap(&mut self.current, &mut self.past[0]);
        self.count = (self.count + 1).min(2);
    }
}
#[inline(always)]
fn cost(a: &[u8], b: &[u8], idx: usize, shift: i32) -> i32 {
    let mut err = 0;
    for y in 0..4 {
        let i = idx + 1280 * y + 640;
        let j = (i as i32 + shift) as usize;
        for x in [0, 2, 4, 6] {
            err += a[i + x].abs_diff(b[j + x]) as i32;
        }
    }
    err
}
fn flow(a: &[u8], b: &[u8], idx: usize) -> (i32, f32, f32, f32) {
    let mut best = cost(a, b, idx, 0);
    let mut offset = 0;
    if best < 8 {
        return (0, 0., 0., 1.);
    }
    // Test one-pixel translations before the coarse search can leave the local minimum.
    for delta in [-1, 1, -640, 640] {
        let score = cost(a, b, idx, delta);
        if score == 0 {
            return (delta, 0., 0., 1.);
        }
        if score + 3 < best {
            best = score;
            offset = delta;
        }
    }
    for step in [4, 2, 1] {
        let center = offset;
        for delta in [-step, step, -640 * step, 640 * step] {
            // Keep a one-pixel border for subpixel interpolation.
            let candidate = center + delta;
            let dx = (candidate + 320).rem_euclid(640) - 320;
            if dx.abs() > 7 || (candidate - dx).abs() > 7 * 640 {
                continue;
            }
            let score = cost(a, b, idx, center + delta);
            if score + 3 < best {
                best = score;
                offset = center + delta
            }
        }
    }
    if best == 0 {
        return (offset, 0., 0., 1.);
    }
    let sub = |step| {
        let l = cost(a, b, idx, offset - step);
        let r = cost(a, b, idx, offset + step);
        (0.5 * (l - r) as f32 / (l + r - 2 * best).max(8) as f32).clamp(-0.5, 0.5)
    };
    (offset, sub(1), sub(640), (1. - best as f32 / 288.).max(0.))
}
#[cfg(target_arch = "wasm32")]
mod wasm {
    use super::*;
    #[no_mangle]
    pub extern "C" fn init() -> *mut History {
        Box::into_raw(Box::new(History::new()))
    }
    #[no_mangle]
    pub extern "C" fn input(h: &mut History) -> *mut u8 {
        h.current.as_mut_ptr()
    }
    #[no_mangle]
    pub extern "C" fn reset(h: &mut History) {
        h.reset()
    }
    #[no_mangle]
    pub extern "C" fn step(h: &mut History) -> *const u8 {
        h.step();
        h.features.as_ptr()
    }
    #[no_mangle]
    pub unsafe extern "C" fn release(p: *mut History) {
        drop(Box::from_raw(p))
    }
}
