// DOM video callbacks and WebAssembly bindings shared by both clients.
globalThis.attachPlayer = (video, canvas, report, cpu = false) => {
  const engine = new wasm_bindgen.Engine(canvas, cpu)
  let options, frame, stamp = -1, count = 0, start = performance.now(), fps = 0
  let retry, preparing=false
  function draw() {
    clearTimeout(retry)
    if (!options?.[4] || video.seeking || video.readyState < 2 || !video.videoWidth) {
      canvas.hidden = true
      canvas.previewFrame?.(-1)
      return
    }
    const [sharp, clean, neural, split] = options
    try {
      if(neural===6 && canvas.previewFrame?.(stamp)){
        canvas.hidden=true
        report({mode:"Cached playback",fps,width:1920,height:1080})
        return
      }
      const direct=[9,10,11,12].includes(neural) && video.videoWidth===640 && video.videoHeight===360
      if(neural && video.videoWidth<=1280 && video.videoHeight<=720 && !engine.cpu() && !(direct && (neural===11||neural===12) ? engine.prepare_bank(neural===11) : engine.prepare_model(direct,direct && neural===10))){
        // While the driver links, leave the original video and audio running.
        canvas.hidden=true
        canvas.previewFrame?.(-1)
        if(!preparing)report({mode:"Preparing",fps:0,width:video.videoWidth,height:video.videoHeight})
        preparing=true
        if(video.paused)retry=setTimeout(draw,50)
        return
      }
      if(preparing){preparing=false;count=0;start=performance.now();fps=0;engine.reset()}
      engine.set_scene_detail(neural===8)
      engine.set_rcas(neural===5 ? Math.min(0.92,sharp/85) : 0)
      engine.set_texture(neural===4 ? 0.5 : neural===3 ? 0.9 : 0)
      engine.render(video, stamp < 0 ? video.currentTime : stamp, sharp, clean, split, !!neural)
      canvas.hidden = false; if(neural!==6)canvas.previewFrame?.(stamp); canvas.onLiveFrame?.(stamp)
      report({mode:engine.cpu() ? 'CPU' : engine.cnn() ? (video.videoWidth===640&&video.videoHeight===360?(neural===8?'FaceMotion Scene':neural===5?'FaceMotion + RCAS':neural===4?'FaceMotion Balanced':neural===3?'FaceMotion Texture':direct?(neural===11?'Evidence Bank + CNN':neural===12?'Compact CNN':neural===10?'Wide 3×':'Reupload test'):'FaceMotion Clean'):'Portrait 0.9') : 'WebGL', fps, width:canvas.width, height:canvas.height})
    } catch (error) {
      canvas.hidden = true
      options = null
      report({error: String(error)})
    }
  }
  function next(now, meta) {
    frame = null
    stamp = meta.mediaTime
    if (now - start >= 1000) {
      fps = Math.round(count * 1000 / (now - start))
      start = now
      count = 0
    }
    count++
    draw()
    if (options?.[4]) frame = video.requestVideoFrameCallback(next)
  }
  function reset() { clearTimeout(retry); engine.reset(); stamp = -1; canvas.hidden = true }
  function seek() { reset(); draw() }
  const events = {emptied:reset, seeking:reset, seeked:seek, loadeddata:seek, resize:seek, error:reset}
  for (const [key, fn] of Object.entries(events)) video.addEventListener(key, fn)
  return {
    set(config) {
      options = config
      if (!options[4]) {
        if (frame != null) video.cancelVideoFrameCallback(frame)
        frame = null
        reset()
        return
      }
      draw()
      if (options && frame == null) frame = video.requestVideoFrameCallback(next)
    },
    destroy() {
      this.set([0,0,0,0,0])
      for (const [key, fn] of Object.entries(events)) video.removeEventListener(key, fn)
      engine.free()
    }
  }
}
