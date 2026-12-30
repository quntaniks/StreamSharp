import {chromium} from 'playwright-core'
import path from 'node:path'
import fs from 'node:fs'
import {spawn} from 'node:child_process'
fs.mkdirSync('target/qa30',{recursive:true})
const fixture=process.argv.includes('fixture')
const host=spawn('target/trtbin/release/streamsharp-trt.exe',['detail'],{windowsHide:true,stdio:['ignore','pipe','inherit']})
let ctx
try {
 await new Promise((resolve,reject)=>{
   const timer=setTimeout(()=>reject(Error('Host failed to start')),45000)
   host.stdout.on('data',buf=>{process.stdout.write(buf);if(buf.toString().includes('ready on loopback')){clearTimeout(timer);resolve()}})
   host.once('exit',code=>{clearTimeout(timer);reject(Error('Host exit '+code))})
 })
 ctx=await chromium.launchPersistentContext('',{channel:'chrome',chromiumSandbox:true,headless:true,ignoreDefaultArgs:['--disable-extensions'],args:['--disable-direct-composition','--disable-accelerated-video-decode','--enable-gpu','--enable-unsafe-extension-debugging','--autoplay-policy=no-user-gesture-required','--disable-background-timer-throttling','--disable-renderer-backgrounding']})
 const session=await ctx.browser().newBrowserCDPSession()
 const {gpu}=await session.send('SystemInfo.getInfo')
 const dc=gpu.auxAttributes.directComposition,decode=gpu.featureStatus.video_decode
 console.log('DirectComposition:',dc,'video decode:',decode,gpu.auxAttributes.glRenderer)
 if(dc!==false||!decode?.includes('disabled'))throw Error('Cannot verify VSR path disabled')
 const {id}=await session.send('Extensions.loadUnpacked',{path:path.resolve('extension')})
 const page=ctx.pages()[0];page.setDefaultTimeout(15000)
 page.on('pageerror',e=>console.log(e.message.slice(0,150)))
 if(fixture) await ctx.route('https://www.youtube.com/**',r=>r.request().url().endsWith('studio.mp4')?
  r.fulfill({path:path.resolve('target/studio28.mp4'),contentType:'video/mp4'}):
  r.fulfill({contentType:'text/html',body:'<main id="movie_player" style="position:relative"><video autoplay muted loop width="1280" height="720" class="html5-main-video" src="/studio.mp4"></video></main>'}))
 await page.goto(fixture?'https://www.youtube.com/watch?v=studio28':'https://www.youtube.com/watch?v=aqz-KE-bpKQ&t=120s',{waitUntil:'domcontentloaded',timeout:30000})
 console.log('Title',await page.title())
 if(!fixture) {
   await page.waitForFunction(()=>document.querySelector('video')?.readyState>=2,null,{timeout:30000})
   await page.evaluate(()=>{const p=document.querySelector('#movie_player');p.setPlaybackQualityRange?.('medium','medium');p.setPlaybackQuality?.('medium')})
 }
 await page.waitForFunction(()=>document.querySelector('video')?.videoWidth===640,null,{timeout:20000})
 console.log(await page.evaluate(()=>{const v=document.querySelector('video');v.muted=true;v.play();return [v.videoWidth,v.duration,v.currentTime]}))
 const popup=await ctx.newPage()
 await page.bringToFront()
 await popup.goto('chrome-extension://'+id+'/popup.html')
 await popup.waitForTimeout(500)
 await popup.selectOption('#mode','18');await popup.waitForTimeout(250);await popup.click('#enabled')
 await popup.waitForTimeout(1200)
 console.log('popup',await popup.textContent('#status'))
 await page.waitForFunction(()=>document.querySelector('#streamsharp-output')?.hidden===false,null,{timeout:9000})
 const index=process.argv.indexOf('--capture')
 if(fixture&&index!==-1){
   const {captureStudio}=await import('./live-capture.mjs')
   await captureStudio(page,popup,process.argv[index+1]||'candidate')
 }else{ const rate=1
 await page.evaluate(rate=>document.querySelector('video').playbackRate=rate,rate)
 await page.waitForTimeout(700)
 const res=await page.evaluate(async()=>{
   const v=document.querySelector('video'),c=document.querySelector('#streamsharp-output')
   const start=performance.now(),q=v.getVideoPlaybackQuality(),audio=v.webkitAudioDecodedByteCount
   let count=0,stopped=false
   const onframe=()=>{if(!stopped){count++;v.requestVideoFrameCallback(onframe)}}
   v.requestVideoFrameCallback(onframe)
   const a=[],delay=[],rtt=[], neural=Number(c.dataset.enhanced||0)
   const obs=new MutationObserver(()=>{a.push(performance.now());delay.push(Number(c.dataset.latency));rtt.push(Number(c.dataset.roundTrip))})
   obs.observe(c,{attributes:true,attributeFilter:['data-frames']})
   const track=c.captureStream(60).getVideoTracks()[0],reader=new MediaStreamTrackProcessor({track}).readable.getReader()
   const frames=[]
   const read=async()=>{while(!stopped){const {value,done}=await reader.read();if(done)break;frames.push(value.timestamp);value.close()}}
   const job=read()
   await new Promise(r=>setTimeout(r,10000))
   const seconds=(performance.now()-start)/1000
   obs.disconnect();stopped=true;await reader.cancel();track.stop();await job
   const p=delay.sort((a,b)=>a-b)
   rtt.sort((a,b)=>a-b)
   return {connections:+c.dataset.connections,issue:c.dataset.lastIssue,roundTripMedian:rtt[rtt.length>>1],roundTrip95:rtt[Math.floor(rtt.length*.95)],neuralDraws:Number(c.dataset.enhanced||0)-neural,seconds,sourceWidth:v.videoWidth,sourceHeight:v.videoHeight,sourceFPS:count/seconds,presented:a.length,drawFPS:a.length/seconds,capturedFPS:frames.length/seconds,canvas:[c.width,c.height],drops:v.getVideoPlaybackQuality().droppedVideoFrames-q.droppedVideoFrames,latencyMedian:p[p.length>>1],latency95:p[Math.floor(.95*p.length)],audioBytes:v.webkitAudioDecodedByteCount-audio,hidden:c.hidden}
 })
 Object.assign(res,{directComposition:dc,videoDecode:decode,renderer:gpu.auxAttributes.glRenderer})
 console.log(res,await popup.textContent('#status'))
 fs.writeFileSync('target/'+(fixture?'studio':'native'+rate)+'-live30.json',JSON.stringify(res,null,2))
 if(res.connections!==1||res.sourceWidth!==640||res.sourceHeight!==360||res.neuralDraws<res.presented*.8||res.hidden||res.canvas.join('x')!=='1920x1080'||res.drawFPS<res.sourceFPS*.95||res.capturedFPS<res.sourceFPS*.92)throw Error('Live playback regression')
}
 if(!fixture){
    await popup.check('#compare')
    await page.waitForSelector('#streamsharp-comparison button',{state:'visible'})
    await page.evaluate(()=>document.querySelector('video').pause())
    await popup.waitForFunction(()=>document.querySelector('#status').textContent.includes('detail ready'))
    await page.locator('#movie_player').screenshot({path:'target/qa30/youtube-paused.png'})
    console.log('PASS public YouTube paused split')
 }
} finally {await ctx?.close();host.kill()}
