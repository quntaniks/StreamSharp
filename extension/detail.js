// Motion must follow the current decoded picture, even when a restoration
// finishes between video callbacks. All flow coordinates are in 360p pixels.
globalThis.detailSurface = canvas => {
  const gl=canvas.getContext('webgl2',{alpha:false,antialias:false,depth:false,powerPreference:'high-performance',failIfMajorPerformanceCaveat:true})
  if(!gl)throw Error('WebGL 2 unavailable')
  const vertex=`#version 300 es
    out vec2 uv;
    void main(){
      vec2 p=vec2((gl_VertexID<<1)&2,gl_VertexID&2);
      uv=p;gl_Position=vec4(2.*p-1.,0.,1.);
    }`
  const programs=[],textures=[],buffers=[]
  function program(source,units){
    const p=gl.createProgram()
    programs.push(p)
    for(const [kind,code] of [[gl.VERTEX_SHADER,vertex],[gl.FRAGMENT_SHADER,'#version 300 es\n'+source]]){
      const s=gl.createShader(kind)
      gl.shaderSource(s,code)
      gl.compileShader(s)
      if(!gl.getShaderParameter(s,gl.COMPILE_STATUS))throw Error(gl.getShaderInfoLog(s))
      gl.attachShader(p,s)
      gl.deleteShader(s)
    }
    gl.linkProgram(p)
    if(!gl.getProgramParameter(p,gl.LINK_STATUS))throw Error(gl.getProgramInfoLog(p))
    gl.useProgram(p)
    for(const [name,unit] of Object.entries(units))gl.uniform1i(gl.getUniformLocation(p,name),unit)
    return p
  }
  function texture(i,w,h,format=gl.RGBA8){
    const tex=gl.createTexture()
    textures.push(tex)
    gl.activeTexture(gl.TEXTURE0+i)
    gl.bindTexture(gl.TEXTURE_2D,tex)
    gl.texStorage2D(gl.TEXTURE_2D,1,format,w,h)
    for(const key of [gl.TEXTURE_MIN_FILTER,gl.TEXTURE_MAG_FILTER])gl.texParameteri(gl.TEXTURE_2D,key,gl.LINEAR)
    for(const key of [gl.TEXTURE_WRAP_S,gl.TEXTURE_WRAP_T])gl.texParameteri(gl.TEXTURE_2D,key,gl.CLAMP_TO_EDGE)
    return data=>{
      gl.activeTexture(gl.TEXTURE0+i)
      gl.texSubImage2D(gl.TEXTURE_2D,0,0,0,w,h,format===gl.R8?gl.RED:gl.RGBA,gl.UNSIGNED_BYTE,data)
    }
  }
  const source=texture(0,640,360),seed=texture(1,320,180),key=texture(2,1920,1080,gl.R8),reference=texture(3,640,360)
  const half=!!gl.getExtension('EXT_color_buffer_float')
  for(const [unit,w,h] of [[4,160,90],[5,320,180]]){
    texture(unit,w,h,half?gl.RGBA16F:gl.RGBA8)
    const fb=gl.createFramebuffer()
    buffers.push(fb)
    gl.bindFramebuffer(gl.FRAMEBUFFER,fb)
    gl.framebufferTexture2D(gl.FRAMEBUFFER,gl.COLOR_ATTACHMENT0,gl.TEXTURE_2D,textures[unit],0)
    if(gl.checkFramebufferStatus(gl.FRAMEBUFFER)!==gl.FRAMEBUFFER_COMPLETE)throw Error('Flow target unavailable')
  }
  const common=`
    precision highp float;
    precision highp sampler2D;
    in vec2 uv;
    uniform sampler2D sourceFrame,field,reference;
    const vec2 size=vec2(640.,360.);
    out vec4 color;
    float y(sampler2D img,vec2 u){
      return dot(texture(img,u).rgb,vec3(.2126,.7152,.0722));
    }
  `
  const coarse=program(common+`
    uniform float unit;
    float cost(vec2 d){
      float total=0.;
      for(int j=-1;j<=1;j++)for(int i=-1;i<=1;i++){
        vec2 p=uv+vec2(i,j)*2.5/size;
        total+=min(.18,abs(y(sourceFrame,p)-y(reference,p+d/size)));
      }
      return total;
    }
    void main(){
      vec2 init=(texture(field,uv).rg*255.-128.)*unit;
      vec2 best=init;
      float err=cost(best);
      // Static fallback also recovers when a moving foreground uncovers a wall.
      if(cost(vec2(0.))<=err+.002){best=vec2(0.);err=cost(best);}
      for(int pass=0;pass<3;pass++){
        vec2 center=best;
        float radius=pass==0?4.:pass==1?2.:1.;
        for(int j=-1;j<=1;j++)for(int i=-1;i<=1;i++){
          if(i==0&&j==0)continue;
          vec2 d=center+vec2(i,j)*radius;
          float e=cost(d)+.008*radius;
          if(e<err){best=d;err=e;}
        }
      }
      color=vec4((best+32.)/64.,0.,1.);
    }`,{sourceFrame:0,field:1,reference:3})
  const refine=program(common+`
    void main(){
      // Smooth inconsistent vectors at motion boundaries. Repetitive edges
      // and closing eyelids can otherwise pick competing local matches.
      vec2 center=texture(field,uv).xy*64.-32.;
      vec2 sum=vec2(0.);
      float confidence=0.;
      for(int j=-1;j<=1;j++)for(int i=-1;i<=1;i++){
        vec2 v=texture(field,uv+vec2(i,j)*3./size).xy*64.-32.;
        vec2 diff=v-center;
        float w=1./(1.+dot(diff,diff)*.25);
        sum+=v*w;
        confidence+=w;
      }
      vec2 d=sum/confidence;
      for(int pass=0;pass<2;pass++){
        float xx=.002,yy=.002,xy=0.;
        vec2 b=vec2(0.);
        for(int j=-1;j<=1;j++)for(int i=-1;i<=1;i++){
          vec2 p=uv+vec2(i,j)*1.55/size;
          vec2 q=p+d/size;
          vec2 dx=vec2(1./640.,0.),dy=vec2(0.,1./360.);
          vec2 g=.5*vec2(y(reference,q+dx)-y(reference,q-dx),y(reference,q+dy)-y(reference,q-dy));
          float diff=y(sourceFrame,p)-y(reference,q);
          xx+=g.x*g.x;yy+=g.y*g.y;xy+=g.x*g.y;b+=g*diff;
        }
        vec2 shift=mat2(yy,-xy,-xy,xx)*b/(xx*yy-xy*xy);
        d+=clamp(shift,vec2(-1.),vec2(1.));
      }
      float err=0.;
      for(int j=-1;j<=1;j++)for(int i=-1;i<=1;i++){
        vec2 p=uv+vec2(i,j)*1.6/size;
        err+=abs(y(sourceFrame,p)-y(reference,p+d/size));
      }
      err*=219./99.;
      float keep=smoothstep(2.,7.,confidence)/(1.+err*err*max(1.,err));
      color=vec4((d+32.)/64.,keep,1.);
    }`,{sourceFrame:0,field:4,reference:3})
  const final=program(common+`
    uniform sampler2D detail;
    uniform float useKey, split;
    void main(){
      vec2 coord=vec2(uv.x,1.-uv.y);
      vec2 p=coord*size-.5;
      vec2 f=fract(p), base=floor(p)+.5, q=f*f;
      vec2 a=-.5*f+q-.5*f*q, d=.5*q*(f-1.);
      vec2 b=1.-2.5*q+1.5*q*f, c=1.-a-b-d;
      vec2 mid=base+c/(b+c);
      vec3 xs=vec3(base.x-1.,mid.x,base.x+2.)/size.x;
      vec3 ys=vec3(base.y-1.,mid.y,base.y+2.)/size.y;
      vec3 wx=vec3(a.x,b.x+c.x,d.x),wy=vec3(a.y,b.y+c.y,d.y);
      vec3 rgb=vec3(0.);
      for(int i=0;i<3;i++)for(int j=0;j<3;j++)
        rgb+=texture(sourceFrame,vec2(xs[i],ys[j])).rgb*wx[i]*wy[j];

      // Compare the same decoded frame at the same scale on both sides.
      if(coord.x<split){color=vec4(rgb,1.);return;}
      vec3 mv=texture(field,coord).rgb;
      vec2 u=coord+(mv.rg*64.-32.)/size;
      float r=(texture(detail,u).r*255.-128.)/1.9;
      float gate=step(0.,min(u.x,u.y))*step(max(u.x,u.y),1.);
      float fine=dot(rgb-texture(sourceFrame,coord).rgb,vec3(.2126,.7152,.0722));
      float amount=useKey*gate*mv.b;
      // When motion estimates disagree, retain the current frame's own edges.
      color=vec4(rgb+amount*r/219.+(1.-amount)*clamp(fine*.35,-.018,.018),1.);
    }`,{sourceFrame:0,field:5,detail:2})
  const scale=gl.getUniformLocation(coarse,'unit'),enable=gl.getUniformLocation(final,'useKey')
  const divider=gl.getUniformLocation(final,'split')
  let step=0
  function begin(p,fb,w,h){
    gl.bindFramebuffer(gl.FRAMEBUFFER,fb)
    gl.viewport(0,0,w,h)
    gl.useProgram(p)
  }
  return {
    clear(){step=0},
    update(data,anchor){
      if(data.byteLength===9){step=0;return}
      if(anchor){
        key(new Uint8Array(data,230409))
        reference(anchor)
      }
      seed(new Uint8Array(data,9,230400))
      step=new Uint8Array(data,8,1)[0]/16
    },
    draw(image,split=0){
      if(gl.isContextLost())throw Error('GPU context lost')
      source(image)
      if(step){
        begin(coarse,buffers[0],160,90)
        gl.uniform1f(scale,step)
        gl.drawArrays(gl.TRIANGLES,0,3)
        begin(refine,buffers[1],320,180)
        gl.drawArrays(gl.TRIANGLES,0,3)
      }
      begin(final,null,1920,1080)
      gl.uniform1f(divider,split/100)
      gl.uniform1f(enable,step?1:0)
      gl.drawArrays(gl.TRIANGLES,0,3)
      return !!step
    },
    destroy(){
      textures.forEach(x=>gl.deleteTexture(x))
      buffers.forEach(x=>gl.deleteFramebuffer(x))
      programs.forEach(x=>gl.deleteProgram(x))
    }
  }
}
