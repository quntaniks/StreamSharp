// The key lives in the private extension package and is never inserted into the page.
globalThis.attachTensorRT = (video,canvas,report,detail=false) => {
  const name=detail?'Live Detail':'TensorRT FP16'
  const capture=new OffscreenCanvas(640,360)
  const src=capture.getContext('2d',{willReadFrequently:true,alpha:false})
  canvas.width=1920;canvas.height=1080
  const surface=detail?detailSurface(canvas):null
  const dst=detail?null:canvas.getContext('2d',{alpha:false,desynchronized:true})
  const pending=new Map(), history=new Map()
  let previous, keyID=0, ack=0, lastAck=0, enhanced=0
  let displayed=0,port,ready=false,closed=false,callback,serial=0,start=0,count=0,last=-1,watchdog
  let split=0,deadline,pausedTimer,pausedAttempts=0,pausedFirst=0,responseTimer
  const endpoint='127.0.0.1:'+(detail?48739:48738)
  const bridge=document.createElement('iframe')
  const status=(mode,fps=0,issue=false)=>report({mode:name+' · '+endpoint+' · '+mode,fps,width:1920,height:1080,issue})
  const issues={
    key:'Pairing file unavailable. Load the extension from the companion folder, reload it and refresh YouTube.',
    pairing:'Pairing mismatch. Load the extension next to Start-Live-Detail.cmd, reload it and refresh YouTube.',
    busy:'Companion busy. Disable Live Detail in the other tab.',
    timeout:'Handshake timed out. Check for another tab or a blocked local connection.',
    bridge:'Extension bridge did not load. Reload the extension and refresh YouTube.',
    blocked:'Local socket blocked. Check Chrome permissions and reload the extension.',
    protocol:'Incompatible companion. Restart the updated launcher and reload the extension.',
    stalled:'Connected but no frames returned. Check the companion window for a GPU error.',
    lost:'Connection dropped. Check the companion log and restart it if it exited.',
    offline:detail?'No handshake. Run Start-Live-Detail.cmd from this installation. If already ready, restart the updated companion and check local access.':'Cannot reach the TensorRT companion. Check that it is running.'
  }
  function reset(){
    clearTimeout(watchdog);clearTimeout(pausedTimer);clearTimeout(responseTimer)
    pausedFirst=pausedAttempts=0
    pending.clear()
    history.clear()
    surface?.clear()
    previous=null;keyID=0;ack=0;lastAck=0
    canvas.hidden=true
    last=-1
  }
  function fail({issue,code,delay}){
    if(closed)return
    canvas.dataset.lastIssue=issue
    ready=false
    if(callback!=null)video.cancelVideoFrameCallback(callback)
    callback=null
    reset()
    status(issues[issue]+(code?' WebSocket '+code+'.':'')+(delay?' Retrying in '+delay+' s.':''),0,true)
  }
  // Re-submit the identical paused pixels until the worker returns a key
  // computed on this frame. It otherwise only publishes on the next input.
  function paused(){
    if(!detail||!video.paused||video.seeking||!ready||video.readyState<2||closed)return
    clearTimeout(pausedTimer)
    if(!pausedFirst){reset();pausedFirst=serial+1}
    if(pausedAttempts++>=12){status('Paused · no neural refresh. Retry or check the GPU log.',0,true);return}
    send(video.currentTime,true)
  }
  function resume(){
    if(video.paused&&detail){paused();return}
    clearTimeout(pausedTimer);pausedAttempts=pausedFirst=0
    send(video.currentTime)
  }
  function send(t,repeat=false){
    if(closed||video.seeking||video.readyState<2||!ready)return
    if(video.videoWidth!==640||video.videoHeight!==360){
      reset();status('Connected · '+video.videoWidth+' × '+video.videoHeight+' input. Choose 360p (640 × 360) in YouTube.',0,true);return
    }
    if(t===last&&!repeat)return
    const at=performance.now()
    if(last>=0&&(t<last||t-last>.16))reset()
    if(pending.size>=3){
      if(!detail)return
      if(!lastAck||at-lastAck>150){canvas.hidden=true;return}
    }
    try{
      src.drawImage(video,0,0,640,360)
      const image=src.getImageData(0,0,640,360).data
      if(detail&&previous){
        let difference=0
        for(let i=1;i<image.length;i+=4*113)difference+=Math.abs(image[i]-previous[i])
        if(difference>32*640*360/113){
          // A cut invalidates all motion references, not the live connection.
          // Keep drawing the new source until a key from this scene arrives.
          clearTimeout(responseTimer)
          pending.clear()
          history.clear()
          surface.clear()
          keyID=0
          last=-1
        }
      }
      if(pending.size<3){
        const frame=new Uint8Array(8+image.length)
        new DataView(frame.buffer).setUint32(0,++serial,true)
        frame[4]=Number(last<0)
        frame.set(image,8)
        if(!pending.size)responseTimer=setTimeout(()=>port.postMessage('stalled'),2000)
        pending.set(serial,{t,at})
        if(detail){
          history.set(serial,image)
          if(history.size>20)history.delete(history.keys().next().value)
        }
        port.postMessage(frame.buffer,[frame.buffer])
      }
      last=t
      if(detail){
        previous=image
        if(serial-keyID>15||at-lastAck>150){surface.clear();keyID=0}
        // Present at the video's cadence, without waiting for a companion round trip.
        if(!video.paused&&lastAck&&at-lastAck<150)present({t,at,image},null)
      }
    }catch{reset();report({error:'Cannot read this video. Select a regular 360p SDR video and refresh YouTube.'})}
  }
  function next(now,meta){
    if(closed)return
    callback=video.requestVideoFrameCallback(next)
    if(!detail||!video.paused)send(meta.mediaTime)
    else if(!pausedFirst)paused()
  }
  function receive({data}){
    if(closed||(detail?![9,230409,2304009].includes(data.byteLength):data.byteLength!==3110408))return
    const id=new DataView(data).getUint32(0,true),item=pending.get(id)
    if(!item)return
    pending.delete(id)
    clearTimeout(responseTimer)
    if(pending.size)responseTimer=setTimeout(()=>port.postMessage('stalled'),2000)
    if(!detail){present(item,data);return}
    if(id<=ack||video.seeking)return
    ack=id
    lastAck=performance.now()
    canvas.dataset.roundTrip=String(Math.round(lastAck-item.at))
    if(video.paused&&id===serial&&pausedFirst){
      clearTimeout(pausedTimer)
      pausedTimer=setTimeout(paused,65)
    }
    if(lastAck-item.at>150){surface.clear();keyID=0;return}
    if(data.byteLength===9){
      surface.clear();keyID=0
      if(video.paused&&id===serial&&previous)present({...item,image:previous},null)
      return
    }
    // Motion header is 8 bytes of serial/reset, then scale and the first RGBA sample.
    const age=new DataView(data).getUint8(12)-1
    if(age<0){
      fail({issue:'protocol'})
      return
    }
    const sourceID=id-age
    if(data.byteLength===2304009){
      const anchor=history.get(sourceID)
      if(!anchor){surface.clear();keyID=0;return}
      surface.update(data,anchor)
      keyID=sourceID
    }else if(keyID===sourceID)surface.update(data)
    if(video.paused&&id===serial&&previous){
      present({...item,image:previous},null)
      if(pausedFirst&&keyID>=pausedFirst&&!canvas.hidden){
        clearTimeout(pausedTimer)
        status('Connected · paused · detail ready')
      }
    }
  }
  function present(item,data){
    const now=performance.now(),age=now-item.at
    if(video.seeking||age>100||Math.abs(item.t-video.currentTime)>.15){
      canvas.hidden=true;return
    }
    if(detail){
      try{
        const used=surface.draw(item.image,split)
        if(used)canvas.dataset.enhanced=String(++enhanced)
        const state=used?'yes':'no'
        if(canvas.dataset.reference!==state)canvas.dataset.reference=state
      }catch{reset();report({error:'Live renderer lost. Check WebGL 2 and refresh YouTube.'});return}
    }else{
      const frame=new VideoFrame(new Uint8Array(data,8),{
        transfer:[data],format:'I420',codedWidth:1920,codedHeight:1080,timestamp:Math.round(item.t*1e6),
        colorSpace:{primaries:'bt709',transfer:'bt709',matrix:'bt709',fullRange:false}
      })
      try{dst.drawImage(frame,0,0)}finally{frame.close()}
    }
    if(canvas.hidden)canvas.hidden=false
    canvas.dataset.mediaTime=String(item.t)
    canvas.dataset.frames=String(++displayed)
    canvas.dataset.latency=String(Math.round(performance.now()-item.at))
    clearTimeout(watchdog)
    watchdog=setTimeout(()=>{if(!video.paused)canvas.hidden=true},110)
    count++
    if(now-start>=1000){
      status('Connected · '+(detail&&canvas.dataset.reference!=='yes'?'waiting for detail':'rendering'),Math.round(count*1000/(now-start)))
      start=now;count=0
    }
  }
  const events={seeking:reset,seeked:resume,emptied:reset,resize:reset,error:reset,pause:paused,playing:resume,loadeddata:resume}
  return {
    async set(config){
      if(closed)return
      if(detail&&split!==config[3]){
        split=config[3]
        if(video.paused&&!canvas.hidden&&previous)surface.draw(previous,split)
      }
      if(port)return
      status('Connecting…')
      const {port1,port2}=new MessageChannel()
      port=port1
      deadline=setTimeout(()=>fail({issue:'bridge'}),6000)
      const key=await chrome.runtime.sendMessage({kind:'trt-key'}).catch(()=>null)
      if(closed||!key){clearTimeout(deadline);fail({issue:'key'});return}
      bridge.hidden=true
      bridge.src=chrome.runtime.getURL('trt-frame.html')+(detail?'#detail':'')
      const origin=new URL(chrome.runtime.getURL('/')).origin
      bridge.onload=()=>{bridge.onload=null;bridge.contentWindow?.postMessage(key,origin,[port2])}
      document.documentElement.appendChild(bridge)
      port.onmessage=({data})=>{
        if(closed)return
        clearTimeout(deadline)
        if(data?.issue){fail(data);return}
        if(data!=='ready'){if(ready)receive({data});return}
        ready=true
        canvas.dataset.connections=String(Number(canvas.dataset.connections||0)+1)
        for(const [key,fn] of Object.entries(events))video.addEventListener(key,fn)
        start=performance.now();count=0;status('Connected · waiting for video')
        callback=video.requestVideoFrameCallback(next)
        resume()
      }
    },
    destroy(){
      closed=true;clearTimeout(deadline)
      for(const [key,fn] of Object.entries(events))video.removeEventListener(key,fn)
      if(callback!=null)video.cancelVideoFrameCallback(callback)
      port?.postMessage('close');port?.close();bridge.remove();reset();surface?.destroy()
    }
  }
}
