// Chrome isolated-world bridge. Pixels stay in the page's local WebGL context.
(() => {
  let running, issue=false, status='Ready', config=[65,35,1,0,0], loading
  const player=()=>document.querySelector('#movie_player')
  const video=()=>player()?.querySelector('video.html5-main-video')
  const unavailable=()=>location.pathname!='/watch' || !video() || video().mediaKeys ||
    player()?.classList.contains('ad-showing') || player()?.classList.contains('ad-interrupting')
  function stop(message='Ready') {
    config[4]=0
    if (running) {
      running.live?.(); running.preview.destroy(); running.view.destroy()
      running.compare?.destroy();running.canvas.remove()
      running.observer.disconnect()
      clearInterval(running.timer)
      running=null
    }
    status=message;issue=false
  }
  document.addEventListener('yt-navigate-start',()=>stop())
  async function apply(next) {
    if (!next[4]) {stop();config=next;return}
    if (unavailable()) return stop('Open a regular YouTube video and wait for ads to finish.')
    loading??=wasm_bindgen({module_or_path:chrome.runtime.getURL('core_bg.wasm')})
    await loading
    if (unavailable()) return stop('Playback changed. Try again.')
    const v=video()
    const poly=[14,15,16,17].includes(next[2])?next[2]:0
    if(running && (running.v!==v || running.trt!==([13,18].includes(next[2])?next[2]:0)||running.poly!==poly)) stop()
    config=next
    if(!running){
      const canvas=document.createElement('canvas')
      canvas.id='streamsharp-output'
      canvas.hidden=true
      canvas.style.cssText='position:absolute;pointer-events:none;object-fit:contain;background:transparent;'
      const place=()=>{
        const base=v.parentElement.getBoundingClientRect()
        const rect=v.getBoundingClientRect()
        Object.assign(canvas.style,{top:(rect.top-base.top)+'px',left:(rect.left-base.left)+'px',width:rect.width+'px',height:rect.height+'px'});preview.place();compare?.place()
      }
      const report=({mode,fps,width,height,error,issue:failed=false})=>{
        issue=failed
        if(error){
          queueMicrotask(()=>{if(running?.canvas===canvas)stop(typeof error==='string'?error:'Frame access failed. Original video restored.')})
          return
        }
        status=failed?mode:mode+' · '+width+' × '+height+(fps?' · '+fps+' fps':'')
      }
      const trt=[13,18].includes(next[2])?next[2]:0
      const motion=poly===17?new WebAssembly.Instance(new WebAssembly.Module(Uint8Array.from(atob(globalThis.motion24),c=>c.charCodeAt(0)))).exports:null
      const view=poly?attachPoly21(v,canvas,report,poly>=15,poly>=16,motion):trt?attachTensorRT(v,canvas,report,trt===18):attachPlayer(v,canvas,report)
      v.after(canvas);const preview=attachPreview(v,canvas,()=>[2,6,7].includes(config[2])&&!config[3]&&!unavailable()?config[2]:0)
      const compare=trt===18?liveComparison(canvas,value=>{
        config[3]=value;view.set(config);compare.set(value)
      }):null
      const observer=new ResizeObserver(place)
      observer.observe(v)
      observer.observe(v.parentElement)
      place()
      const href=location.href
      const timer=setInterval(()=>{
        if(v!==video() || unavailable() || location.href!==href || !canvas.isConnected)stop('Playback changed. Enable again to resume.')
        else place()
      },350)
      running={preview,view,compare,canvas,observer,timer,v,trt,poly}
    }
    running.compare?.set(config[3]);running.view.set(config)
  }
  chrome.runtime.onMessage.addListener((msg,_,reply)=>{
    if(msg.kind!=='streamsharp')return
    if(msg.live){
      if(running?.live){running.live();reply({status:"Live output stopped."});return}
      if(!running||unavailable()||running.v.paused||running.canvas.hidden||config[3]!==0){
        reply({status:"Enable playback with Compare off and wait for ads to finish."});return
      }
      running.failure=null;const owner=running, out=document.createElement("canvas")
      out.width=1280;out.height=720
      const ctx=out.getContext("2d",{alpha:false})
      const stream=out.captureStream(0), track=stream.getVideoTracks()[0];let last=-1
      const key=crypto.randomUUID().replaceAll("-","")
      let rec, prefix=[], first=true, pending=0, chain=Promise.resolve()
      owner.live=()=>{
        owner.live=null;owner.canvas.onLiveFrame=null
        if(rec&&rec.state!=="inactive")rec.stop()
        stream.getTracks().forEach(t=>t.stop())
      }
      try{
        rec=new MediaRecorder(stream,{mimeType:"video/webm;codecs=vp9",videoBitsPerSecond:9600000})
        owner.canvas.onLiveFrame=stamp=>{
          if(unavailable()||config[3]!==0||owner!==running){owner.live?.();return}
          if(last>=0&&stamp>=last&&stamp-last<0.031*owner.v.playbackRate)return;last=stamp;const c=owner.canvas, scale=Math.min(1280/c.width,720/c.height),w=c.width*scale,h=c.height*scale
          ctx.clearRect(0,0,1280,720)
          ctx.drawImage(c,(1280-w)/2,(720-h)/2,w,h);track.requestFrame()
        }
        rec.onerror=()=>owner.live?.()
        rec.ondataavailable=e=>{
          if(!owner.live||!e.data.size)return
          if(++pending>12){owner.live();return}
          chain=chain.then(async()=>{
            if(!owner.live)return
            let blob=e.data;if(first){prefix.push(blob);blob=new Blob(prefix);if(blob.size<4)return;prefix=[];first=false}const data=await new Promise((resolve,reject)=>{
              const r=new FileReader();r.onload=()=>resolve(r.result.split(",")[1]);r.onerror=reject;r.readAsDataURL(blob)
            })
            if(!await chrome.runtime.sendMessage({kind:"liveChunk",data,key}))throw Error()
          }).catch((err)=>{owner.live?.();owner.failure="Start live.exe and retry. "+err.message}).finally(()=>pending--)
        }
        rec.start(120)
        reply({status:"Sending 720p to local Veyra. Audio stays in YouTube."})
      }catch{owner.live();reply({status:"Live capture unavailable."})}
      return
    }
    if(msg.nrClip){
      if(!running||unavailable()||running.v.paused||running.canvas.hidden||config[3]!==0||running.recording){
        reply({status:'Enable playback, leave Compare off and wait for ads to finish.'});return
      }
      const owner=running, chunks=[]
      try{
        const stream=owner.canvas.captureStream(30)
        const recorder=new MediaRecorder(stream,{mimeType:'video/webm;codecs=vp9',videoBitsPerSecond:24000000})
        owner.recording=recorder
        recorder.ondataavailable=e=>{if(e.data.size)chunks.push(e.data)}
        recorder.onstop=()=>{
          owner.recording=null
          stream.getTracks().forEach(t=>t.stop())
          if(!chunks.length||owner!==running||unavailable())return
          const a=document.createElement('a')
          a.href=URL.createObjectURL(new Blob(chunks,{type:'video/webm'}))
          a.download='StreamSharp-'+Date.now()+'.webm'
          a.click();setTimeout(()=>URL.revokeObjectURL(a.href),30000)
        }
        recorder.start()
        setTimeout(()=>{if(recorder.state==='recording')recorder.stop()},6250)
        reply({status:'Saving 6.25 seconds of silent video. Drop the WebM onto the NR launcher.'})
      }catch{owner.recording=null;reply({status:'Video recording is unavailable.'})}
      return
    }
    const send=()=>reply({issue,status:running?.failure||(running?.live?'Live NR feed · ':'')+(running?.preview.status()||'')+status,config})
    if(msg.retry&&running&&running.trt){
      const next=config.slice()
      stop()
      msg.config=next
    }
    if(!msg.config){send();return}
    apply(msg.config).catch(()=>stop('Could not start the renderer. Original video restored.')).finally(send)
    return true
  })
})()
