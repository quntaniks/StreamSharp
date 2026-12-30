// Capture one full four-second loop of the 29.97 fps studio fixture.
// The original uses the same renderer, decoder and encoder with A filling the frame.
import fs from 'node:fs'
export async function captureStudio(page,popup,name){
 if(!/^[a-zA-Z0-9_-]+$/.test(name))throw Error('Give the capture a short file name')
 if(name==='original'){
   await popup.evaluate(()=>chrome.tabs.sendMessage(tab,{kind:'streamsharp',config:[65,35,18,100,1]}))
 }
 const cap=await page.evaluate(async()=>{
   const v=document.querySelector('video'),c=document.querySelector('#streamsharp-output')
   const gl=c.getContext('webgl2')
   if(!gl)throw Error('GL unavailable')
   const pixels=new Uint8Array(1920*1080*4)
   const packets=[],ids=[],delays=[]
   const encoder=new VideoEncoder({output:p=>{
     const data=new Uint8Array(p.byteLength);p.copyTo(data)
     let b=''
     for(let i=0;i<data.length;i+=8192)b+=String.fromCharCode(...data.subarray(i,i+8192))
     packets.push(btoa(b))
   },error:e=>{throw e}})
   encoder.configure({codec:'avc1.64002A',width:1920,height:1080,framerate:30,bitrate:30000000,latencyMode:'realtime',avc:{format:'annexb'}})
   const first=(Math.floor(v.currentTime/4.004)+1)*120
   await new Promise((resolve,reject)=>{
     const timer=setTimeout(()=>reject(Error('Recording timeout')),10500)
     const obs=new MutationObserver(()=>{
       const id=Math.round(Number(c.dataset.mediaTime)*30000/1001)-first
       if(id<0)return
       if(id>=120){clearTimeout(timer);obs.disconnect();resolve();return}
       if(ids.at(-1)===id)return
       gl.readPixels(0,0,1920,1080,gl.RGBA,gl.UNSIGNED_BYTE,pixels)
       const frame=new VideoFrame(pixels,{format:'RGBA',codedWidth:1920,codedHeight:1080,timestamp:Math.round(id*1e6*1001/30000)})
       encoder.encode(frame,{keyFrame:ids.length===0})
       frame.close();ids.push(id);delays.push(Number(c.dataset.latency))
     })
     obs.observe(c,{attributes:true,attributeFilter:['data-frames']})
   })
   await encoder.flush()
   encoder.close()
   return {packets,ids,delays}
 })
 console.log('recorded',cap.packets.length,'missing',Array.from({length:120},(_,i)=>i).filter(i=>!cap.ids.includes(i)))
 if(cap.ids.length!==120||cap.ids.some((n,i)=>n!==i)||cap.packets.length!==cap.ids.length)throw Error('encoder dropped frames')
 fs.writeFileSync('target/qa30/'+name+'.h264',Buffer.concat(cap.packets.map(x=>Buffer.from(x,'base64'))))
 delete cap.packets
 fs.writeFileSync('target/qa30/'+name+'.json',JSON.stringify(cap))
}
