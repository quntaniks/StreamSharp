// The key lives in the private extension package and is never inserted into the page.
globalThis.attachTensorRT = (video,canvas,report) => {
  const capture=new OffscreenCanvas(640,360)
  const src=capture.getContext('2d',{willReadFrequently:true,alpha:false})
  canvas.width=1920;canvas.height=1080
  const dst=canvas.getContext('2d',{alpha:false,desynchronized:true})
  const pending=new Map()
  let displayed=0,port,ready=false,closed=false,callback,serial=0,start=0,count=0,last=-1,watchdog
  const bridge=document.createElement('iframe')
  const status=(mode,fps=0)=>report({mode,fps,width:1920,height:1080})
  function reset(){
    clearTimeout(watchdog)
    pending.clear()
    canvas.hidden=true
    last=-1
  }
  function fail(){
    if(closed)return
    reset()
    status('Start the local TensorRT companion and toggle enhancement')
  }
  function send(t){
    if(closed||video.seeking||video.readyState<2||!ready)return
    if(video.videoWidth!==640||video.videoHeight!==360){
      reset();status('Select a 640 × 360 source');return
    }
    if(t===last||pending.size>=3)return
    try{
      src.drawImage(video,0,0,640,360)
      const frame=new Uint8Array(8+640*360*4)
      new DataView(frame.buffer).setUint32(0,++serial,true)
      frame.set(src.getImageData(0,0,640,360).data,8)
      pending.set(serial,{t,at:performance.now()})
      port.postMessage(frame.buffer,[frame.buffer]);last=t
    }catch{reset();port.close();report({error:'Frame unavailable'})}
  }
  function next(now,meta){
    if(closed)return
    callback=video.requestVideoFrameCallback(next)
    send(meta.mediaTime)
  }
  function receive({data}){
    if(closed||data.byteLength!==3110408)return
    const id=new DataView(data).getUint32(0,true),item=pending.get(id)
    if(!item)return
    pending.delete(id)
    const now=performance.now(),age=now-item.at
    if(video.seeking||age>100||Math.abs(item.t-video.currentTime)>.15){
      canvas.hidden=true;return
    }
    const frame=new VideoFrame(new Uint8Array(data,8),{
      transfer:[data],format:'I420',codedWidth:1920,codedHeight:1080,timestamp:Math.round(item.t*1e6),
      colorSpace:{primaries:'bt709',transfer:'bt709',matrix:'bt709',fullRange:false}
    })
    try{dst.drawImage(frame,0,0)}finally{frame.close()}
    canvas.hidden=false
    canvas.dataset.frames=String(++displayed)
    canvas.dataset.latency=String(Math.round(age))
    clearTimeout(watchdog)
    watchdog=setTimeout(()=>{if(!video.paused)canvas.hidden=true},110)
    count++
    if(now-start>=1000){
      status('TensorRT FP16',Math.round(count*1000/(now-start)))
      start=now;count=0
    }
  }
  function resume(){send(video.currentTime)}
  const events={seeking:reset,seeked:resume,emptied:reset,resize:reset,error:reset}
  return {
    async set(){
      if(closed||port)return
      status('Connecting to local TensorRT')
      const {port1,port2}=new MessageChannel()
      port=port1
      const key=await chrome.runtime.sendMessage({kind:'trt-key'})
      if(closed||!key){fail();return}
      bridge.hidden=true
      bridge.src=chrome.runtime.getURL('trt-frame.html')
      const origin=new URL(chrome.runtime.getURL('/')).origin
      bridge.onload=()=>{bridge.onload=null;bridge.contentWindow?.postMessage(key,origin,[port2])}
      document.documentElement.appendChild(bridge)
      port.onmessage=({data})=>{
        if(closed)return
        if(data==='closed'){ready=false;fail();return}
        if(data!=='ready'){receive({data});return}
        ready=true
        for(const [key,fn] of Object.entries(events))video.addEventListener(key,fn)
        start=performance.now();status('TensorRT FP16')
        callback=video.requestVideoFrameCallback(next)
        resume()
      }
    },
    destroy(){
      closed=true
      for(const [key,fn] of Object.entries(events))video.removeEventListener(key,fn)
      if(callback!=null)video.cancelVideoFrameCallback(callback)
      port?.postMessage('close');port?.close();bridge.remove();reset()
    }
  }
}
