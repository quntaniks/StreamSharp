//! Runtime adapter for igv FSRCNNX 1.1 (see ../vendor). The fine-tuned shader is
//! stored alongside the original. Convert its mpv bindings to WebGL 2 at initialization.
use super::{G, JsValue, WebGlProgram, WebGlTexture};
use web_sys::WebGlFramebuffer;
const MODEL: &str = include_str!("../vendor/StreamSharp-0.6.glsl");
const INPUT: usize = 14;
// Four skip features, two sets of ping-pong targets, packed subpixels, 2x luma.
fn slot(name: &str) -> usize {
    match name {
        "FEATURE1" => 0,
        "FEATURE2" => 1,
        "FEATURE3" => 2,
        "FEATURE4" => 3,
        "MODEL21" | "RES1" => 4,
        "MODEL22" | "RES2" => 5,
        "MODEL23" | "RES3" => 6,
        "MODEL24" | "RES4" => 7,
        "MODEL1" => 8,
        "MODEL2" => 9,
        "MODEL3" => 10,
        "MODEL4" => 11,
        "SUBCONV1" => 12,
        "LUMA" => INPUT,
        "HISTORY" => 15,
        _ => unreachable!(),
    }
}
struct Layer {
    program: WebGlProgram,
    src: Vec<usize>,
    dst: usize,
}
pub struct Network {
    layers: Vec<Layer>,
    targets: Vec<WebGlTexture>,
    fb: WebGlFramebuffer,
    dims: (i32, i32),
}
fn translate(block: &str) -> (String, Vec<usize>, usize) {
    let mut shader =
        String::from("precision highp float; varying vec2 coord;uniform vec2 stepSize;\n");
    let mut src = vec![];
    let mut dst = 13;
    for line in block.lines() {
        if let Some(name) = line.trim().strip_prefix("//!SAVE ") {
            dst = slot(name);
        }
        if let Some(name) = line.trim().strip_prefix("//!BIND ") {
            let i = src.len();
            src.push(slot(name));
            shader.push_str(&format!("uniform highp sampler2D t{i};\n"));
            if name == "LUMA" {
                shader.push_str("float LUMA_texOff(vec2 p){return dot(texture2D(t0,coord+p*stepSize).rgb,vec3(0.299,0.587,0.114));}\n");
            } else if name == "HISTORY" {
                shader.push_str("uniform float historyGain; float HISTORY_texOff(vec2 p){float d=dot(texture2D(t1,coord+p*stepSize).rgb, vec3(0.299,0.587,0.114))-LUMA_texOff(p);return historyGain*d*4.0/(1.0+144.0*d*d);}\n");
            } else {
                shader.push_str(&format!(
                    "vec4 {name}_texOff(vec2 p){{return texture2D(t{i},coord+p*stepSize);}}\n"
                ));
            }
        }
    }
    if dst == 13 {
        shader.push_str("void main(){vec4 x=texture2D(t0,coord);vec2 f=fract(coord/stepSize);float y=mix(mix(x.r,x.g,step(.5,f.y)),mix(x.b,x.a,step(.5,f.y)),step(.5,f.x));gl_FragColor=vec4(y,y,y,1.);}");
    } else {
        let hook = &block[block.find("vec4 hook()").unwrap()..];
        shader.push_str(
            &hook
                .replace("mat4x4(", "mat4(")
                .replace("_texOff(0)", "_texOff(vec2(0.))"),
        );
        shader.push_str("\nvoid main(){gl_FragColor=hook();}");
    }
    (shader, src, dst)
}
fn compile(g: &G, frag: &str) -> Result<WebGlProgram, JsValue> {
    let p = g.create_program().ok_or("CNN program")?;
    for (kind, source) in [
        (
            G::VERTEX_SHADER,
            "attribute vec2 pos;varying vec2 coord;void main(){coord=pos*.5+.5;gl_Position=vec4(pos,0.,1.);}",
        ),
        (G::FRAGMENT_SHADER, frag),
    ] {
        let sh = g.create_shader(kind).ok_or("CNN shader")?;
        g.shader_source(&sh, source);
        g.compile_shader(&sh);
        if g.get_shader_parameter(&sh, G::COMPILE_STATUS).as_bool() != Some(true) {
            return Err(g.get_shader_info_log(&sh).unwrap_or_default().into());
        }
        g.attach_shader(&p, &sh);
        g.delete_shader(Some(&sh));
    }
    g.bind_attrib_location(&p, 0, "pos");
    g.link_program(&p);
    if g.get_program_parameter(&p, G::LINK_STATUS).as_bool() != Some(true) {
        return Err(g.get_program_info_log(&p).unwrap_or_default().into());
    }
    Ok(p)
}
impl Network {
    pub fn new(g: &G) -> Result<Self, JsValue> {
        if g.get_extension("EXT_color_buffer_float")?.is_none() {
            return Err("No float targets".into());
        }
        let mut layers = vec![];
        for block in MODEL.split("//!HOOK LUMA").skip(1) {
            let (code, src, dst) = translate(block);
            let program = compile(g, &code)?;
            g.use_program(Some(&program));
            for i in 0..src.len() {
                g.uniform1i(
                    g.get_uniform_location(&program, &format!("t{i}")).as_ref(),
                    i as i32,
                )
            }
            layers.push(Layer { program, src, dst });
        }
        let program = compile(g, &super::direct3::shader())?;
        g.use_program(Some(&program));
        g.uniform1i(g.get_uniform_location(&program, "t0").as_ref(), 0);
        g.uniform1i(g.get_uniform_location(&program, "t1").as_ref(), 1);
        layers.push(Layer {
            program,
            src: vec![INPUT, 15],
            dst: 14,
        });
        let targets = (0..15)
            .map(|_| g.create_texture().ok_or("CNN texture"))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self {
            layers,
            targets,
            fb: g.create_framebuffer().ok_or("CNN framebuffer")?,
            dims: (0, 0),
        })
    }
    pub fn run(
        &mut self,
        g: &G,
        input: &WebGlTexture,
        history: &WebGlTexture,
        strength: f32,
        w: i32,
        h: i32,
    ) -> Result<(), JsValue> {
        if self.dims != (w, h) {
            g.active_texture(G::TEXTURE0);
            for (i, t) in self.targets.iter().enumerate() {
                let (scale, format, kind, filter) = if i == 13 {
                    (2, 0x881A, 0x140B, G::LINEAR)
                } else {
                    (1, 0x881A, 0x140B, G::NEAREST)
                }; // RGBA16F / HALF_FLOAT
                g.bind_texture(G::TEXTURE_2D, Some(t));
                for (a, v) in [
                    (G::TEXTURE_WRAP_S, G::CLAMP_TO_EDGE),
                    (G::TEXTURE_WRAP_T, G::CLAMP_TO_EDGE),
                    (G::TEXTURE_MIN_FILTER, filter),
                    (G::TEXTURE_MAG_FILTER, filter),
                ] {
                    g.tex_parameteri(G::TEXTURE_2D, a, v as i32)
                }
                g.tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_opt_u8_array(
                    G::TEXTURE_2D,
                    0,
                    format,
                    w * scale,
                    h * if i == 14 { 3 } else { scale },
                    0,
                    G::RGBA,
                    kind,
                    None,
                )?;
            }
            self.dims = (w, h);
        }
        g.bind_framebuffer(G::FRAMEBUFFER, Some(&self.fb));
        for layer in &self.layers {
            if layer.dst == 14 && (w != 640 || h != 360) {
                continue;
            }
            let pp = &layer.program;
            g.use_program(Some(pp));
            for (unit, &slot) in layer.src.iter().enumerate() {
                g.active_texture(G::TEXTURE0 + unit as u32);
                g.bind_texture(
                    G::TEXTURE_2D,
                    Some(if slot == INPUT {
                        input
                    } else if slot == 15 {
                        history
                    } else {
                        &self.targets[slot]
                    }),
                );
            }
            g.framebuffer_texture_2d(
                G::FRAMEBUFFER,
                G::COLOR_ATTACHMENT0,
                G::TEXTURE_2D,
                Some(&self.targets[layer.dst]),
                0,
            );
            let scale = if layer.dst == 13 { 2 } else { 1 };
            g.viewport(0, 0, w * scale, h * if layer.dst == 14 { 3 } else { scale });
            g.uniform2f(
                g.get_uniform_location(pp, "stepSize").as_ref(),
                1. / w as f32,
                1. / h as f32,
            );
            if layer.dst < 4 {
                g.uniform1f(g.get_uniform_location(pp, "historyGain").as_ref(), strength);
            }
            g.draw_arrays(G::TRIANGLES, 0, 3);
        }
        g.bind_framebuffer(G::FRAMEBUFFER, None);
        g.active_texture(G::TEXTURE3);
        g.bind_texture(G::TEXTURE_2D, Some(&self.targets[14]));
        g.active_texture(G::TEXTURE2);
        g.bind_texture(G::TEXTURE_2D, Some(&self.targets[13]));
        if g.get_error() != G::NO_ERROR {
            return Err("CNN surface failed".into());
        }
        Ok(())
    }
}
#[test]
fn verify_bindings() {
    let mut ready = [false; 16];
    ready[INPUT] = true;
    ready[15] = true;
    let mut n = 0;
    for b in MODEL.split("//!HOOK LUMA").skip(1) {
        let (_, src, dst) = translate(b);
        assert!(!src.contains(&dst));
        assert!(src.iter().all(|i| ready[*i]));
        ready[dst] = true;
        n += 1;
    }
    assert_eq!(n, 34);
    assert!(ready[13])
}
