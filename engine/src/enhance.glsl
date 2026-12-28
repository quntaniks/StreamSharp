uniform highp sampler2D directFrame; uniform float directEnabled;
varying vec2 uv;
uniform sampler2D currentFrame;
uniform sampler2D previousFrame;
uniform vec2 stepSize;
uniform vec4 cfg; // strength, cleanup, split, history weight
uniform float neural,useCNN; uniform highp sampler2D detailFrame;
float luma(vec3 x){return dot(x,vec3(0.299,0.587,0.114));}
void consider(vec2 p,vec3 c,inout vec3 best,inout float error){
    vec3 v=texture2D(previousFrame,p).rgb;
    float score=length(v-c);
    if(score<error){best=v;error=score;}
}
// Catmull-Rom for fractional scaling of the reconstructed luma.
vec4 cubic(float t){
 float t2=t*t,t3=t*t2;
 return vec4(-t+2.*t2-t3,2.-5.*t2+3.*t3,t+4.*t2-3.*t3,-t2+t3)*.5;
}
float sampleFine(vec2 p){
 vec2 step2=stepSize*.5, f=fract(p/step2-.5);
 vec4 wx=cubic(f.x),wy=cubic(f.y);
 float value=0.,lo=1.,hi=0.;
 for(int j=0;j<4;j++) for(int i=0;i<4;i++){
  float tap=texture2D(detailFrame,p+(vec2(float(i),float(j))-1.-f)*step2).r;
  value+=wx[i]*wy[j]*tap;
  if(i>0 && i<3 && j>0 && j<3){lo=min(lo,tap);hi=max(hi,tap);}
 }
 return clamp(value,lo-.006,hi+.006);
}
// Recover small, local variations preferentially when the same structure
// persists across frames. Align on a cross of luma samples, not one pixel.
float oldY(vec2 p){return luma(texture2D(previousFrame,p).rgb);}
void matchPatch(vec2 p,vec2 x,vec2 y,float center,vec4 neighbors,
                inout float cost,inout float residual){
    float m=oldY(p);
    vec4 n=vec4(oldY(p-x),oldY(p+x),oldY(p-y),oldY(p+y));
    float err=abs(center-m)+dot(abs(n-neighbors),vec4(.25));
    if(err<cost){ cost=err; residual=m-dot(n,vec4(.25)); }
}
float microDetail(vec2 x,vec2 y,vec3 c,vec4 neighbors,float fine,float band){
    float base=luma(c);
    float residual=base-dot(neighbors,vec4(.25));
    float spread=max(max(neighbors.x,neighbors.y),max(neighbors.z,neighbors.w))
                -min(min(neighbors.x,neighbors.y),min(neighbors.z,neighbors.w));
    float mid=fine-dot(neighbors,vec4(.25));
    float cost=1.,prev=0.;
    if(cfg.w>0.){
        matchPatch(uv,x,y,base,neighbors,cost,prev);
        matchPatch(uv+x,x,y,base,neighbors,cost,prev);
        matchPatch(uv-x,x,y,base,neighbors,cost,prev);
        matchPatch(uv+y,x,y,base,neighbors,cost,prev);
        matchPatch(uv-y,x,y,base,neighbors,cost,prev);
    }
    float trust=(1.-smoothstep(.008,.05,cost))*(1.-smoothstep(.003,.018,abs(prev-residual)));
    float supported=mix(residual,prev,trust*.34);
    float quiet=1.-smoothstep(.04,.18,spread);
    float coherent=smoothstep(.0007,.005,abs(supported));
    float gentle=clamp(supported,-.013,.013)*coherent*quiet*(.20+.62*trust);
    float contour=clamp(mid,-.023,.023)*(1.-smoothstep(.033,.12,abs(mid)));
    float detail=quiet*(.58*gentle+.14*contour)+.16*clamp(band,-.009,.009)-.46*clamp(mid,-.035,.035)*smoothstep(.05,.16,spread);
    return cfg.x*clamp(detail,-.018,.018);
}
// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 Likely7 and Veyra contributors.
// Modified 2026-12-25 for StreamSharp. Adapted from Veyra-NRVideo
// shaders/ColorDetailApply.hlsl at 41c34fad845625b09c5c553c6abf6a50da7d90f3.
// WebGL SDR variant. Reconstructed luma, two ring radii, local protection.
float sceneLog(float y){ return log2(max(y,.015625))*2.2; }
float around(vec2 p){return sceneLog(texture2D(detailFrame,p).r);}
float ringMean(vec2 stepUV){
 vec2 x=vec2(stepUV.x,0.),y=vec2(0.,stepUV.y);
 return .125*(around(uv-x)+around(uv+x)+around(uv-y)+around(uv+y)
   +around(uv+x+y)+around(uv+x-y)+around(uv-x+y)+around(uv-x-y));
}
vec3 cinema(vec3 rgb,float fine){
 float lum=sceneLog(fine);
 float small=lum-ringMean(stepSize*.84);
 float broad=lum-ringMean(stepSize*3.2);
 float m=clamp((lum+8.)/9.,0.,1.);
 float midtone=clamp(1.-(2.*m-1.)*(2.*m-1.),0.,1.);
 float delta=.9*.47*clamp(small,-.18,.18)+.7*.31*clamp(broad,-.43,.43)*midtone;
 float protect=(1.-.74*smoothstep(.28,.95,abs(small)))*smoothstep(.025,.16,fine)*(1.-smoothstep(.75,1.,fine));
 float ratio=exp2(clamp(cfg.x*protect*delta,-.16,.16)/2.2);
 return clamp(rgb*ratio,0.,1.);
}
// Limit local contrast to supported structure. Soft chroma weighting is
// intentionally broad: it is not a face detector or an identity model.
float portraitDetail(vec3 c, vec2 dx, vec2 dy, float fine, float band){
    vec3 ax=texture2D(currentFrame,uv-2.*dx).rgb;
    vec3 bx=texture2D(currentFrame,uv+2.*dx).rgb;
    vec3 ay=texture2D(currentFrame,uv-2.*dy).rgb;
    vec3 by=texture2D(currentFrame,uv+2.*dy).rgb;
    float center=luma(c);
    vec4 nearY=vec4(luma(ax),luma(bx),luma(ay),luma(by));
    float rangeY=max(max(nearY.x,nearY.y),max(nearY.z,nearY.w))
                -min(min(nearY.x,nearY.y),min(nearY.z,nearY.w));
    float medium=fine-dot(nearY,vec4(.25));
    float warm=smoothstep(.005,.07,c.r-c.b)*(1.-smoothstep(.24,.48,c.r-c.b))
              *smoothstep(-.045,.008,c.r-c.g)*smoothstep(-.065,.01,c.g-c.b);
    float protect=smoothstep(.04,.17,center)*(1.-smoothstep(.79,.99,center));
    float edge=smoothstep(.012,.07,rangeY)*(1.-smoothstep(.18,.42,rangeY));
    float align=smoothstep(.0,.00014,medium*band);
    float recovery=.36*clamp(medium,-.045,.045)+.48*align*clamp(band,-.028,.028);
    float lowContrast=(1.-smoothstep(.05,.16,rangeY))*smoothstep(.003,.018,abs(medium));
    float lift=warm*(.31*clamp(medium,-.026,.026)*lowContrast+.007);
    return cfg.x*protect*clamp((.45+.65*warm)*edge*recovery+lift,-.025,.025);
}
// Optional synthetic finish for low-contrast warm midtones. A fixed seed
// prevents frame-to-frame sparkle. No facial features are generated.
uniform float textureStrength,sceneDetail,directOnly;
float grainSample(vec2 p){
    vec3 u=fract(vec3(p.xyx)*vec3(.1031,.1030,.0973));
    u+=dot(u,u.yzx+33.33);
    return fract((u.x+u.y)*u.z)-.5;
}
float grainBand(vec2 p){
    vec2 ip=floor(p), f=fract(p);
    f=f*f*(3.-2.*f);
    return mix(mix(grainSample(ip),grainSample(ip+vec2(1.,0.)),f.x),
        mix(grainSample(ip+vec2(0.,1.)),grainSample(ip+1.),f.x),f.y);
}
float warmFinish(vec3 color,float base,float edgeLevel,float fineDetail){
    float mask=smoothstep(.025,.105,color.r-color.b)*(1.-smoothstep(.32,.54,color.r-color.b));
    mask*=smoothstep(-.006,.055,color.r-color.g)*smoothstep(-.085,.005,color.g-color.b);
    mask*=smoothstep(.08,.25,base)*(1.-smoothstep(.72,.94,base))*(1.-smoothstep(.22,.85,edgeLevel));
    vec2 p=gl_FragCoord.xy+vec2(5.,-7.)*base;
    float fine=grainSample(floor(gl_FragCoord.xy));
    float mid=grainBand(p*.57);
    float low=grainBand(p*.22);
    float relief=clamp(fineDetail,-.014,.014)*.24;
    return textureStrength*mask*(relief+(.018*fine+.028*mid+.011*low));
}
// Read the four neighbors at output resolution from the packed 3x predictions.
float tileDelta(vec2 p,vec3 tile){
    vec2 phase=mod(floor(p*vec2(1920.,1080.)),3.);
    float code=phase.y<1.?tile.x:phase.y<2.?tile.y:tile.z;
    float divisor=phase.x<1.?1.:phase.x<2.?256.:65536.;
    float delta=(mod(floor(code/divisor),256.)-128.)/896.;
    return clamp(delta,-.135,.135);
}
float restoredY(vec2 p){
    p=clamp(p,stepSize/6.,1.-stepSize/6.);
    return clamp(luma(texture2D(currentFrame,p).rgb)+tileDelta(p,texture2D(directFrame,p).rgb),0.,1.);
}
// Reproject the prior neural prediction, rejecting disocclusions and unstable edges.
float trackedY(vec2 p,float value,vec2 x,vec2 y){
    float code=texture2D(directFrame,p).a;
    float trust=floor(code/289.)/255.;
    vec2 offset=vec2(mod(code,17.),mod(floor(code/17.),17.))-8.;
    vec2 q=clamp(p+offset*stepSize/3.,stepSize/6.,1.-stepSize/6.);
    float prior=oldY(q)+tileDelta(q,texture2D(detailFrame,q).rgb);
    float delta=prior-value;
    vec4 nearY=vec4(restoredY(p-x),restoredY(p+x),restoredY(p-y),restoredY(p+y));
    float low=min(min(nearY.x,nearY.y),min(nearY.z,nearY.w));
    float high=max(max(nearY.x,nearY.y),max(nearY.z,nearY.w));
    float valid=smoothstep(.25,.86,trust)*(1.-smoothstep(.009,.042,abs(delta)));
    float fused=mix(value,clamp(prior,min(value,low),max(value,high)),.29*valid);
    float detail=fused-dot(nearY,vec4(.25));
    float supported=smoothstep(.012,.06,high-low)*(1.-smoothstep(.08,.18,high-low));
    return fused+valid*supported*clamp(.18*detail,-.004,.004);
}
void main(){
    vec2 x=vec2(stepSize.x,0.), y=vec2(0.,stepSize.y);
    vec3 c=texture2D(currentFrame,uv).rgb;
    if(directOnly>.5){
        float prediction=restoredY(uv);
        if(directOnly>2.5){
            vec4 memory=texture2D(detailFrame,uv);
            vec2 phase=mod(floor(uv*vec2(1920.,1080.)),3.);
            float valid=all(equal(phase,vec2(1.)))?0.:min(1.,memory.g);
            float evidence=clamp(memory.r-luma(c),-.024,.024);
            float support=1.-smoothstep(.012,.05,abs(memory.r-prediction));
            prediction=mix(prediction,memory.b,.65)+.32*valid*support*evidence;
        }else if(directOnly>1.5)prediction=trackedY(uv,prediction,x/3.,y/3.);
        float residual=prediction-luma(c);
        gl_FragColor=vec4(uv.x<cfg.z?c:c+vec3(residual*min(1.,cfg.x*1.6)),1.);
        return;
    }
    vec3 a=texture2D(currentFrame,uv-x).rgb,b=texture2D(currentFrame,uv+x).rgb;
    vec3 d=texture2D(currentFrame,uv-y).rgb,e=texture2D(currentFrame,uv+y).rgb;
    vec3 mean=(a+b+d+e)*0.25;
    float edge=smoothstep(0.01,0.11,length(c-mean));
    vec3 result=mix(c,mean,cfg.y*(1.-edge)*0.8);
    if(neural>0.5){
        if(useCNN>0.5){
            vec2 dx=x*0.5,dy=y*0.5;
            float reconstructed=sampleFine(uv);
            vec4 ring=vec4(texture2D(detailFrame,uv+dx).r,texture2D(detailFrame,uv-dx).r,
                           texture2D(detailFrame,uv+dy).r,texture2D(detailFrame,uv-dy).r);
            float band=texture2D(detailFrame,uv).r-dot(ring,vec4(0.25));
            float gain=cfg.x*1.0*smoothstep(0.0015,0.012,abs(band));
            float base=luma(c);
            // Add low contrast structure with a tight cap to limit bright outlines.
            float structure=reconstructed-luma(mean);
            float local=cfg.x*0.16*clamp(structure,-0.052,0.052)*smoothstep(0.004,0.026,abs(structure))*(1.-smoothstep(0.08,0.22,abs(structure)));
            float restored=reconstructed+local+gain*clamp(band,-0.038,0.038);
            restored+=microDetail(x,y,c,vec4(luma(a),luma(b),luma(d),luma(e)),reconstructed,band);
            float diff=clamp(restored-base,-0.18,0.18);
            vec3 chroma=mean-c-vec3(luma(mean)-base);
            result=c+vec3(diff*min(1.,cfg.x*1.6))+chroma*cfg.y*0.20;
            result-=vec3((1.-edge)*cfg.y*band*0.5);
            result=cinema(result,reconstructed);
            result+=vec3(portraitDetail(c,x,y,reconstructed,band));
            if(directEnabled>.5){
                vec4 tile=texture2D(directFrame,uv); float yphase=mod(floor(uv.y*1080.),3.);
                float code=yphase<1.?tile.x:yphase<2.?tile.y:tile.z;
                vec3 row=(mod(floor(code/vec3(1.,256.,65536.)),256.)-128.)/896.;
                float col=mod(floor(gl_FragCoord.x),3.);
                float residual3=col<1.?row.x:col<2.?row.y:row.z;
                float detail3=clamp(residual3,-.135,.135);
                // Fuse full 3x predictions, not just their high frequencies.
                // Suppress disagreement at hard edges, keep weak aligned detail.
                float prevDetail=luma(result)-base;
                float support=1.-smoothstep(.012,.055,abs(prevDetail-detail3));
                float soft=1.-smoothstep(.015,.075,abs(detail3));
                float contour=smoothstep(.026,.10,abs(structure))*(1.-smoothstep(.11,.25,abs(structure)));
                float blend=.98-.05*support*soft-.14*contour*support;
                float native=detail3*min(1.,cfg.x*1.6);
                float subtle=clamp(detail3,-.012,.012)*smoothstep(.002,.007,abs(detail3));
                float textureGain=.48*support*soft*cfg.x*(.15+.85*tile.a);
                result+=vec3(blend*(native-prevDetail)+textureGain*subtle);
                if(sceneDetail>.5){
                    // Keep skin-toned midtones and featureless areas close to Clean.
                    float warm=smoothstep(.012,.075,c.r-c.g)*smoothstep(.018,.09,c.r-c.b);
                    float foliage=smoothstep(-.025,.055,c.g-c.r)*smoothstep(.01,.1,c.g-c.b);
                    vec3 broad=texture2D(currentFrame,uv+2.*(x+y)).rgb+
                        texture2D(currentFrame,uv+2.*(x-y)).rgb+
                        texture2D(currentFrame,uv-2.*(x+y)).rgb+
                        texture2D(currentFrame,uv-2.*(x-y)).rgb;
                    float nearBand=base-luma(mean);
                    float wideBand=base-.25*luma(broad);
                    float strength=cfg.x*(1.-warm)*mix(.62,1.,foliage)*mix(.65,1.,tile.a);
                    float signal=smoothstep(.003,.021,abs(nearBand)+.4*abs(wideBand));
                    float limit=1.-smoothstep(.095,.25,abs(nearBand));
                    float correction=.52*nearBand+.16*wideBand+.28*detail3;
                    result+=vec3(strength*signal*limit*clamp(correction,-.046,.046));
                }
                if(rcasStrength>0.){
                    vec4 taps=vec4(restoredY(uv-x/3.),restoredY(uv+x/3.),
                                   restoredY(uv-y/3.),restoredY(uv+y/3.));
                    result+=vec3(rcasDelta(clamp(base+detail3,0.,1.),taps,tile.a)*min(1.,cfg.x*1.6));
                }
                if(textureStrength>0.){
                    float accent=clamp(band,-.024,.024)*contour*support*cfg.x;
                    result+=vec3(warmFinish(c,base,edge,detail3)+textureStrength*accent*.7);
                }
            }
        }else{
        vec4 v=vec4(luma(a),luma(b),luma(d),luma(e))-luma(c);
        result+=vec3(clamp(residual(v),-0.105,0.105)*cfg.x*edge);
        } if(cfg.w>0. && useCNN<0.5){
            vec3 best=texture2D(previousFrame,uv).rgb;
            float error=length(best-c);
            consider(uv-x,c,best,error);consider(uv+x,c,best,error);
            consider(uv-y,c,best,error);consider(uv+y,c,best,error);
            vec3 low=min(c,min(min(a,b),min(d,e)));
            vec3 high=max(c,max(max(a,b),max(d,e)));
            result+=(clamp(best,low,high)-c)*cfg.w*(1.-smoothstep(0.02,0.12,error));
        }
    }else{
        result+=clamp(c-mean,vec3(-0.09),vec3(0.09))*cfg.x*edge;
    }
    gl_FragColor=vec4(uv.x<cfg.z?c:result,1.);
}
