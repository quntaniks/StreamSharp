import {chromium} from 'playwright-core'
import {spawn} from 'node:child_process'
import {once} from 'node:events'
import assert from 'node:assert/strict'
import path from 'node:path'
const proc=spawn('target/release/streamsharp.exe',['--test-server'],{windowsHide:true})
let browser
try{
const [data]=await once(proc.stdout,'data')
const url=data.toString().trim()
assert.ok(url.startsWith('http://127.0.0.1:48736/'))
browser=await chromium.launch({channel:'chrome',chromiumSandbox:true,headless:true,args:['--enable-gpu','--autoplay-policy=no-user-gesture-required']})
const p=await browser.newPage({viewport:{width:1280,height:800}})
p.on('pageerror',e=>console.error(e));p.on('console',m=>{if(['error','warning'].includes(m.type())) console.log(m.text().slice(0,260))})
p.on('requestfailed',r=>console.log(r.url(),r.failure()));await p.goto(url)
await p.waitForFunction(()=>document.querySelector('#backend').textContent==='Cinema 0.8',null,{timeout:10000}); await p.waitForTimeout(1800)
console.log(await p.locator('body').innerText())
await p.screenshot({path:'../desktop.png'})
const gpu=await p.evaluate(()=>{let g=document.querySelector('canvas').getContext('webgl2');return g?.getParameter(g.getExtension('WEBGL_debug_renderer_info').UNMASKED_RENDERER_WEBGL)})
console.log(gpu)
async function pixels(){return p.evaluate(()=>{
 const c=document.createElement('canvas');c.width=160;c.height=90
 const cx=c.getContext('2d');cx.drawImage(document.querySelector('#output'),0,0,160,90)
 const px=cx.getImageData(0,0,160,90).data
 return px.reduce((a,b,i)=>i%4===3?a:a+b,0)
})}
const a=await pixels()
await p.waitForTimeout(600)
const b=await pixels()
console.log('color sums',a,b)
assert.ok(a>100000&&a!==b)
await p.click('#play')
await p.click('#compare')
await p.locator('#wipe').fill('30')
await p.locator('#sharp').fill('76')
await p.click('#light')
await p.waitForTimeout(400)
assert.deepEqual(await (await fetch('http://127.0.0.1:48736/preset')).json(),[76,35,0])
await p.click('#enabled')
assert.ok(await p.locator('canvas').isHidden())
await p.click('#reset')
await p.locator('#file').setInputFiles(path.resolve('ui/lake.mp4'))
await p.waitForTimeout(550)
assert.equal(await p.locator('h1').innerText(),'lake.mp4')
assert.ok(await pixels()>100000)
await p.evaluate(()=>{document.getElementById('video').currentTime=4})
await p.waitForTimeout(300)
assert.ok(await pixels()>100000)
if(process.argv[2]){
  await p.locator('#file').setInputFiles(path.resolve(process.argv[2]))
  await p.waitForTimeout(850)
  console.log('Playback sample',await p.evaluate(async(seconds)=>{
    const v=document.getElementById('video'), c=document.getElementById('output')
    const get=()=>[v.currentTime,v.getVideoPlaybackQuality().droppedVideoFrames,v.getVideoPlaybackQuality().totalVideoFrames]
    const before=get(),rates=[]
    for(let i=0;i<seconds;i++){await new Promise(r=>setTimeout(r,1000));rates.push(document.querySelector('#fps').textContent)}
    return {processor:document.querySelector('#backend').textContent,source:[v.videoWidth,v.videoHeight],output:[c.width,c.height],before,after:get(),rates}
  },Number(process.argv[3]||5)))
  assert.ok(await pixels()>100000)
}
await p.goto(url+'?cpu')
await p.waitForTimeout(1500)
console.log('Forced CPU path',await p.locator('#backend').innerText(),await p.locator('#size').innerText())
assert.equal(await p.locator('#backend').innerText(),'CPU')
assert.ok(await pixels()>100000)
console.log('Player tests passed')
} finally {await browser?.close();proc.kill()}



