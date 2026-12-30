// Real extension and GPU, private profile with local YouTube-shaped fixtures.
// Run with the launcher's Python environment. Browser tests must own both loopback ports.
import assert from 'node:assert/strict'
import {chromium} from 'playwright-core'
import {spawn} from 'node:child_process'
import path from 'node:path'
import fs from 'node:fs'
const results=[],hosts=[]
let context
async function start(mode){
 const proc=spawn('target/trtbin/release/streamsharp-trt.exe',[mode],{windowsHide:true,stdio:['ignore','pipe','inherit']})
 hosts.push(proc)
 await new Promise((resolve,reject)=>{
  const timer=setTimeout(()=>reject(Error('Timeout starting '+mode)),45000)
  proc.stdout.on('data',line=>{if(line.toString().includes('ready on loopback')){clearTimeout(timer);resolve()}})
  proc.once('exit',code=>{clearTimeout(timer);reject(Error(mode+' ended '+code))})
 })
 return proc
}
async function test(name,run){
 try{await run();console.log('PASS',name);results.push({name,pass:true})}
 catch(error){console.error('FAIL',name,error.message);results.push({name,pass:false,error:String(error)});process.exitCode=1}
}
try{
 context=await chromium.launchPersistentContext('',{channel:'chrome',headless:true,chromiumSandbox:true,ignoreDefaultArgs:['--disable-extensions'],args:['--enable-gpu','--enable-unsafe-extension-debugging','--autoplay-policy=no-user-gesture-required','--disable-background-timer-throttling','--disable-renderer-backgrounding']})
 const session=await context.browser().newBrowserCDPSession()
 const {id}=await session.send('Extensions.loadUnpacked',{path:path.resolve('extension')})
 const files={'/studio.mp4':'target/studio28.mp4','/sd.mp4':'target/qa28/sample480.mp4','/motion.mp4':'target/qa17/motion/360.mp4','/flash.mp4':'target/flash17.mp4'}
 await context.route('https://www.youtube.com/**',r=>{
  const file=files[new URL(r.request().url()).pathname]
  return r.fulfill(file?{path:path.resolve(file),contentType:'video/mp4'}:{contentType:'text/html',body:'<main id="movie_player" style="position:relative"><video class="html5-main-video" autoplay muted loop width="960" height="540" src="/studio.mp4"></video></main>'})
 })
 const page=context.pages()[0],errors=[]
 page.setDefaultTimeout(10000)
 page.on('pageerror',e=>errors.push(e.message))
 await page.goto('https://www.youtube.com/watch?v=StreamTest1')
 const popup=await context.newPage()
 await page.bringToFront()
 await popup.goto('chrome-extension://'+id+'/popup.html')
 await popup.waitForTimeout(400)
 const toggle=(mode,on=1)=>popup.evaluate(([mode,on])=>chrome.tabs.sendMessage(tab,{kind:'streamsharp',config:[65,35,mode,0,on]}),[mode,on])
 const setSource=async file=>{
  await page.evaluate(file=>{const v=document.querySelector('video');v.src='/'+file+'.mp4';return v.play()},file)
  await page.waitForFunction(()=>document.querySelector('video').readyState>=2)
 }
 const ready=async()=>page.waitForFunction(()=>{
  const c=document.querySelector('#streamsharp-output')
  return c&&!c.hidden&&c.width===1920&&c.height===1080&&!document.querySelector('video').seeking
 },null,{timeout:18000})
 const signal=async()=>{
  await ready()
  const signal=await page.evaluate(async()=>{
   const c=document.querySelector('#streamsharp-output')
   const track=c.captureStream(60).getVideoTracks()[0]
   const reader=new MediaStreamTrackProcessor({track}).readable.getReader()
   const temp=new OffscreenCanvas(64,36),g=temp.getContext('2d',{willReadFrequently:true})
   try{
    const timestamps=[]
    for(let i=0;i<3;i++){
     const {value}=await Promise.race([reader.read(),new Promise((_,reject)=>setTimeout(()=>reject(Error('no new frames')),2500))])
     g.drawImage(value,0,0,64,36);timestamps.push(value.timestamp);value.close()
    }
    const data=g.getImageData(0,0,64,36).data
    return timestamps[2]>timestamps[0]&&data.some((v,i)=>i%4!==3&&v>32)
   }finally{await reader.cancel();track.stop()}
  })
  assert.ok(signal,'No moving non-black output')
  assert.equal(await page.locator('#streamsharp-output').count(),1)
 }
 const off=async mode=>{await toggle(mode,0);assert.equal(await page.locator('#streamsharp-output').count(),0)}
 const modes=await popup.locator('#mode option').evaluateAll(nodes=>nodes.map(n=>Number(n.value)).sort((a,b)=>a-b))
 for(const mode of modes.filter(n=>n!==18)){
  let server
  await test('Mode '+mode+([2,6,7].includes(mode)?' cache-miss fallback':''),async()=>{
   if(mode===13)server=await start('serve')
   if(mode===14)await setSource('sd')
   if(mode===15)await setSource('studio')
   await toggle(mode);await signal()
  })
  await off(mode);server?.kill()
 }
 const host=await start('detail')
 await test('Mode 18',async()=>{await setSource('studio');await toggle(18);await signal()})
 await test('Pause and resume',async()=>{
  await page.evaluate(()=>document.querySelector('video').pause())
  await page.waitForTimeout(350)
  const stamp=()=>page.locator('#streamsharp-output').getAttribute('data-frames')
  const first=await stamp();await page.waitForTimeout(300);assert.equal(await stamp(),first)
  await page.evaluate(()=>document.querySelector('video').play());await signal()
 })
 await test('Seek and change rate',async()=>{
  for(const sec of [13,1,16,5]){
   await page.evaluate(sec=>{const v=document.querySelector('video');v.currentTime=sec;v.playbackRate=sec>10?1.25:1},sec)
   await signal()
   assert.ok(await page.evaluate(()=>Math.abs(document.querySelector('video').currentTime-Number(document.querySelector('#streamsharp-output').dataset.mediaTime))<.2))
  }
 })
 await test('Fullscreen and exit',async()=>{
  await page.evaluate(()=>document.querySelector('main').requestFullscreen());await signal()
  await page.evaluate(()=>document.exitFullscreen());await signal()
 })
 await test('Source change, wrong size, recovery',async()=>{
  await setSource('sd');await page.waitForTimeout(300)
  assert.ok(await page.locator('#streamsharp-output').isHidden())
  await setSource('motion');await signal()
 })
 await test('Switch to Motion 3x and back',async()=>{await toggle(17);await signal();await toggle(18);await signal()})
 await test('Ad fallback and reactivation',async()=>{
  await page.evaluate(()=>document.querySelector('main').classList.add('ad-showing'))
  await page.waitForTimeout(700);assert.equal(await page.locator('#streamsharp-output').count(),0)
  await page.evaluate(()=>document.querySelector('main').classList.remove('ad-showing'))
  await toggle(18);await signal()
 })
 await test('Companion disconnect returns to playing original',async()=>{
  host.kill();await page.waitForTimeout(800)
  assert.ok(await page.locator('#streamsharp-output').isHidden())
  const position=()=>page.evaluate(()=>document.querySelector('video').currentTime)
  const t=await position();await page.waitForTimeout(350);assert.notEqual(await position(),t)
  await off(18)
 })
 await test('No uncaught page errors',async()=>assert.deepEqual(errors,[]))
}finally{
 await context?.close()
 for(const host of hosts)if(!host.killed)host.kill()
 fs.writeFileSync('target/qa28/matrix.json',JSON.stringify(results,null,2))
}
