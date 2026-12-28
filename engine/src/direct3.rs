// A 7x7 convolution over current luma, with 27 motion-aligned temporal
// residuals, confidence and local contrast gain. Pack all 9 outputs in one floating-point texel.
use std::fmt::Write;
pub fn shader(reupload: bool, wide: bool) -> String {
    let (input_size, first, second) = if wide { (120, 160, 128) } else { (88, 112, 96) };
    let bytes: &[u8] = if wide {
        include_bytes!("../vendor/wide.bin")
    } else if reupload {
        include_bytes!("../vendor/reupload.bin")
    } else {
        include_bytes!("../vendor/facemotion.bin")
    };
    let weights = bytes
        .chunks_exact(4)
        .map(|v| f32::from_le_bytes(v.try_into().unwrap()))
        .collect::<Vec<_>>();
    assert_eq!(
        weights.len(),
        (input_size + 1) * first + (first + 1) * second + (second + 1) * 9
    );
    let mut s = String::from(
        r#"
 precision highp float;
 varying vec2 coord;
 uniform highp sampler2D t0,t1,t2,t3;
 uniform vec2 stepSize;
 float sampleY(sampler2D t,vec2 p){return dot(texture2D(t,p).rgb,vec3(.299,.587,.114));}
 float packRow(vec3 v){
   return dot(clamp(floor(v*896.+128.5),0.,255.),vec3(1.,256.,65536.));
 }
 void main(){
   vec2 at=(floor(coord/stepSize)+.5)*stepSize;
   float center=sampleY(t0,at);
   float f[88];
   for(int j=0;j<7;j++)for(int i=0;i<7;i++)
     f[7*j+i]=10.*(sampleY(t0,at+vec2(float(i-3),float(j-3))*stepSize)-center);
   vec2 origin=vec2(0.);
   float trackCode=0.;
   vec2 g[9]; float A=.04,B=0.,D=.04;
   for(int j=0;j<9;j++){

     g[j]=.5*vec2(f[17+4*(j/3)+j]-f[15+4*(j/3)+j],f[23+4*(j/3)+j]-f[9+4*(j/3)+j]);
     A+=g[j].x*g[j].x;B+=g[j].x*g[j].y;D+=g[j].y*g[j].y;
   }
   f[86]=(A-D)/(A+D);f[87]=2.*B/(A+D);
 "#,
    );
    // Each of the thirteen 3x3 candidates lies inside the same 7x7 footprint.
    // Emit constant indices so ANGLE can keep the samples in registers.
    for age in 1..=3 {
        let base = 49 + (age - 1) * 10;
        writeln!(
            s,
            "{{ float best=1000.; vec2 chosen=origin; float patchY[49];"
        )
        .unwrap();
        for p in 0..49 {
            let (x, y) = (p % 7 - 3, p / 7 - 3);
            writeln!(
                s,
                "patchY[{p}]=10.*(sampleY(t{age},at+(origin+vec2({x}.,{y}.))*stepSize)-center);"
            )
            .unwrap();
        }
        for (x, y) in [
            (0, 0),
            (-1, 0),
            (1, 0),
            (0, -1),
            (0, 1),
            (-1, -1),
            (1, -1),
            (-1, 1),
            (1, 1),
            (-2, 0),
            (2, 0),
            (0, -2),
            (0, 2),
        ] {
            s.push_str("{float cost=0.;float diff[9];\n");
            for p in 0..9 {
                let (i, j) = (p % 3, p / 3);
                let index = (j + 2 + y) * 7 + i + 2 + x;
                let reference = (j + 2) * 7 + i + 2;
                writeln!(
                    s,
                    "diff[{p}]=patchY[{index}]-f[{reference}];cost+=abs(diff[{p}]);"
                )
                .unwrap();
            }
            writeln!(s,"if(cost<best){{best=cost;chosen=origin+vec2({x}.,{y}.);for(int i=0;i<9;i++)f[{base}+i]=diff[i];}}}}").unwrap();
        }
        let conf = base + 9;
        let phase = 80 + 2 * (age - 1);
        writeln!(
            s,
            r#"
        vec2 rhs=vec2(0.);
        for(int j=0;j<9;j++)rhs-=g[j]*f[{base}+j];
        vec2 flow=clamp(mat2(D,-B,-B,A)*rhs/(A*D-B*B),-.65,.65);
        float aligned=0.;
        for(int j=0;j<9;j++){{
            f[{base}+j]+=dot(g[j],flow);
            aligned+=abs(f[{base}+j]);
        }}
        f[{conf}]=1./(1.+.35*aligned*aligned+.09*best*best);
        f[{phase}]=flow.x*f[{conf}]; f[{phase}+1]=flow.y*f[{conf}];
        for(int i=0;i<9;i++)f[{base}+i]*=f[{conf}];
        if({age}==1){{
            vec2 track=floor((chosen+flow)*3.+8.5);
            trackCode=track.x+17.*track.y+289.*floor(255.*f[{conf}]+.5);
        }}
        origin=chosen;}}"#
        )
        .unwrap();
    }
    s.push_str(
        r#"
   float gain=1./(.42+.11*(abs(f[17])+abs(f[23])+abs(f[25])+abs(f[31])));
   for(int i=0;i<79;i++)if(i!=58&&i!=68&&i!=78)f[i]*=gain;
   f[79]=gain-1.;
 "#,
    );
    if wide {
        s = s.replace("float f[88]", "float f[120]");
        let mut k = 88;
        for y in -4i32..=4 {
            for x in -4i32..=4 {
                if x.abs().max(y.abs()) == 4 {
                    writeln!(s,"f[{k}]=clamp(10.*gain*(sampleY(t0,at+vec2({x}.,{y}.)*stepSize)-center),-3.,3.);").unwrap();
                    k += 1;
                }
            }
        }
    }
    for j in 0..input_size / 4 {
        let k = 4 * j;
        writeln!(
            s,
            "vec4 a{j}=vec4(f[{k}],f[{}],f[{}],f[{}]);",
            k + 1,
            k + 2,
            k + 3
        )
        .unwrap();
    }
    tail(&mut s, &weights, input_size, first, second);
    s.push_str("gl_FragColor=vec4(packRow(.1*r0/gain),packRow(.1*r1/gain),packRow(.1*r2/gain),");
    s.push_str(if wide {
        "trackCode);}"
    } else {
        "(f[58]+f[68]+f[78])/3.);}"
    });
    s
}
pub fn tail(s: &mut String, weights: &[f32], input_size: usize, first: usize, second: usize) {
    let mut offset = 0;
    for (c, d, input, output) in [
        (input_size, first, "a", "b"),
        (first, second, "b", "h"),
        (second, 9, "h", "r"),
    ] {
        let width = if d == 9 { 3 } else { 4 };
        for row in (0..d).step_by(width) {
            let id = row / width;
            write!(s, "vec{width} {output}{id}=vec{width}(").unwrap();
            for i in 0..width {
                if i > 0 {
                    s.push(',')
                }
                write!(s, "{:.8}", weights[offset + c * d + row + i]).unwrap();
            }
            s.push(')');
            for j in 0..c / 4 {
                s.push_str(if width == 3 { "+(" } else { "+" });
                write!(s, "{input}{j}*mat4(").unwrap();
                for k in 0..16 {
                    if k > 0 {
                        s.push(',')
                    }
                    if k / 4 >= width {
                        s.push_str("0.");
                        continue;
                    }
                    write!(
                        s,
                        "{:.8}",
                        weights[offset + (row + k / 4) * c + j * 4 + k % 4]
                    )
                    .unwrap();
                }
                s.push_str(if width == 3 { ")).xyz" } else { ")" });
            }
            if width == 3 {
                s.push_str(";\n");
            } else {
                writeln!(s, ";{output}{id}=max({output}{id},.1*{output}{id});").unwrap();
            }
        }
        offset += (c + 1) * d;
    }
    assert_eq!(offset, weights.len());
}
#[test]
fn layout() {
    let code = shader(false, false);
    assert_ne!(code, shader(true, false));
    let wide = shader(true, true);
    assert!(wide.contains("f[119]=clamp") && wide.contains("vec4 h31") && !wide.contains("NaN"));
    assert!(code.contains("vec3 r2"));
    assert!(!code.contains("NaN"));
    assert_eq!(code.matches("vec2 flow=").count(), 3);
    assert_eq!(code.matches("if(cost<best)").count(), 39);
    for phase in [80, 82, 84] {
        assert!(code.contains(&format!("f[{phase}]=flow.x")));
    }
    assert!(code.contains("vec4 a21=vec4(f[84],f[85],f[86],f[87])"));
}
