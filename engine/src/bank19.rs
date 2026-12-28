use std::fmt::Write;
const HEADER: &str = "precision highp float;varying vec2 coord;uniform vec2 stepSize;uniform highp sampler2D t0,t1,t2,t3,t4,t5;float y(vec3 c){return dot(c,vec3(.299,.587,.114));}\n";
pub fn layers() -> Vec<String> {
    let w = include_bytes!("../vendor/bank19.bin")
        .chunks_exact(4)
        .map(|b| f32::from_le_bytes(b.try_into().unwrap()))
        .collect::<Vec<_>>();
    assert_eq!(w.len(), 624 + 217 * 96 + 97 * 48 + 49 * 9);
    let mut result = vec![];
    for g in 0..6 {
        let v = |j: usize| {
            (0..4)
                .map(|i| {
                    format!(
                        "{:.9}",
                        w[if j == 25 {
                            600 + 4 * g + i
                        } else {
                            25 * (4 * g + i) + j
                        }]
                    )
                })
                .collect::<Vec<_>>()
                .join(",")
        };
        let mut s = format!(
            "{HEADER}void main(){{float c=y(texture2D(t0,coord).rgb);vec4 a=vec4({});",
            v(25)
        );
        for k in 0..25i32 {
            let (x, t) = (k % 5 - 2, k / 5 - 2);
            writeln!(
                s,
                "a+=10.*(y(texture2D(t0,coord+stepSize*vec2({x}.,{t}.)).rgb)-c)*vec4({});",
                v(k as usize)
            )
            .unwrap();
        }
        s.push_str("gl_FragColor=max(a,.1*a);}");
        result.push(s);
    }
    let mut s = format!(
        "{HEADER}float packRow(vec3 r){{return dot(clamp(floor(r*89.6+128.5),0.,255.),vec3(1.,256.,65536.));}} void main(){{"
    );
    for j in 0..54i32 {
        let (id, x, t) = (j % 6, (j / 6) % 3 - 1, j / 18 - 1);
        writeln!(
            s,
            "vec4 a{j}=texture2D(t{id},coord+stepSize*vec2({x}.,{t}.));"
        )
        .unwrap();
    }
    super::direct3::tail(&mut s, &w[624..], 216, 96, 48);
    s.push_str("gl_FragColor=vec4(packRow(r0),packRow(r1),packRow(r2),1.);}");
    result.push(s);
    result.push(format!("{HEADER}{}", include_str!("motion19.glsl")));
    result.push(format!("{HEADER}{}", include_str!("memory19.glsl")));
    result
}
#[test]
fn layout() {
    let s = layers();
    assert_eq!(s.len(), 9);
    assert!(s[6].contains("vec4 a53="));
    assert!(s.iter().all(|x| !x.contains("NaN")));
}
