import assert from 'node:assert/strict'
import {chromium} from 'playwright-core'
import path from 'node:path'
import fs from 'node:fs'
import {spawn} from 'node:child_process'
fs.mkdirSync('target/qa30',{recursive:true})
const mismatch=process.argv.includes('mismatch')
let extension=path.resolve('extension')
if(mismatch){
  const dir=fs.mkdtempSync('target/qa30/unpaired-')
  for(const entry of fs.readdirSync(extension,{withFileTypes:true})){
    if(entry.isFile()&&entry.name!=='trt-key.js')fs.copyFileSync(path.join(extension,entry.name),path.join(dir,entry.name))
  }
  fs.writeFileSync(path.join(dir,'trt-key.js'),"globalThis.streamSharpKey='00000000000000000000000000000000'")
  extension=path.resolve(dir)
}
const start=()=>spawn('target/trtbin/release/streamsharp-trt.exe',['detail'],{windowsHide:true,stdio:['ignore','pipe','inherit']})
let host=start(),ctx
try {
 await new Promise((resolve,reject)=>{
   const timer=setTimeout(()=>reject(Error('Host failed to start')),45000)
   host.stdout.on('data',buf=>{process.stdout.write(buf);if(buf.toString().includes('ready on loopback')){clearTimeout(timer);resolve()}})
   host.once('exit',code=>{clearTimeout(timer);reject(Error('Host exit '+code))})
 })
 ctx=await chromium.launchPersistentContext('',{channel:'chrome',chromiumSandbox:true,headless:true,ignoreDefaultArgs:['--disable-extensions'],args:['--disable-direct-composition','--disable-accelerated-video-decode','--enable-gpu','--enable-unsafe-extension-debugging','--autoplay-policy=no-user-gesture-required','--disable-background-timer-throttling','--disable-renderer-backgrounding']})
 const session=await ctx.browser().newBrowserCDPSession()
 const {id}=await session.send('Extensions.loadUnpacked',{path:extension})
 const page=ctx.pages()[0];page.setDefaultTimeout(15000)
 page.on('pageerror',e=>console.log(e.message.slice(0,150)))
 await ctx.route('https://www.youtube.com/**',r=>r.request().url().endsWith('studio.mp4')?
  r.fulfill({path:path.resolve('target/studio28.mp4'),contentType:'video/mp4'}):
  r.fulfill({contentType:'text/html',body:'<body style="margin:0"><main id="movie_player" style="position:relative"><video autoplay muted loop width="1280" height="720" class="html5-main-video" src="/studio.mp4"></video></main>'}))
 await page.goto('https://www.youtube.com/watch?v=studio28',{waitUntil:'domcontentloaded'})
 await page.waitForFunction(()=>document.querySelector('video')?.videoWidth===640,null,{timeout:20000})
 console.log(await page.evaluate(()=>{const v=document.querySelector('video');v.muted=true;return [v.videoWidth,v.duration,v.currentTime]}))
 await page.evaluate(async()=>{const v=document.querySelector('video');v.pause();v.src=URL.createObjectURL(await (await fetch('/studio.mp4')).blob());await new Promise(r=>v.onloadeddata=r);v.pause();v.currentTime=1.67})
 const popup=await ctx.newPage()
 await page.bringToFront()
 await popup.goto('chrome-extension://'+id+'/popup.html')
 await popup.waitForTimeout(500)
 const status=()=>popup.textContent('#status')
 const waitStatus=async text=>{await popup.waitForFunction(text=>document.querySelector('#status').textContent.includes(text),text,{timeout:23000});console.log('PASS',await status())}
 await popup.selectOption('#mode','18')
 await popup.check('#compare')
 await popup.check('#enabled')
 if(mismatch){
   await waitStatus('Pairing mismatch')
   assert.ok(await popup.isVisible('#retry'))
   assert.ok(await page.locator('#streamsharp-output').isHidden())
 }else{
 await waitStatus('detail ready')
 const canvas=page.locator('#streamsharp-output'),layer=page.locator('#streamsharp-comparison')
 const handle=layer.getByRole('slider')
 await handle.waitFor({state:'visible'})
 assert.equal(await canvas.getAttribute('data-reference'),'yes')
 const stamp=()=>page.evaluate(()=>document.querySelector('video').currentTime)
 const fixed=await stamp()
 await page.locator('main').screenshot({path:'target/qa30/paused.png'})
 await popup.locator('body').screenshot({path:'target/qa30/popup.png'})
 await popup.locator('#split').fill('38')
 await page.waitForFunction(()=>document.querySelector('[role=slider]').getAttribute('aria-valuenow')==='38')
 const box=await handle.boundingBox()
 await page.mouse.move(box.x+box.width/2,box.y+box.height/2)
 await page.mouse.down();await page.mouse.move(780,350,{steps:8});await page.mouse.up()
 const value=+(await handle.getAttribute('aria-valuenow'))
 assert.ok(value>=60&&value<=62)
 await handle.press('ArrowLeft')
 assert.equal(+(await handle.getAttribute('aria-valuenow')),value-1)
 assert.equal(await stamp(),fixed)
 await page.locator('main').screenshot({path:'target/qa30/moved.png'})
 await page.evaluate(()=>document.querySelector('video').currentTime=2.5)
 await page.waitForTimeout(700)
 console.log('after seek',await stamp(),await status(),await canvas.evaluate(c=>({...c.dataset,hidden:c.hidden})))
 await page.waitForFunction(()=>{const c=document.querySelector('#streamsharp-output');return !c.hidden&&c.dataset.reference==='yes'&&Math.abs(+c.dataset.mediaTime-2.5)<.04})
 console.log('PASS paused activation, pointer, keyboard, slider, seek and real neural refresh')
 await page.evaluate(()=>document.querySelector('video').play())
 await page.waitForTimeout(800)
 await page.locator('main').screenshot({path:'target/qa30/playing.png'})
 const other=await ctx.newPage()
 await other.goto('https://www.youtube.com/watch?v=second')
 await other.waitForFunction(()=>document.querySelector('video').readyState>=2)
 await popup.evaluate(async()=>{const a=await chrome.tabs.query({});const second=a.find(t=>t.id!==tab&&t.id!==undefined&&t.id!==0&&t.id!==-1&&t.active);if(!second)throw Error('No second tab');window.tab2=second.id;await chrome.tabs.sendMessage(tab2,{kind:'streamsharp',config:[65,35,18,50,1]})})
 await popup.waitForFunction(async()=> (await chrome.tabs.sendMessage(tab2,{kind:'streamsharp'})).status.includes('busy'))
 await popup.evaluate(()=>chrome.tabs.sendMessage(tab2,{kind:'streamsharp',config:[65,35,18,0,0]}))
 await other.close();await page.bringToFront()
 console.log('PASS busy second session')
 host.kill()
 await waitStatus('Retrying')
 assert.ok(await layer.isHidden())
 assert.ok(await canvas.isHidden())
 host=start()
 await waitStatus('rendering')
 await popup.uncheck('#compare')
 await layer.waitFor({state:'hidden'})
 console.log('PASS recovery on companion restart and compare off')
 }
} finally {await ctx?.close();host.kill()}
