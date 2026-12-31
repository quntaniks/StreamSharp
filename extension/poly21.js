// Polyphase 480p and 360p models. Pixel centers and phase indices
// must match tools/poly21.cu. VideoFrame keeps chroma separate during inference.
function attachPoly21(video,canvas,report,direct=false,adaptive=false,motion=null){
  const [w,h,bins]=direct?[640,360,45]:[854,480,1440]
  canvas.width=1920; canvas.height=1080
  const gl=canvas.getContext('webgl2',{alpha:false,antialias:false,depth:false,desynchronized:true,powerPreference:'high-performance',failIfMajorPerformanceCaveat:true})
  if(!gl)throw Error('WebGL 2 unavailable')
  const program=gl.createProgram()
  function shader(type,source){
    const s=gl.createShader(type)
    gl.shaderSource(s,source);gl.compileShader(s)
    if(!gl.getShaderParameter(s,gl.COMPILE_STATUS))throw Error(gl.getShaderInfoLog(s))
    gl.attachShader(program,s);gl.deleteShader(s)
  }
  shader(gl.VERTEX_SHADER,`#version 300 es
  void main(){
    gl_Position=vec4(gl_VertexID==1?3.:-1., gl_VertexID==2?3.:-1.,0.,1.);
  }`)
  shader(gl.FRAGMENT_SHADER,`#version 300 es
  precision highp float;
  precision highp int;
  uniform highp sampler2D Y,U,V,W;
  ${motion?'uniform highp sampler2D D,T;':''}
  uniform bool nv,hd,full;
  out vec4 color;
  float tap(ivec2 q){return texelFetch(Y,clamp(q,ivec2(0),ivec2(${w-1},${h-1})),0).r;}
  void main(){
    ivec2 p=ivec2(gl_FragCoord.xy);
    p.y=1079-p.y;
    ${direct?'ivec2 a=(p+2)/3-1;':'int u=(2*p.x+1)*854+1920,v=8*p.y+13; ivec2 a=ivec2(u/3840-1,v/18-1);'}
    float tl=tap(a),tr=tap(a+ivec2(1,0)),bl=tap(a+ivec2(0,1)),br=tap(a+ivec2(1,1));
    float h=round(255.*(tr+br-tl-bl)),t=round(255.*(bl+br-tl-tr));
    int c=abs(h)+abs(t)<14.?0:abs(h)>2.*abs(t)?1:abs(t)>2.*abs(h)?2:h*t>0.?3:4;
    int b=${direct?'(c*3+p.y%3)*3+p.x%3':'(c*9+p.y%9)*32+u%3840/120'};
    float y=0.;
    for(int j=0;j<6;j++){
      vec4 left=texelFetch(W,ivec2(2*j,b),0);
      vec2 right=texelFetch(W,ivec2(2*j+1,b),0).rg;
      ivec2 o=a+ivec2(-2,j-2);
      y+=dot(left,vec4(tap(o),tap(o+ivec2(1,0)),tap(o+ivec2(2,0)),tap(o+ivec2(3,0))));
      y+=dot(right,vec2(tap(o+ivec2(4,0)),tap(o+ivec2(5,0))));
    }
    ${motion?`
    ivec2 center=p/3;
    float correction=0.;
    for(int j=0;j<9;j++){
      ivec2 q=clamp(center+ivec2(j%3-1,j/3-1),ivec2(0),ivec2(639,359));
      vec4 aligned=(texelFetch(D,q,0)-vec4(128./255.))*.1;
      correction+=dot(aligned,texelFetch(T,ivec2(j,b),0));
    }
    vec4 curvature=vec4(
      tap(center-ivec2(1,0))+tap(center+ivec2(1,0)),
      tap(center-ivec2(0,1))+tap(center+ivec2(0,1)),
      tap(center-ivec2(1,1))+tap(center+ivec2(1,1)),
      tap(center-ivec2(-1,1))+tap(center+ivec2(-1,1)))-2.*tap(center);
    correction+=dot(curvature,texelFetch(T,ivec2(9,b),0));
    y+=clamp(correction,-12./255.,12./255.);`:''}
    vec2 pos=(vec2(p)+.5)/vec2(1920.,1080.);
    vec2 uv=(nv?texture(U,pos).rg:vec2(texture(U,pos).r,texture(V,pos).r))-128./255.;
    if(!full){y=(y-16./255.)*(255./219.);uv*=255./224.;}
    vec3 rgb=hd?vec3(1.5748*uv.y,-.187324*uv.x-.468124*uv.y,1.8556*uv.x):
                 vec3(1.402*uv.y,-.344136*uv.x-.714136*uv.y,1.772*uv.x);
    color=vec4(y+rgb,1.);
  }`)
  gl.linkProgram(program)
  if(!gl.getProgramParameter(program,gl.LINK_STATUS))throw Error(gl.getProgramInfoLog(program))
  gl.useProgram(program)
  gl.pixelStorei(gl.UNPACK_ALIGNMENT,1)
  const textures=[]
  function tex(name,unit,width,height,fmt){
    const t=gl.createTexture();textures.push(t)
    gl.activeTexture(gl.TEXTURE0+unit);gl.bindTexture(gl.TEXTURE_2D,t)
    gl.texStorage2D(gl.TEXTURE_2D,1,fmt,width,height)
    for(const k of [gl.TEXTURE_WRAP_S,gl.TEXTURE_WRAP_T])gl.texParameteri(gl.TEXTURE_2D,k,gl.CLAMP_TO_EDGE)
    for(const k of [gl.TEXTURE_MIN_FILTER,gl.TEXTURE_MAG_FILTER])gl.texParameteri(gl.TEXTURE_2D,k,unit===1||unit===2?gl.LINEAR:gl.NEAREST)
    if(name)gl.uniform1i(gl.getUniformLocation(program,name),unit)
  }
  tex('Y',0,w,h,gl.R8);tex('U',1,w/2,h/2,gl.R8);tex('V',2,w/2,h/2,gl.R8)
  tex(null,3,w/2,h/2,gl.RG8);tex('W',4,12,bins,gl.RGBA32F)
  const model=new Float32Array(Uint8Array.from(atob(direct?globalThis.poly22Weights:globalThis.poly21Weights),c=>c.charCodeAt(0)).buffer)
  if(model.length!==bins*36)throw Error('Invalid model')
  const packed=new Float32Array(bins*48)
  for(let i=0;i<model.length;i+=6)packed.set(model.subarray(i,i+6),i/6*8)
  gl.texSubImage2D(gl.TEXTURE_2D,0,0,0,12,bins,gl.RGBA,gl.FLOAT,packed)
  const soft=adaptive?new Float32Array(Uint8Array.from(atob(globalThis.soft23Weights),c=>c.charCodeAt(0)).buffer):null
  if(adaptive&&soft.length!==model.length)throw Error('Invalid soft model')
  let mix=-1
  // Match tools/adaptive23.rs. Use sparse scan lines, no GPU readback.
  function adapt(src,offset){
    let d=0,e=0
    for(let y=0;y<360;y+=4){
      const row=offset+y*640
      for(let i=row;i<=row+636;i+=2){
        const a=src[i]-2*src[i+1]+src[i+2],b=src[i+1]-2*src[i+2]+src[i+3]
        d+=a*a+b*b;e+=(a-b)*(a-b)
      }
    }
    const target=d<100000?0:Math.max(0,Math.min(.78,(1.46-Math.sqrt(2*e/d))/.33))
    const next=Math.abs(mix-target)>.32?target:mix*.78+target*.22
    if(next===mix)return
    mix=next
    for(let i=0;i<model.length;i+=6){
      for(let j=0;j<6;j++){
        const a=model[i+j]
        packed[i/6*8+j]=a+mix*(soft[i+j]-a)
      }
    }
    gl.activeTexture(gl.TEXTURE4)
    gl.texSubImage2D(gl.TEXTURE_2D,0,0,0,12,bins,gl.RGBA,gl.FLOAT,packed)
  }
  let history, temporal, blended, lastTime=-1
  if(motion){
    temporal=new Float32Array(Uint8Array.from(atob(globalThis.weights24),c=>c.charCodeAt(0)).buffer)
    if(temporal.length!==3600)throw Error('Invalid motion weights')
    blended=new Float32Array(1800)
    tex('D',5,640,360,gl.RGBA8)
    tex('T',6,10,45,gl.RGBA32F)
    history=motion.init()
  }
  function align(src,offset,time){
    if(lastTime>=0&&(time<lastTime||time-lastTime>0.15))motion.reset(history)
    lastTime=time
    const start=motion.input(history)
    new Uint8Array(motion.memory.buffer,start,640*360).set(src.subarray(offset,offset+640*360))
    const result=motion.step(history)
    gl.activeTexture(gl.TEXTURE5)
    gl.texSubImage2D(gl.TEXTURE_2D,0,0,0,640,360,gl.RGBA,gl.UNSIGNED_BYTE,
      new Uint8Array(motion.memory.buffer,result,640*360*4))
    for(let i=0;i<1800;i++){
      blended[i]=temporal[i]+(temporal[i+1800]-temporal[i])*(mix/.78)
    }
    gl.activeTexture(gl.TEXTURE6)
    gl.texSubImage2D(gl.TEXTURE_2D,0,0,0,10,45,gl.RGBA,gl.FLOAT,blended)
  }
  const uniforms=['nv','hd','full','U'].map(k=>gl.getUniformLocation(program,k))
  let stop=false,busy=false,callback,seq=0,total=0,counter=0,start=performance.now()
  const bytes=new Uint8Array(w*h*3/2)
  function upload(unit,w,h,off){
    gl.activeTexture(gl.TEXTURE0+unit)
    gl.texSubImage2D(gl.TEXTURE_2D,0,0,0,w,h,unit===3?gl.RG:gl.RED,gl.UNSIGNED_BYTE,bytes,off)
  }
  const status=(mode,fps=0)=>report({mode,fps,width:1920,height:1080})
  async function render(){
    if(stop||busy||video.seeking||video.readyState<2)return
    if(video.videoWidth!==w||video.videoHeight!==h){
      canvas.hidden=true;status(`Choose ${w} × ${h}`);return
    }
    const t=performance.now(),id=seq
    let frame
    busy=true
    try{
      frame=new VideoFrame(video)
      const nv=frame.format==='NV12'
      if(!nv&&frame.format!=='I420'){canvas.hidden=true;status('Unsupported '+frame.format);return}
      const layout=await frame.copyTo(bytes)
      if(stop||seq!==id||performance.now()-t>90)return
      const cs=frame.colorSpace
      if(adaptive)adapt(bytes,layout[0].offset)
      if(motion)align(bytes,layout[0].offset,frame.timestamp/1e6)
      upload(0,w,h,layout[0].offset)
      upload(nv?3:1,w/2,h/2,layout[1].offset)
      if(!nv)upload(2,w/2,h/2,layout[2].offset)
      gl.uniform1i(uniforms[0],+nv);gl.uniform1i(uniforms[1],+(cs.matrix==='bt709'))
      gl.uniform1i(uniforms[2],+!!cs.fullRange);gl.uniform1i(uniforms[3],nv?3:1)
      gl.drawArrays(gl.TRIANGLES,0,3)
      canvas.hidden=false;canvas.dataset.frames=String(++total)
      canvas.dataset.latency=String(Math.round(performance.now()-t))
      counter++
      const now=performance.now()
      if(now-start>=1000){status(motion?'Motion 3×':adaptive?'Adaptive 360p':`Polyphase ${h}p`,Math.round(1000*counter/(now-start)));counter=0;start=now}
    }catch{if(!stop)report({error:'Cannot read frame'})}
    finally{frame?.close();busy=false}
  }
  function next(){if(!stop){callback=video.requestVideoFrameCallback(next);render()}}
  function reset(){if(motion)motion.reset(history);lastTime=-1;mix=-1;seq++;canvas.hidden=true}
  const events={seeking:reset,seeked:render,resize:reset,emptied:reset}
  return {
    set(){if(callback==null){for(const [k,fn] of Object.entries(events))video.addEventListener(k,fn);next()}},
    destroy(){
      stop=true;reset();video.cancelVideoFrameCallback(callback)
      for(const [k,fn] of Object.entries(events))video.removeEventListener(k,fn)
      if(motion)motion.release(history)
      for(const t of textures)gl.deleteTexture(t)
      gl.deleteProgram(program)
    }
  }
}
