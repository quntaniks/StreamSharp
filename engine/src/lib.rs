mod bank19;
mod direct3;
mod network;
use wasm_bindgen::{Clamped, prelude::*};
use web_sys::{
    CanvasRenderingContext2d as Cpu, HtmlCanvasElement as Canvas, HtmlVideoElement as Video,
    ImageData, WebGlProgram, WebGlRenderingContext as G, WebGlTexture,
};

fn size(w: u32, h: u32, limit: u32) -> (u32, u32) {
    if ((w as f64 / h.max(1) as f64) - 16. / 9.).abs() < 0.002 {
        return ((limit as f64 * 16. / 9.).round() as u32, limit);
    }
    let k = (limit as f64 / h.max(1) as f64).min((limit as f64 * 16. / 9.) / w.max(1) as f64);
    (
        ((w as f64 * k).round() as u32).max(1),
        ((h as f64 * k).round() as u32).max(1),
    )
}
fn history_allowed(delta: f64) -> bool {
    delta > 0. && delta < 0.125
}

fn history_slot(current: usize, valid: usize, age: usize) -> usize {
    (current + 4 - age.min(valid).min(3)) % 4
}
#[test]
fn ring_wraps_without_reading_stale_frames() {
    for i in 0..4 {
        assert_eq!(history_slot(i, 0, 3), i);
        assert_eq!(history_slot(i, 1, 3), (i + 3) % 4);
        assert_eq!(history_slot(i, 3, 3), (i + 1) % 4);
    }
}
struct Gpu {
    gl: G,
    program: WebGlProgram,
    textures: [WebGlTexture; 4],
    idx: usize,
    net: Option<network::Network>,
    tried: bool,
    use_direct: bool,
    wide: bool,
    compact: u8,
    texture_strength: f32,
    scene_detail: bool,
    rcas_strength: f32,
    active: bool,
}
impl Gpu {
    fn new(gl: G) -> Result<Self, JsValue> {
        let p = gl.create_program().ok_or("Program unavailable")?;
        let frag = format!(
            "precision highp float;\n{}\n{}",
            include_str!("model.glsl"),
            concat!(
                include_str!("rcas.glsl"),
                "\n",
                include_str!("enhance.glsl")
            )
        );
        for (kind, src) in [
            (
                G::VERTEX_SHADER,
                "attribute vec2 pos;varying vec2 uv;void main(){uv=vec2(pos.x,-pos.y)*0.5+0.5;gl_Position=vec4(pos,0.,1.);}",
            ),
            (G::FRAGMENT_SHADER, frag.as_str()),
        ] {
            let sh = gl.create_shader(kind).ok_or("Shader unavailable")?;
            gl.shader_source(&sh, src);
            gl.compile_shader(&sh);
            if gl.get_shader_parameter(&sh, G::COMPILE_STATUS).as_bool() != Some(true) {
                return Err(gl.get_shader_info_log(&sh).unwrap_or_default().into());
            }
            gl.attach_shader(&p, &sh);
            gl.delete_shader(Some(&sh));
        }
        gl.bind_attrib_location(&p, 0, "pos");
        gl.link_program(&p);
        if gl.get_program_parameter(&p, G::LINK_STATUS).as_bool() != Some(true) {
            return Err(gl.get_program_info_log(&p).unwrap_or_default().into());
        }
        gl.use_program(Some(&p));
        let buf = gl.create_buffer().ok_or("Buffer unavailable")?;
        gl.bind_buffer(G::ARRAY_BUFFER, Some(&buf));
        let data = js_sys::Float32Array::from(&[-1f32, -1., 3., -1., -1., 3.][..]);
        gl.buffer_data_with_array_buffer_view(G::ARRAY_BUFFER, &data, G::STATIC_DRAW);
        let a = gl.get_attrib_location(&p, "pos") as u32;
        gl.enable_vertex_attrib_array(a);
        gl.vertex_attrib_pointer_with_i32(a, 2, G::FLOAT, false, 0, 0);
        let texture = || -> Result<WebGlTexture, JsValue> {
            let t = gl.create_texture().ok_or("Texture unavailable")?;
            gl.bind_texture(G::TEXTURE_2D, Some(&t));
            for (arg, val) in [
                (G::TEXTURE_WRAP_S, G::CLAMP_TO_EDGE),
                (G::TEXTURE_WRAP_T, G::CLAMP_TO_EDGE),
                (G::TEXTURE_MIN_FILTER, G::LINEAR),
                (G::TEXTURE_MAG_FILTER, G::LINEAR),
            ] {
                gl.tex_parameteri(G::TEXTURE_2D, arg, val as i32)
            }
            Ok(t)
        };
        let textures = [texture()?, texture()?, texture()?, texture()?];
        gl.uniform1i(gl.get_uniform_location(&p, "previousFrame").as_ref(), 1);
        Ok(Self {
            gl,
            program: p,
            textures,
            idx: 0,
            net: None,
            tried: false,
            use_direct: false,
            wide: false,
            compact: 0,
            texture_strength: 0.,
            scene_detail: false,
            rcas_strength: 0.,
            active: false,
        })
    }
    fn render(
        &mut self,
        v: &Video,
        c: &Canvas,
        params: [f32; 4],
        neural: bool,
        advance: bool,
        history: usize,
    ) -> Result<(), JsValue> {
        let g = &self.gl;
        if advance {
            self.idx = (self.idx + 1) % 4
        }
        g.active_texture(G::TEXTURE0);
        g.bind_texture(G::TEXTURE_2D, Some(&self.textures[self.idx]));
        g.tex_image_2d_with_u32_and_u32_and_video(
            G::TEXTURE_2D,
            0,
            G::RGBA as i32,
            G::RGBA,
            G::UNSIGNED_BYTE,
            v,
        )?;
        let eligible = neural && v.video_height() <= 720 && v.video_width() <= 1280;
        let direct = self.use_direct && v.video_width() == 640 && v.video_height() == 360;
        if eligible && self.net.as_ref().is_some_and(|n| n.direct_only != direct) {
            self.net = None;
            self.tried = false;
        }
        if eligible && !self.tried {
            self.tried = true;
            match network::Network::new(g, direct, self.wide, if direct { self.compact } else { 0 })
            {
                Ok(net) => self.net = Some(net),
                Err(e) => web_sys::console::warn_1(&e),
            }
        }
        self.active = false;
        if eligible && let Some(net) = &mut self.net {
            match net.run(
                g,
                &self.textures[self.idx],
                std::array::from_fn(|i| &self.textures[history_slot(self.idx, history, i + 1)]),
                params[1],
                v.video_width() as i32,
                v.video_height() as i32,
                advance,
                history > 0,
            ) {
                Ok(()) => self.active = true,
                Err(e) => {
                    web_sys::console::warn_1(&e);
                    self.net = None;
                }
            }
        }
        g.bind_framebuffer(G::FRAMEBUFFER, None);
        g.use_program(Some(&self.program));
        g.active_texture(G::TEXTURE0);
        g.bind_texture(G::TEXTURE_2D, Some(&self.textures[self.idx]));
        g.active_texture(G::TEXTURE1);
        g.bind_texture(
            G::TEXTURE_2D,
            Some(
                &self.textures[if params[3] > 0. || (self.wide && history > 0) {
                    history_slot(self.idx, history, 1)
                } else {
                    self.idx
                }],
            ),
        );
        let loc = |n| g.get_uniform_location(&self.program, n);
        g.uniform1f(
            loc("sceneDetail").as_ref(),
            if self.scene_detail { 1. } else { 0. },
        );
        g.uniform1f(
            loc("directOnly").as_ref(),
            if direct && self.active && self.compact == 2 && history > 0 {
                3.
            } else if direct && self.active && self.wide && history > 0 {
                2.
            } else if direct && self.active {
                1.
            } else {
                0.
            },
        );
        g.uniform1f(loc("rcasStrength").as_ref(), self.rcas_strength);
        g.uniform1f(loc("textureStrength").as_ref(), self.texture_strength);
        g.uniform1i(loc("directFrame").as_ref(), if self.active { 3 } else { 0 });
        g.uniform1f(
            loc("directEnabled").as_ref(),
            if self.active && v.video_width() == 640 && v.video_height() == 360 {
                1.
            } else {
                0.
            },
        );
        g.uniform1i(loc("detailFrame").as_ref(), if self.active { 2 } else { 0 });
        g.uniform1f(loc("useCNN").as_ref(), if self.active { 1. } else { 0. });
        g.uniform4fv_with_f32_array(loc("cfg").as_ref(), &params);
        g.uniform2f(
            loc("stepSize").as_ref(),
            1. / v.video_width() as f32,
            1. / v.video_height() as f32,
        );
        g.uniform1f(loc("neural").as_ref(), if neural { 1. } else { 0. });
        g.viewport(0, 0, c.width() as i32, c.height() as i32);
        g.draw_arrays(G::TRIANGLES, 0, 3);
        if g.is_context_lost() || g.get_error() != G::NO_ERROR {
            return Err("GPU unavailable".into());
        }
        Ok(())
    }
}

