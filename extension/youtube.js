// Chrome isolated-world bridge. Pixels stay in the page's local WebGL context.
(() => {
  let running, status='Ready', config=[65,35,1,0,0], loading
  const player=()=>document.querySelector('#movie_player')
  const video=()=>player()?.querySelector('video.html5-main-video')
  const unavailable=()=>location.pathname!='/watch' || !video() || video().mediaKeys ||
    player()?.classList.contains('ad-showing') || player()?.classList.contains('ad-interrupting')
  function stop(message='Ready') {
    config[4]=0
    if (running) {
      running.view.destroy()
      running.canvas.remove()
      running.observer.disconnect()
      clearInterval(running.timer)
      running=null
    }
    status=message
  }
  document.addEventListener('yt-navigate-start',()=>stop())
  async function apply(next) {
    if (!next[4]) {stop();config=next;return}
    if (unavailable()) return stop('Open a regular YouTube video and wait for ads to finish.')
    loading??=wasm_bindgen({module_or_path:chrome.runtime.getURL('core_bg.wasm')})
    await loading
    if (unavailable()) return stop('Playback changed. Try again.')
    const v=video()
    if(running && running.v!==v) stop()
    config=next
    if(!running){
      const canvas=document.createElement('canvas')
      canvas.id='streamsharp-output'
      canvas.hidden=true
      canvas.style.cssText='position:absolute;pointer-events:none;object-fit:contain;background:transparent;'
      const place=()=>{
        const base=v.parentElement.getBoundingClientRect()
        const rect=v.getBoundingClientRect()
        Object.assign(canvas.style,{top:(rect.top-base.top)+'px',left:(rect.left-base.left)+'px',width:rect.width+'px',height:rect.height+'px'})
      }
      const report=({mode,fps,width,height,error})=>{
        if(error){
          queueMicrotask(()=>{if(running?.canvas===canvas)stop('Frame access failed. Original video restored.')})
          return
        }
        status=mode+' · '+width+' × '+height+(fps?' · '+fps+' fps':'')
      }
      const view=attachPlayer(v,canvas,report)
      v.after(canvas)
      const observer=new ResizeObserver(place)
      observer.observe(v)
      observer.observe(v.parentElement)
      place()
      const href=location.href
      const timer=setInterval(()=>{
        if(v!==video() || unavailable() || location.href!==href || !canvas.isConnected)stop('Playback changed. Enable again to resume.')
        else place()
      },350)
      running={view,canvas,observer,timer,v}
    }
    running.view.set(config)
  }
  chrome.runtime.onMessage.addListener((msg,_,reply)=>{
    if(msg.kind!=='streamsharp')return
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
    const send=()=>reply({status,config})
    if(!msg.config){send();return}
    apply(msg.config).catch(()=>stop('Could not start the renderer. Original video restored.')).finally(send)
    return true
  })
})()

