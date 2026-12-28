import {chromium} from 'playwright-core'
import fs from 'node:fs'
import path from 'node:path'
import assert from 'node:assert/strict'
const out='target/stability17.jsonl'
const args=['--enable-gpu','--enable-unsafe-extension-debugging','--autoplay-policy=no-user-gesture-required','--disable-background-timer-throttling','--disable-renderer-backgrounding']
const liveSeconds=Number(process.argv[2]||8)
const trials=Number(process.argv[3]||5)
const mode=Number(process.argv[4]||9)
for(let trial=1;trial<=trials;trial++){
 const context=await chromium.launchPersistentContext('',{channel:'chrome',headless:true,chromiumSandbox:true,ignoreDefaultArgs:['--disable-extensions'],args})
 try{
 const session=await context.browser().newBrowserCDPSession()
 const {id}=await session.send('Extensions.loadUnpacked',{path:path.resolve('extension')})
 const page=context.pages()[0]
 const media=['test30.mp4','qa17/foliage/360.mp4','qa17/motion/360.mp4','qa17/pan/reupload.mp4','qa17/face/360.mp4','qa17/shadows/reupload.mp4']
 const failures=[]
 page.on('pageerror',e=>failures.push(e.message))
 await context.route('https://www.youtube.com/**',r=>{
  const p=new URL(r.request().url()).pathname
  if(/^\/[0-5].mp4$/.test(p))return r.fulfill({path:path.resolve('target',media[Number(p[1])]),contentType:'video/mp4'})
  return r.fulfill({contentType:'text/html',body:'<main id="movie_player" style="position:relative"><video class="html5-main-video" style="width:854px;height:480px" src="/0.mp4" muted autoplay loop></video></main>'})
 })
 await page.goto('https://www.youtube.com/watch?v=fixture')
 await page.waitForFunction(()=>document.querySelector('video')?.readyState>=2)
 const popup=await context.newPage()
 await page.bringToFront()
 await popup.goto('chrome-extension://'+id+'/popup.html')
 await popup.waitForTimeout(400)
 const apply=enabled=>popup.evaluate(async ([mode,enabled])=>chrome.tabs.sendMessage(tab,{kind:'streamsharp',config:[65,35,mode,0,enabled]}),[mode,enabled])
 const ready=()=>page.waitForFunction(()=>{
  const c=document.querySelector('#streamsharp-output'),v=document.querySelector('video')
  return c&&!c.hidden&&c.width===1920&&c.height===1080&&!v.seeking&&v.readyState>1
 },null,{timeout:45000})
 const before=await page.evaluate(()=>document.querySelector('video').getVideoPlaybackQuality().droppedVideoFrames)
 const start=Date.now();await apply(1);await ready()
 const initMs=Date.now()-start
 const startupDrops=await page.evaluate(()=>document.querySelector('video').getVideoPlaybackQuality().droppedVideoFrames)-before
 await page.waitForTimeout(1300)
 const metrics=await page.evaluate(async seconds=>{
  const c=document.querySelector('#streamsharp-output'),v=document.querySelector('video')
  const q=v.getVideoPlaybackQuality(),start=performance.now()
  const track=c.captureStream(60).getVideoTracks()[0]
  const reader=new MediaStreamTrackProcessor({track}).readable.getReader()
  let frames=0,callbacks=0,miss=0,stop=false
  function cb(){if(stop)return;callbacks++;if(c.hidden)miss++;v.requestVideoFrameCallback(cb)}
  v.requestVideoFrameCallback(cb)
  const consume=(async()=>{while(!stop){let r=await reader.read();if(r.done)break;r.value.close();frames++}})()
  await new Promise(r=>setTimeout(r,1000*seconds))
  const elapsed=(performance.now()-start)/1000
  stop=true;await reader.cancel();await consume;track.stop()
  const end=v.getVideoPlaybackQuality()
  return {elapsed,frames,callbacks,miss,fps:frames/elapsed,drops:end.droppedVideoFrames-q.droppedVideoFrames,decoded:end.totalVideoFrames-q.totalVideoFrames}
 },liveSeconds)
 let seeks=0,toggles=0,changes=0
 const check=async()=>{
  await ready()
  assert.equal(await page.locator('#streamsharp-output').count(),1)
  const signal=await page.evaluate(()=>{
   const d=document.createElement('canvas');d.width=64;d.height=36
   const g=d.getContext('2d');g.drawImage(document.querySelector('#streamsharp-output'),0,0,64,36)
   return g.getImageData(0,0,64,36).data.some((x,i)=>i%4!==3&&x>20)
  })
  assert.ok(signal,'black canvas')
 }
 if(trial===1){
  for(let i=0;i<20;i++){
    await page.evaluate(t=>{document.querySelector('video').currentTime=t},1+(i*7.2)%32)
    await page.waitForTimeout(120);await check();seeks++
  }
  for(let i=0;i<10;i++){
    await page.evaluate(()=>document.fullscreenElement?document.exitFullscreen():document.querySelector('main').requestFullscreen())
    await page.waitForTimeout(100);await check();toggles++
  }
  for(let i=1;i<=5;i++){
    await page.evaluate(i=>{document.querySelector('video').src='/'+i+'.mp4'},i)
    await page.waitForTimeout(300);await check();changes++
  }
 }
 const status=await popup.evaluate(async()=>(await chrome.tabs.sendMessage(tab,{kind:'streamsharp'})).status)
 const off=Date.now();await apply(0)
 assert.equal(await page.locator('#streamsharp-output').count(),0)
 const record={trial,mode,initMs,startupDrops,metrics,seeks,toggles,changes,status,disableMs:Date.now()-off,failures}
 console.log(record);fs.appendFileSync(out,JSON.stringify(record)+'\n')
 }finally{await context.close()}
}