fn spatial(bytes: &mut [u8], w: usize, amount: f32, clean: f32, split: f32) {
    let copy = bytes.to_vec();
    let row = w * 4;
    for y in 1..bytes.len() / row - 1 {
        for x in ((split * w as f32) as usize).max(1)..w - 1 {
            for j in 0..3 {
                let i = y * row + x * 4 + j;
                let center = copy[i] as f32;
                let delta = center
                    - (copy[i - 4] as f32
                        + copy[i + 4] as f32
                        + copy[i - row] as f32
                        + copy[i + row] as f32)
                        * 0.25;
                bytes[i] = (center
                    + delta.clamp(-20., 20.) * if delta.abs() > 5. { amount } else { -clean })
                .round() as u8;
            }
        }
    }
}

#[wasm_bindgen]
pub struct Engine {
    gpu: Option<Gpu>,
    cpu: Option<Cpu>,
    canvas: Canvas,
    time: f64,
    history: usize,
    history_limit: usize,
    dims: (u32, u32),
}
#[wasm_bindgen]
impl Engine {
    #[wasm_bindgen(constructor)]
    pub fn new(canvas: Canvas, force_cpu: bool) -> Result<Engine, JsValue> {
        let opts = js_sys::Object::new();
        js_sys::Reflect::set(&opts, &"preserveDrawingBuffer".into(), &true.into())?;
        let gpu = if force_cpu {
            None
        } else {
            canvas
                .get_context_with_context_options("webgl2", &opts)?
                .or_else(|| {
                    canvas
                        .get_context_with_context_options("webgl", &opts)
                        .ok()
                        .flatten()
                })
                .map(|g| Gpu::new(g.unchecked_into()))
                .transpose()?
        };
        let cpu = if gpu.is_none() {
            Some(
                canvas
                    .get_context("2d")?
                    .ok_or("Canvas unavailable")?
                    .unchecked_into(),
            )
        } else {
            None
        };
        Ok(Engine {
            gpu,
            cpu,
            canvas,
            time: -1.,
            history_limit: 3,
            history: 0,
            dims: (0, 0),
        })
    }
    /// Prepare the requested path without waiting for a GPU link on supported drivers.
    pub fn prepare(&mut self, direct: bool) -> Result<bool, JsValue> {
        self.prepare_model(direct, false)
    }
    pub fn prepare_model(&mut self, direct: bool, wide: bool) -> Result<bool, JsValue> {
        self.prepare_path(direct, wide, 0)
    }
    pub fn prepare_bank(&mut self, enabled: bool) -> Result<bool, JsValue> {
        self.prepare_path(true, false, if enabled { 2 } else { 1 })
    }
    fn prepare_path(&mut self, direct: bool, wide: bool, compact: u8) -> Result<bool, JsValue> {
        let Some(g) = self.gpu.as_mut() else {
            return Ok(true);
        };
        if g.use_direct != direct || g.wide != wide || g.compact != compact {
            g.compact = compact;
            g.wide = wide;
            self.history = 0;
            self.time = -1.;
            g.use_direct = direct;
            g.tried = false;
            g.net = None;
        }
        if g.gl.is_context_lost() {
            return Err("GPU unavailable".into());
        }
        if !g.tried {
            g.tried = true;
            match network::Network::new(&g.gl, direct, wide, compact) {
                Ok(net) => g.net = Some(net),
                Err(e) => web_sys::console::warn_1(&e),
            }
        }
        if let Some(net) = g.net.as_mut() {
            match net.ready(&g.gl, false) {
                Ok(ready) => return Ok(ready),
                Err(e) => {
                    web_sys::console::warn_1(&e);
                    g.net = None;
                }
            }
        }
        // Preserve the spatial WebGL fallback if neural shaders are unavailable.
        Ok(true)
    }
    pub fn set_scene_detail(&mut self, enabled: bool) {
        if let Some(g) = &mut self.gpu {
            g.scene_detail = enabled;
        }
    }
    pub fn set_rcas(&mut self, level: f32) {
        if let Some(g) = &mut self.gpu {
            g.rcas_strength = level.clamp(0., 1.);
        }
    }
    pub fn set_texture(&mut self, level: f32) {
        if let Some(g) = &mut self.gpu {
            g.texture_strength = level.clamp(0., 1.);
        }
    }
    pub fn cnn(&self) -> bool {
        self.gpu.as_ref().is_some_and(|g| g.active)
    }
    pub fn cpu(&self) -> bool {
        self.cpu.is_some()
    }
    /// Cap the number of distinct past inputs for controlled comparisons.
    pub fn set_history_limit(&mut self, frames: usize) {
        self.history_limit = frames.min(3);
        self.reset();
    }
    pub fn reset(&mut self) {
        self.time = -1.;
        self.history = 0;
    }
    pub fn render(
        &mut self,
        v: &Video,
        time: f64,
        strength: f32,
        cleanup: f32,
        divider: f32,
        neural: bool,
    ) -> Result<(), JsValue> {
        let dims = (v.video_width(), v.video_height());
        if dims.0 == 0 || dims.1 == 0 || v.ready_state() < 2 {
            return Err("Waiting for video".into());
        }
        let c = &self.canvas;
        let (w, h) = size(dims.0, dims.1, if self.cpu() { 480 } else { 1080 });
        if c.width() != w || c.height() != h {
            c.set_width(w);
            c.set_height(h);
        }
        let a = strength.clamp(0., 100.) / 100.;
        let b = cleanup.clamp(0., 100.) / 100.;
        let s = divider.clamp(0., 100.) / 100.;
        let advance = time != self.time;
        if advance {
            self.history =
                if self.time >= 0. && dims == self.dims && history_allowed(time - self.time) {
                    (self.history + 1).min(self.history_limit)
                } else {
                    0
                };
        }
        if let Some(g) = self.gpu.as_mut() {
            g.render(
                v,
                c,
                [a, b, s, if self.history > 0 { b * 0.48 } else { 0. }],
                neural,
                advance,
                self.history,
            )?;
        } else if let Some(ctx) = self.cpu.as_ref() {
            ctx.draw_image_with_html_video_element_and_dw_and_dh(v, 0., 0., w as f64, h as f64)?;
            let mut data = ctx.get_image_data(0., 0., w as f64, h as f64)?.data().0;
            spatial(&mut data, w as usize, a, b, s);
            ctx.put_image_data(
                &ImageData::new_with_u8_clamped_array_and_sh(Clamped(&data), w, h)?,
                0.,
                0.,
            )?;
        }
        self.time = time;
        self.dims = dims;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn letterbox() {
        assert_eq!(size(854, 480, 1080), (1920, 1080));
        assert_eq!(size(640, 480, 1080), (1440, 1080));
        assert_eq!(size(1080, 1920, 1080), (608, 1080));
    }
    #[test]
    fn seek_resets() {
        assert!(!history_allowed(-1.));
        assert!(!history_allowed(0.5));
        assert!(history_allowed(1. / 24.));
    }
    #[test]
    fn compare() {
        let mut d = vec![100; 5 * 5 * 4];
        d[44] = 150;
        d[52] = 150;
        spatial(&mut d, 5, 1., 0., 0.5);
        assert_eq!(d[44], 150);
        assert_eq!(d[52], 170);
    }
}
mod controls;
