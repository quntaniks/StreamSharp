// A 5x5 convolution over current luma, with nine motion-aligned temporal
// residuals, confidence and exposure. Output packs a row of three subpixels.
use std::fmt::Write;
pub fn shader() -> String {
    let weights = include_bytes!("../vendor/direct3.bin")
        .chunks_exact(4)
        .map(|v| f32::from_le_bytes(v.try_into().unwrap()))
        .collect::<Vec<_>>();
    assert_eq!(weights.len(), 37 * 48 + 49 * 32 + 33 * 9);
    let mut s = String::from(
        r#"
 precision highp float;
 varying vec2 coord;
 uniform highp sampler2D t0,t1;
 uniform vec2 stepSize;
 float sampleY(sampler2D t,vec2 p){return dot(texture2D(t,p).rgb,vec3(.299,.587,.114));}
 void main(){
   vec2 at=(floor(coord/stepSize)+.5)*stepSize;
   float center=sampleY(t0,at);
   float f[36];
   for(int j=0;j<5;j++)for(int i=0;i<5;i++)
     f[5*j+i]=10.*(sampleY(t0,at+vec2(float(i-2),float(j-2))*stepSize)-center);
   float best=1000.;
   for(int k=0;k<9;k++){
     vec2 shift=vec2(0.);
     if(k==1)shift.x=-1.; if(k==2)shift.x=1.;
     if(k==3)shift.y=-1.; if(k==4)shift.y=1.;
     if(k>=5)shift=vec2(k==5||k==7?-1.:1.,k<7?-1.:1.);
     float cost=0.;float diff[9];
     for(int j=0;j<3;j++)for(int i=0;i<3;i++){
       vec2 loc=at+(shift+vec2(float(i-1),float(j-1)))*stepSize;
       float d=10.*(sampleY(t1,loc)-center)-f[5*(j+1)+i+1];
       diff[j*3+i]=d;cost+=abs(d);
     }
     if(cost<best){best=cost;for(int i=0;i<9;i++)f[25+i]=diff[i];}
   }
   f[34]=1./(1.+.55*best*best);
   for(int i=25;i<34;i++)f[i]*=f[34];
   f[35]=center-.5;
 "#,
    );
    for j in 0..9 {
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
    let mut offset = 0;
    for (c, d, input, output) in [(36, 48, "a", "b"), (48, 32, "b", "h"), (32, 9, "h", "r")] {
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
                write!(s, "+{input}{j}*mat4(").unwrap();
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
                s.push(')');
            }
            if width == 3 {
                // mat4 multiplication is vec4. Select its RGB components per term.
                let start = s.rfind("vec3 r").unwrap();
                let line = s.split_off(start);
                let mut parts = line.split('+');
                s.push_str(parts.next().unwrap());
                for t in parts {
                    write!(s, "+({t}).xyz").unwrap();
                }
                s.push_str(";\n");
            } else {
                writeln!(s, ";{output}{id}=max({output}{id},.1*{output}{id});").unwrap();
            }
        }
        offset += (c + 1) * d;
    }
    s.push_str("float row=mod(floor(gl_FragCoord.y),3.);gl_FragColor=vec4(.1*(row<1.?r0:row<2.?r1:r2),1.);}");
    s
}
#[test]
fn layout() {
    let code = shader();
    assert!(code.contains("vec3 r2"));
    assert!(!code.contains("NaN"));
}
