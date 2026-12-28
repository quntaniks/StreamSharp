import {chromium} from 'playwright-core'
import {spawn} from 'node:child_process'
import {once} from 'node:events'
import path from 'node:path'
import assert from 'node:assert/strict'
const ext=path.resolve('extension')
const proc=spawn('target/release/streamsharp.exe',['--test-server'],{windowsHide:true})
let ctx
try{
const [line]=await once(proc.stdout,'data')
await fetch(line.toString().trim()+'pulse/82,19,1',{method:'POST',headers:{origin:'http://127.0.0.1:48736'}})
ctx=await chromium.launchPersistentContext('',{channel:'chrome',headless:true,ignoreDefaultArgs:['--disable-extensions'],args:['--enable-gpu','--enable-unsafe-extension-debugging','--autoplay-policy=no-user-gesture-required']})
const session=await ctx.browser().newBrowserCDPSession()
const {id}=await session.send('Extensions.loadUnpacked',{path:ext})
console.log('Extension loaded in temporary profile',id)
const page=ctx.pages()[0]
page.on('pageerror',e=>console.log(e.message))
page.on('console',m=>{if(m.type()==='error') console.log(m.text().slice(0,160))})
const live=process.argv.includes('--live'); if(!live) await ctx.route('https://www.youtube.com/**',r=>r.request().url().endsWith('lake.mp4')?
 r.fulfill({path:path.resolve('ui/lake.mp4'),contentType:'video/mp4'}):
 r.fulfill({contentType:'text/html',body:'<main id="movie_player" style="position:relative"><video muted autoplay loop style="width:854px;height:480px" class="html5-main-video" src="/lake.mp4"></video></main>'}))
await page.goto(live?'https://www.youtube.com/watch?v=jNQXAC9IVRw':'https://www.youtube.com/watch?v=fixture',{waitUntil:'domcontentloaded',timeout:18000});if(live){await page.waitForTimeout(4500);console.log(await page.title(),await page.evaluate(()=>[document.querySelector('video')?.readyState,document.querySelector('video')?.videoWidth,document.querySelector('.ytp-error-content-wrap')?.innerText?.slice(0,90)]))}
await page.waitForFunction(()=>document.querySelector('video')?.readyState>=2,null,{timeout:7000})
const popup=await ctx.newPage()
await page.bringToFront()
await popup.goto('chrome-extension://'+id+'/popup.html')
await popup.waitForTimeout(400)
console.log(await popup.locator('body').innerText())
await popup.click('#import'); await popup.waitForTimeout(500)
console.log(await popup.locator('#note').innerText())
assert.equal(await popup.inputValue('#sharp'),'82')
await popup.click('#enabled')
await page.waitForTimeout(1000)
console.log(await popup.locator('#status').innerText())
// Native playback remains visible during asynchronous shader compilation.
await page.locator('#streamsharp-output').waitFor({timeout:30000})
const result=await page.evaluate(()=>{
 const c=document.createElement('canvas');c.width=120;c.height=80
 const d=c.getContext('2d');d.drawImage(document.querySelector('#streamsharp-output'),0,0,120,80)
 return [document.querySelector('#streamsharp-output').width,d.getImageData(0,0,120,80).data.reduce((n,v,i)=>n+(i%4===3?0:v),0)]
})
console.log(result)
const shape=await page.evaluate(()=>{
  const v=document.querySelector('video.html5-main-video'), c=document.querySelector('#streamsharp-output')
  const a=v.getBoundingClientRect(),b=c.getBoundingClientRect()
  return [v.videoWidth,v.videoHeight,c.width,c.height,Math.abs(a.left-b.left),Math.abs(a.top-b.top),v.currentTime]
})
console.log('Source, output, positioning error, time',shape)
assert.ok(Math.abs(shape[0]/shape[1]-shape[2]/shape[3])<0.005)
assert.ok(shape[4]<2 && shape[5]<2)
assert.equal(shape[3],1080)
if(!live)assert.equal(result[0],1920)
assert.ok(result[1]>100000)
await popup.click('#compare')
await popup.locator('#split').fill('30')
await page.waitForTimeout(180)
if(!live)await page.evaluate(()=>document.querySelector('main').classList.add('ad-showing'));else await popup.click('#enabled')
await page.waitForTimeout(600)
assert.equal(await page.locator('#streamsharp-output').count(),0)
console.log('Extension tests passed')
}finally{await ctx?.close();proc.kill()}



