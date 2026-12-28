// RealBasicVSR x4 inference using the authors' EMA checkpoint with PyTorch CUDA.
// Independent Rust implementation following OpenMMLab BasicVSRNet / RealBasicVSRNet.
use pyo3::{
    prelude::*,
    types::{PyByteArray, PyBytes, PyDict},
};
use std::{collections::HashMap, fs, io::Write, time::Instant};
type T<'p> = Bound<'p, PyAny>;
struct Model<'p> {
    torch: T<'p>,
    f: T<'p>,
    w: HashMap<String, T<'p>>,
    grids: HashMap<(i32, i32), T<'p>>,
}
impl<'p> Model<'p> {
    fn conv(&self, x: &T<'p>, k: &str) -> PyResult<T<'p>> {
        let w = &self.w[&format!("{k}.weight")];
        let b = &self.w[&format!("{k}.bias")];
        let pad = if k.ends_with("fusion") {
            0
        } else if k.contains("spynet") {
            3
        } else {
            1
        };
        self.f.call_method1("conv2d", (x, w, b, 1, pad))
    }
    fn act(&self, x: T<'p>) -> PyResult<T<'p>> {
        self.f.call_method1("leaky_relu", (x, 0.1, true))
    }
    fn cat(&self, x: Vec<&T<'p>>) -> PyResult<T<'p>> {
        self.torch.call_method1("cat", (x, 1))
    }
    fn blocks(&self, x: &T<'p>, prefix: &str) -> PyResult<T<'p>> {
        let mut h = self.act(self.conv(x, &format!("{prefix}.main.0"))?)?;
        for i in 0..20 {
            let p = format!("{prefix}.main.2.{i}");
            let r = self
                .conv(&h, &format!("{p}.conv1"))?
                .call_method0("relu_")?;
            h = h.call_method1("add_", (self.conv(&r, &format!("{p}.conv2"))?,))?;
        }
        Ok(h)
    }
    fn resize(&self, x: &T<'p>, h: i32, w: i32, align: bool) -> PyResult<T<'p>> {
        self.f.call_method1(
            "interpolate",
            (x, (h, w), self.torch.py().None(), "bilinear", align),
        )
    }
    fn warp(&self, x: &T<'p>, flow: &T<'p>, h: i32, w: i32, border: bool) -> PyResult<T<'p>> {
        let grid = self.grids[&(h, w)]
            .call_method1("add", (flow.call_method1("permute", (0, 2, 3, 1))?,))?;
        for (i, n) in [w, h].iter().enumerate() {
            grid.call_method1("select", (-1, i))?
                .call_method1("mul_", (2. / (*n - 1) as f64,))?
                .call_method1("sub_", (1.,))?;
        }
        let feat = self.f.call_method1(
            "grid_sample",
            (
                x.call_method0("float")?,
                grid,
                "bilinear",
                if border { "border" } else { "zeros" },
                true,
            ),
        )?;
        if border {
            Ok(feat)
        } else {
            feat.call_method0("half")
        }
    }
    fn flow(&self, a: &T<'p>, b: &T<'p>) -> PyResult<T<'p>> {
        let mut scale = self
            .resize(
                &self.cat_batch(a, b)?.call_method0("float")?,
                384,
                640,
                false,
            )?
            .call_method1("sub", (&self.w["basicvsr.spynet.mean"],))?
            .call_method1("div", (&self.w["basicvsr.spynet.std"],))?;
        let mut pyr = vec![scale.clone()];
        for _ in 0..5 {
            scale = self.f.call_method1("avg_pool2d", (&scale, 2))?;
            pyr.push(scale.clone());
        }
        let mut mv = scale.call_method1("new_zeros", ((1, 2, 12, 20),))?;
        for (l, p) in pyr.iter().rev().enumerate() {
            let (h, w) = (12 << l, 20 << l);
            if l > 0 {
                mv = self.resize(&mv, h, w, true)?.call_method1("mul_", (2,))?;
            }
            let pair = p.call_method1("chunk", (2, 0))?;
            let warped = self.warp(&pair.get_item(1)?, &mv, h, w, true)?;
            let mut feat = self.cat(vec![&pair.get_item(0)?, &warped, &mv])?;
            for j in 0..5 {
                feat = self.conv(
                    &feat,
                    &format!("basicvsr.spynet.basic_module.{l}.basic_module.{j}.conv"),
                )?;
                if j < 4 {
                    feat = feat.call_method0("relu_")?;
                }
            }
            mv = mv.call_method1("add_", (&feat,))?;
        }
        let mv = self.resize(&mv, 360, 640, false)?;
        mv.call_method1("select", (1, 1))?
            .call_method1("mul_", (360. / 384.,))?;
        Ok(mv)
    }
    fn cat_batch(&self, a: &T<'p>, b: &T<'p>) -> PyResult<T<'p>> {
        self.torch.call_method1("cat", (vec![a, b], 0))
    }
    fn propagate(
        &self,
        x: &T<'p>,
        other: Option<&T<'p>>,
        hidden: &T<'p>,
        dir: &str,
    ) -> PyResult<T<'p>> {
        let h = if let Some(o) = other {
            self.warp(hidden, &self.flow(x, o)?, 360, 640, false)?
        } else {
            hidden.clone()
        };
        self.blocks(
            &self.cat(vec![x, &h])?,
            &format!("basicvsr.{dir}_resblocks"),
        )
    }
    fn reconstruct(&self, x: &T<'p>, b: &T<'p>, f: &T<'p>) -> PyResult<T<'p>> {
        let mut y = self.act(self.conv(&self.cat(vec![b, f])?, "basicvsr.fusion")?)?;
        for i in 1..=2 {
            let v = self.conv(&y, &format!("basicvsr.upsample{i}.upsample_conv"))?;
            y = self.act(self.f.call_method1("pixel_shuffle", (v, 2))?)?;
        }
        y = self.act(self.conv(&y, "basicvsr.conv_hr")?)?;
        let out = self
            .conv(&y, "basicvsr.conv_last")?
            .call_method1("add_", (self.resize(x, 1440, 2560, false)?,))?;
        let kw = PyDict::new(self.torch.py());
        kw.set_item("antialias", true)?;
        let y = self.f.call_method(
            "interpolate",
            (
                out.call_method0("float")?,
                (1080, 1920),
                self.torch.py().None(),
                "bicubic",
                false,
            ),
            Some(&kw),
        )?;
        y.call_method1("clamp_", (0., 1.))?
            .call_method1("mul_", (255,))?
            .call_method0("round_")?
            .call_method0("byte")?
            .call_method1("permute", (0, 2, 3, 1))?
            .call_method0("contiguous")
    }
}
fn run(py: Python<'_>) -> PyResult<()> {
    let args: Vec<_> = std::env::args().collect();
    if args.len() < 4 {
        panic!("arguments: checkpoint.pth input.rgb output.rgb [max frames] [chunk size]");
    }
    let t = py.import("torch")?.into_any();
    let f = py.import("torch.nn.functional")?.into_any();
    t.call_method1("set_grad_enabled", (false,))?;
    let cuda = t.getattr("cuda")?;
    println!(
        "{} on {}",
        t.getattr("__version__")?,
        cuda.call_method1("get_device_name", (0,))?
    );
    let kw = PyDict::new(py);
    kw.set_item("map_location", "cpu")?;
    kw.set_item("weights_only", true)?;
    let state = t
        .call_method("load", (&args[1],), Some(&kw))?
        .get_item("state_dict")?;
    let mut w = HashMap::new();
    for key in state.call_method0("keys")?.try_iter()? {
        let k = key?.extract::<String>()?;
        if let Some(s) = k.strip_prefix("generator_ema.") {
            let mut v = state.get_item(&k)?.call_method0("cuda")?;
            if !s.starts_with("basicvsr.spynet.") {
                v = v.call_method0("half")?;
            }
            if s.ends_with(".weight") {
                let opt = PyDict::new(py);
                opt.set_item("memory_format", t.getattr("channels_last")?)?;
                v = v.call_method("contiguous", (), Some(&opt))?;
            }
            w.insert(s.to_owned(), v);
        }
    }
    println!("{} EMA tensors", w.len());
    assert_eq!(w.len(), 320);
    let mut grids = HashMap::new();
    for (h, width) in (0..6).map(|l| (12 << l, 20 << l)).chain([(360, 640)]) {
        let x = t
            .call_method1("arange", (width,))?
            .call_method1("repeat", (h, 1))?;
        let y = t
            .call_method1("arange", (h,))?
            .call_method1("view", (-1, 1))?
            .call_method1("repeat", (1, width))?;
        grids.insert(
            (h, width),
            t.call_method1("stack", (vec![x, y], 2))?
                .call_method0("float")?
                .call_method0("cuda")?,
        );
    }
    let m = Model {
        torch: t,
        f,
        w,
        grids,
    };
    let buf = fs::read(&args[2])?;
    let frame = 640 * 360 * 3;
    assert_eq!(buf.len() % frame, 0);
    let count = (buf.len() / frame).min(
        args.get(4)
            .map(|s| s.parse().unwrap())
            .unwrap_or(usize::MAX),
    );
    let chunk: usize = args.get(5).map(|s| s.parse().unwrap()).unwrap_or(50);
    assert!(count > 0 && chunk > 0);
    let mut file = fs::File::create(&args[3])?;
    let ctypes = py.import("ctypes")?;
    let opts = PyDict::new(py);
    opts.set_item("dtype", m.torch.getattr("uint8")?)?;
    let start = Instant::now();
    for first in (0..count).step_by(chunk) {
        let end = (first + chunk).min(count);
        let left = first.saturating_sub(2);
        let right = (end + 2).min(count);
        let mut xs = vec![];
        for i in left..right {
            let data = PyByteArray::new(py, &buf[i * frame..(i + 1) * frame]);
            let x = m
                .torch
                .call_method("frombuffer", (data,), Some(&opts))?
                .call_method1("view", ((1, 360, 640, 3),))?
                .call_method1("permute", (0, 3, 1, 2))?
                .call_method0("cuda")?
                .call_method0("half")?
                .call_method1("div_", (255.,))?;
            let clean = m.conv(&m.blocks(&x, "image_cleaning.0")?, "image_cleaning.1")?;
            xs.push(x.call_method1("add_", (&clean,))?);
        }
        let zero = xs[0].call_method1("new_zeros", ((1, 64, 360, 640),))?;
        let mut back = Vec::new();
        let mut h = zero.clone();
        for i in (0..xs.len()).rev() {
            h = m.propagate(&xs[i], xs.get(i + 1), &h, "backward")?;
            back.push(h.clone());
        }
        let mut h = zero;
        for (i, x) in xs.iter().enumerate() {
            h = m.propagate(x, i.checked_sub(1).and_then(|j| xs.get(j)), &h, "forward")?;
            let b = back.pop().unwrap();
            if (first..end).contains(&(left + i)) {
                let out = m.reconstruct(x, &b, &h)?.call_method0("cpu")?;
                let bytes = ctypes.call_method1(
                    "string_at",
                    (out.call_method0("data_ptr")?, 1920 * 1080 * 3),
                )?;
                file.write_all(bytes.downcast::<PyBytes>()?.as_bytes())?;
            }
        }
        let sec = start.elapsed().as_secs_f64();
        println!(
            "{end}/{count} frames, {sec:.3}s, {:.3} fps, peak {:.0} MiB",
            end as f64 / sec,
            cuda.call_method0("max_memory_allocated")?
                .extract::<f64>()?
                / 1048576.
        );
    }
    Ok(())
}
fn main() {
    Python::with_gil(|py| {
        if let Err(e) = run(py) {
            e.print(py);
            std::process::exit(1)
        }
    });
}
