import { chromium } from 'playwright-core'
import fs from 'node:fs'
import {execFileSync} from 'node:child_process'
import assert from 'node:assert/strict'
const root='extension/', data='target/qa17'
const clips=process.argv.includes('--reserve')?['reserve1','reserve2']:['foliage','titles','shadows','motion','pan','face']
const w=512,h=288,N=18
function decode(file,ref){
  return execFileSync('ffmpeg',['-loglevel','error','-ss','3','-i',file,'-frames:v',String(N),'-vf',ref?'crop=512:288:704:396,format=rgb24':'format=rgb24','-f','rawvideo','-'],{maxBuffer:32e6})
}
const b=await chromium.launch({channel:'chrome',headless:true,chromiumSandbox:true,args:['--enable-gpu']})
try{
 const p=await b.newPage()
 await p.evaluate('(()=>{'+fs.readFileSync(root+'core.js','utf8')+';window.init=wasm_bindgen})()')
 await p.evaluate(bank=>window.bank=bank,process.argv.includes('--bank'));await p.evaluate(wide=>window.wide=wide,process.argv.includes('--wide'));await p.evaluate(async data=>{
   await init({module_or_path:Uint8Array.from(atob(data),x=>x.charCodeAt(0))})
   window.v=Object.assign(document.createElement('canvas'),{width:640,height:360,videoWidth:640,videoHeight:360,readyState:4})
   window.src=v.getContext('2d')
   window.dst=Object.assign(document.createElement('canvas'),{width:512,height:288}).getContext('2d',{willReadFrequently:true})
   window.engines=(window.bank?[false,1,2]:[false,true]).map(direct=>{
     const c=document.createElement('canvas'),e=new init.Engine(c,false)
     if(window.bank && direct)e.prepare_bank(direct===2);else e.prepare_model(direct, direct && window.wide)
     return {c,e}
   })
 },fs.readFileSync(root+'core_bg.wasm').toString('base64'))
 for(const name of clips){
  const rgb=decode(data+'/'+name+'/hd.mp4',true)
  const truth=Float32Array.from({length:rgb.length/3},(_,i)=>rgb[i*3]*.299+rgb[i*3+1]*.587+rgb[i*3+2]*.114)
  for(const variant of ['360','reupload']){
   const input=decode(data+'/'+name+'/'+variant+'.mp4',false)
   assert.equal(input.length,640*360*3*N)
   const metrics=(process.argv.includes('--bank')?[0,1,2]:[0,1]).map(()=>({n:0,se:0,cross:0,outE:0,refE:0,temporal:0,valid:0}))
   for(let i=0;i<N;i++){
    const raw=await p.evaluate(([str,i])=>{
      const data=Uint8Array.fromBase64(str),im=src.createImageData(640,360)
      for(let j=0,k=0;j<data.length;j+=3,k+=4){im.data[k]=data[j];im.data[k+1]=data[j+1];im.data[k+2]=data[j+2];im.data[k+3]=255}
      src.putImageData(im,0,0)
      return engines.map(({c,e})=>{
        if(!i)e.reset()
        e.render(v,i/24,65,35,0,true)
        if(!e.cnn())throw Error('CNN inactive')
        dst.drawImage(c,-704,-396)
        const a=dst.getImageData(0,0,512,288).data
        const y=new Uint8Array(512*288)
        for(let j=0;j<y.length;j++)y[j]=Math.round(.299*a[j*4]+.587*a[j*4+1]+.114*a[j*4+2])
        return y.toBase64()
      })
    },[input.subarray(i*691200,(i+1)*691200).toString('base64'),i])
    const out=raw.map(x=>Buffer.from(x,'base64'))
    const base=i*w*h
    // Match 16px blocks on the master. Exclude ambiguous flat regions and poorly matched blocks.
    for(let y=16;y<h-16;y+=16)for(let x=16;x<w-16;x+=16){
      let best=Infinity,off=0,contrast=0
      for(let dy=-8;dy<=8;dy++)for(let dx=-8;dx<=8;dx++){
        const shift=dy*w+dx
        let err=0
        if(i)for(let a=0;a<16;a+=4)for(let z=0;z<16;z+=4){
          const k=base+(y+a)*w+x+z
          err+=Math.abs(truth[k]-truth[k-w*h+shift])
          if(!shift)contrast+=Math.abs(truth[k]-truth[k+2])
        }
        if(err<best){best=err;off=shift}
      }
      for(let j=0;j<out.length;j++){
        const m=metrics[j],buf=out[j]
        for(let a=0;a<16;a++)for(let z=0;z<16;z++){
          const k=(y+a)*w+x+z,r=base+k
          const delta=buf[k]-truth[r]
          m.se+=delta*delta;m.n++
          for(const d of [1,w]){
            const u=buf[k+d]-buf[k],v=truth[r+d]-truth[r]
            m.cross+=u*v;m.refE+=v*v;m.outE+=u*u
          }
          if(i&&best<128&&contrast>32){
            m.temporal+=(delta-m.prev[k+off]+truth[r-w*h+off])**2;m.valid++
          }
        }
      }
    }
    metrics.forEach((m,j)=>m.prev=out[j])
   }
   console.log(JSON.stringify({name,variant,results:metrics.map(m=>({psnr:10*Math.log10(65025*m.n/m.se),edge:m.cross/Math.sqrt(m.refE*m.outE),energy:Math.sqrt(m.outE/m.refE),motion:Math.sqrt(m.temporal/m.valid),samples:m.valid}))}))
  }
 }
}finally{await b.close()}
