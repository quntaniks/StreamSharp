// Local-only timing probe. Runs in an isolated origin without speaker output.
import {chromium} from 'playwright-core'
import fs from 'node:fs'
import path from 'node:path'
import assert from 'node:assert/strict'
const mode=Number(process.argv[2]||9)
const browser=await chromium.launch({channel:'chrome',headless:true,chromiumSandbox:true,
  args:['--enable-gpu','--autoplay-policy=no-user-gesture-required','--disable-renderer-backgrounding']})
try{
  const page=await browser.newPage({viewport:{width:1920,height:1080}})
  page.on('pageerror',e=>console.error(e))
  await page.route('https://streamsharp.test/**',route=>{
    if(route.request().url().endsWith('.mp4'))return route.fulfill({path:path.resolve('target/flash17.mp4'),contentType:'video/mp4'})
    return route.fulfill({contentType:'text/html',body:'<video preload="auto" src="/flash.mp4"></video><canvas hidden></canvas>'})
  })
  await page.goto('https://streamsharp.test/')
  await page.addScriptTag({path:'extension/core.js'})
  await page.addScriptTag({path:'extension/player.js'})
  await page.waitForFunction(()=>document.querySelector('video').readyState>=2)
  const result=await page.evaluate(async ([mode,bin])=>{
    await wasm_bindgen({module_or_path:Uint8Array.fromBase64(bin)})
    const video=document.querySelector('video'), canvas=document.querySelector('canvas')
    const audio=new AudioContext({sampleRate:48000})
    const source=audio.createMediaElementSource(video), monitor=audio.createAnalyser()
    monitor.fftSize=2048
    source.connect(monitor);monitor.connect(audio.createMediaStreamDestination())
    await audio.resume()
    const state={errors:[],frames:0}
    const player=attachPlayer(video,canvas,x=>{if(x.error)state.errors.push(x.error);else if(x.mode!=='Preparing'){state.frames++;state.mode=x.mode}})
    const gl=canvas.getContext('webgl2')
    const ext=gl.getExtension('EXT_disjoint_timer_query_webgl2')
    const stages={upload:[],reconstruction:[],composite:[],cpu:[]},pending=[]
    let active=false,pass=0,begin=0,query
    const start=()=>{
      if(!ext)return
      query=gl.createQuery();gl.beginQuery(ext.TIME_ELAPSED_EXT,query)
    }
    const stop=key=>{
      if(!ext)return
      gl.endQuery(ext.TIME_ELAPSED_EXT)
      pending.push({query,key})
    }
    const collect=()=>{
      if(!ext)return
      const invalid=gl.getParameter(ext.GPU_DISJOINT_EXT)
      while(pending.length&&(invalid||gl.getQueryParameter(pending[0].query,gl.QUERY_RESULT_AVAILABLE))){
        const p=pending.shift()
        if(!invalid)stages[p.key].push(gl.getQueryParameter(p.query,gl.QUERY_RESULT)/1e6)
        gl.deleteQuery(p.query)
      }
    }
    // Break the direct path into upload, motion + reconstruction, and final composition.
    const draw=gl.drawArrays.bind(gl), proto=wasm_bindgen.Engine.prototype, render=proto.render
    gl.drawArrays=(...a)=>{
      if(active&&(mode===9||mode===10)){stop(pass++===0?'upload':'reconstruction');start()}
      return draw(...a)
    }
    proto.render=function(...a){
      if(!active)return render.apply(this,a)
      collect();pass=0;begin=performance.now();start()
      const result=render.apply(this,a)
      stop((mode===9||mode===10)?'composite':'reconstruction')
      stages.cpu.push(performance.now()-begin)
      return result
    }
    player.set([65,35,mode,0,1])
    const deadline=performance.now()+45000
    while(canvas.hidden&&!state.errors.length&&performance.now()<deadline)await new Promise(r=>setTimeout(r,50))
    if(canvas.hidden)throw Error('No output '+state.errors)
    const native=[],enhanced=[],ticks=[],samples=new Float32Array(monitor.fftSize)
    let done=false
    async function watch(stream,arr){
      const track=stream.getVideoTracks()[0],reader=new MediaStreamTrackProcessor({track}).readable.getReader()
      const d=new OffscreenCanvas(1,1).getContext('2d',{willReadFrequently:true})
      let white=false
      try{while(!done){
        const {value,done:end}=await reader.read()
        if(end)break
        const now=performance.now()
        d.drawImage(value,0,0,value.displayWidth/8,value.displayHeight/8,0,0,1,1)
        value.close()
        const flash=d.getImageData(0,0,1,1).data[0]>190
        if(flash&&!white)arr.push(now)
        white=flash
      }}finally{reader.cancel();track.stop()}
    }
    const original=video.captureStream(),rendered=canvas.captureStream(60)
    const monitors=[watch(original,native),watch(rendered,enhanced)]
    const timer=setInterval(()=>{
      monitor.getFloatTimeDomainData(samples)
      if(samples.some(x=>Math.abs(x)>.035)&&performance.now()-(ticks.at(-1)||0)>250)ticks.push(performance.now())
    },5)
    active=true
    await video.play()
    await new Promise(resolve=>{video.onended=resolve;setTimeout(resolve,18000)})
    active=false;done=true;clearInterval(timer);collect()
    for(const stream of [original,rendered])stream.getTracks().forEach(t=>t.stop())
    video.pause();player.destroy();await audio.close()
    const stats=a=>{
      if(!a.length)return null
      const s=a.slice().sort((a,b)=>a-b)
      return {n:s.length,median:s[Math.floor(.5*s.length)],p95:s[Math.ceil(.95*s.length)-1],max:s.at(-1)}
    }
    const paired=ticks.map(t=>[native.find(x=>Math.abs(x-t)<350),enhanced.find(x=>Math.abs(x-t)<350),t]).filter(([a,b])=>a&&b)
    const sync=stats(paired.map(([a,b])=>Math.abs(b-a)))
    const total=(mode===9||mode===10)?stages.composite.map((v,i)=>v+stages.upload[i]+stages.reconstruction[i]).filter(Number.isFinite):stages.reconstruction
    return {state,mode,gpuTimer:!!ext,native:native.length,enhanced:enhanced.length,clicks:ticks.length,
      sync,paired,stages:Object.fromEntries(Object.entries(stages).map(([k,v])=>[k,stats(v)])),gpuMs:stats(total)}
  },[mode,fs.readFileSync('extension/core_bg.wasm').toString('base64')])
  console.log(result);fs.writeFileSync('target/timing-'+mode+'.json',JSON.stringify(result,null,2))
  assert.equal(result.state.errors.length,0);assert.ok(result.sync?.n>=10)
}finally{await browser.close()}
