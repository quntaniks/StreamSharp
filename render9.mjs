import {chromium} from 'playwright-core'
import fs from 'node:fs'
const b=await chromium.launch({headless:true,channel:'chrome',chromiumSandbox:true,args:['--enable-gpu']})
try{
const p=await b.newPage()
const root='Cinema/extension/'
await p.evaluate('(()=>{'+fs.readFileSync(root+'core.js','utf8')+';window.init=wasm_bindgen})()')
console.log(await p.evaluate(async data=>{
 await init({module_or_path:Uint8Array.from(atob(data),x=>x.charCodeAt(0))})
 window.c=document.createElement('canvas')
 window.engine=new init.Engine(c,false)
 window.v=Object.assign(document.createElement('canvas'),{width:640,height:360,videoWidth:640,videoHeight:360,readyState:4})
 window.g=v.getContext('2d')
 const gl=c.getContext('webgl2')
 return gl.getParameter(gl.getExtension('WEBGL_debug_renderer_info').UNMASKED_RENDERER_WEBGL)
},fs.readFileSync(root+'core_bg.wasm').toString('base64')))
fs.mkdirSync('sr9',{recursive:true})
for(const file of fs.readdirSync('lr6').sort()){
 const s=await p.evaluate(async ([input,time])=>{
 const img=new Image();img.src='data:image/png;base64,'+input;await img.decode()
 g.drawImage(img,0,0)
 engine.render(v,time,65,35,0,true)
 if(!engine.cnn()||c.width!==1920)throw Error('no CNN')
 return c.toDataURL().split(',')[1]
 },[fs.readFileSync('lr6/'+file).toString('base64'),parseInt(file)/1e6])
 fs.writeFileSync('sr9/'+file,Buffer.from(s,'base64'))
}
}finally{await b.close()}


