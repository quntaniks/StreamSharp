// DOM video callbacks and WebAssembly bindings shared by both clients.
globalThis.attachPlayer = (video, canvas, report, cpu = false) => {
  const engine = new wasm_bindgen.Engine(canvas, cpu)
  let options, frame, stamp = -1, count = 0, start = performance.now(), fps = 0
  function draw() {
    if (!options?.[4] || video.readyState < 2 || !video.videoWidth) {
      canvas.hidden = true
      return
    }
    const [sharp, clean, neural, split] = options
    try {
      engine.render(video, stamp < 0 ? video.currentTime : stamp, sharp, clean, split, !!neural)
      canvas.hidden = false; canvas.previewFrame?.(stamp); canvas.onLiveFrame?.(stamp)
      report({mode:engine.cpu() ? 'CPU' : engine.cnn() ? (video.videoWidth===640&&video.videoHeight===360?'Direct 3×':'Portrait 0.9') : 'WebGL', fps, width:canvas.width, height:canvas.height})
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
  function reset() { engine.reset(); stamp = -1; canvas.hidden = true }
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
