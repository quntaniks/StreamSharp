// Generate the bundled demo with rustc -O tools/sample.rs, then run in the workspace root.
use std::{io::Write,process::{Command,Stdio}};
fn mix(a:[f32;3], b:[f32;3], t:f32)->[f32;3]{
 std::array::from_fn(|i|a[i]+(b[i]-a[i])*t.clamp(0.,1.))
}
fn ridge(x:f32,k:f32)->f32{
 (x*11.+k).sin()*32.+(x*23.+k).cos()*16.+(x*47.+k).sin()*8.+(x*129.).cos()*3.+(x*312.).sin()*1.8
}
fn main(){
 let mut job=Command::new("ffmpeg").args(["-v","error","-y","-f","rawvideo","-pix_fmt","rgb24","-s","640x360","-r","24","-i","-","-c:v","libx264","-crf","20","-pix_fmt","yuv420p","-movflags","+faststart","ui/lake.mp4"]).stdin(Stdio::piped()).spawn().unwrap();
 let mut pipe=job.stdin.take().unwrap();
 for t in 0..192 {
 let phase=t as f32*std::f32::consts::TAU/192.;
 let mut image=Vec::with_capacity(640*360*3);
 for y in 0..360 {for x in 0..640{
 let u=x as f32;let v=y as f32;
 let water=v>235.;
 let waves=(v*3.3+phase*2.+(u*0.04+phase).sin()).sin()+(v*1.41+phase*3.-u*0.021).cos();
 let h=if water{470.-v+waves*(v-230.)*0.091}else{v};
 let a=u/640.+phase.sin()*0.008;
 let d=((u-385.).powi(2)+(h-137.).powi(2)).sqrt();
 let mut c=mix([42.,40.,92.],[243.,105.,111.],h/145.);
 c=mix(c,[255.,183.,112.],(h-96.)/100.);
 c=mix(c,[255.,212.,128.],(1.-d/129.).max(0.).powi(2));
 if d<44. {c=[255.,238.,183.]}
 for i in 0..4 {
 let n=i as f32;
 let peak=166.+n*25.+ridge(a+0.06*n+n*0.004*phase.sin(),n*8.)*0.67-((a-0.57).abs()*2.).powi(2)*76.;
 if h>peak {c=mix([[173.,80.,117.],[112.,60.,110.],[62.,46.,93.],[28.,35.,69.]][i],[239.,133.,124.],(h-peak)/240.)}
 }
 if water{c=mix(c,[37.,40.,89.],0.24+(v-235.)*0.003);
 let shimmer=(waves*0.5+0.5).clamp(0.,1.)*(1.-(u-385.).abs()/(26.+(v-230.)*0.62)).max(0.);
 c=mix(c,[255.,191.,121.],shimmer);}
 for side in [0.,640.]{
 let dist=(u-side).abs();
 let base=209.+dist*0.65+ridge(a,7.)*0.21;
 let tree=(u/11.).floor();
 let height=(1.2+(tree*81.).sin())*31.*(1.-dist/197.).max(0.);
 let needle=(1.-((u%11.)-5.).abs()/6.).max(0.);
 if v>base-height*needle || v>327.+ridge(a,2.)*0.37+dist*0.17 {c=[13.,21.,43.]}
 }
 for i in 0..5 {
 let bx=192.+i as f32*22.+phase.sin()*24.;
 let by=99.-i as f32*5.+(phase+i as f32).sin()*6.;
 if (u-bx).abs()<6. && (v-by+(u-bx).abs()*(0.36+0.25*(phase*4.+i as f32).sin())).abs()<0.86{c=[40.,31.,67.]}
 }
 image.extend(c.map(|v|v as u8));
 }}
 pipe.write_all(&image).unwrap();
 }
 drop(pipe);assert!(job.wait().unwrap().success());
}
