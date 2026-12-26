import {chromium} from 'playwright-core'
import fs from 'node:fs'
const browser=await chromium.launch({headless:true,channel:'chrome',chromiumSandbox:true,args:['--enable-gpu']})
try{
for(const root of ['../outputs/StreamSharp-0.6/extension/','StreamSharp/extension/']){
const p=await browser.newPage()
await p.evaluate('(()=>{'+fs.readFileSync(root+'core.js','utf8')+';window.init=wasm_bindgen})()')
await p.evaluate(async data=>{
 await init({module_or_path:Uint8Array.from(atob(data),x=>x.charCodeAt(0))})
 window.c=document.createElement('canvas')
 window.engine=new init.Engine(c,false)
 window.v=Object.assign(document.createElement('canvas'),{width:384,height:320,videoWidth:384,videoHeight:320,readyState:4})
 window.g=v.getContext('2d')
 window.dst=Object.assign(document.createElement('canvas'),{width:768,height:640})
 window.ctx=dst.getContext('2d',{willReadFrequently:true})
},fs.readFileSync(root+'core_bg.wasm').toString('base64'))
for(const [name,x,y,w,h] of [['face',210,96,500,310],['johnny',308,122,138,180]]){
 const hr=fs.readFileSync('video-data/test_'+name+'.hr')
 for(const q of [22,31]){
 const src=fs.readFileSync('video-data/test_'+name+'.'+q)
 let err=0,edge=0,cross=0,r=0,o=0,n=0,dt=0,last
 for(let i=0;i<24;i++){
 const out=Buffer.from(await p.evaluate(([data,i,x,y,w,h])=>{
 const raw=atob(data),im=g.createImageData(384,320)
 for(let j=0;j<raw.length;j++){im.data.fill(raw.charCodeAt(j),4*j,4*j+3);im.data[4*j+3]=255}
 g.putImageData(im,0,0);if(!i)engine.reset()
 engine.render(v,i/24,65,35,0,true)
 if(!engine.cnn())throw Error('No CNN')
 ctx.drawImage(c,0,0,768,640)
 const a=ctx.getImageData(x,y,w,h).data
 let str='';for(let j=0;j<a.length;j+=4)str+=String.fromCharCode(a[j])
 return btoa(str)
 },[src.subarray(i*384*320,(i+1)*384*320).toString('base64'),i,x,y,w,h]),'base64')
 for(let j=1;j<h-1;j++)for(let k=1;k<w-1;k++){
 let a=j*w+k,b=i*768*640+(y+j)*768+x+k
 let d=out[a]-hr[b];err+=d*d;n++
 if(i)dt+=(d-last[a]+hr[b-768*640])**2
 for(let [u,z] of [[1,1],[w,768]]){
 let A=out[a+u]-out[a],B=hr[b+z]-hr[b];edge+=(A-B)**2;cross+=A*B;r+=B*B;o+=A*A
 }
 }
 last=out
 }
 console.log(root,name,q,'PSNR',10*Math.log10(65025*n/err),'gradRMSE',Math.sqrt(edge/(2*n)),'gradCorr',cross/Math.sqrt(o*r),'gradRatio',Math.sqrt(o/r),'motionErr',Math.sqrt(dt*24/(n*23)))
 }
}
await p.close()
}
}finally{await browser.close()}
