const $=id=>document.getElementById(id)
let tab, pending
const config=()=>[+$('sharp').value,+$('clean').value,+$('mode').value,$('compare').checked?+$('split').value:0,+$('enabled').checked]
function paint(){
  const trt=$('mode').value==='13'
  $('sharp').disabled=$('compare').disabled=trt
  if(trt)$('compare').checked=false
  const reupload=['9','10','11','12','13'].includes($('mode').value)
  $('clean').disabled=reupload
  $('s').value=$('sharp').value+'%'
  $('c').value=reupload?'Automatic':$('clean').value+'%'
  $('split').hidden=!$('compare').checked
}
function restore([a,b,m,s,e]){
  $('sharp').value=a;$('clean').value=b;$('mode').value=m
  $('compare').checked=!!s;$('split').value=s||50;$('enabled').checked=!!e
  paint()
}
async function sync(read=false){
  try{
    const result=await chrome.tabs.sendMessage(tab,{kind:'streamsharp',config:read?null:config()})
    $('status').textContent=result.status
    if(read || !result.config[4])restore(result.config)
  }catch{
    $('status').textContent='Open or refresh a YouTube watch page first.'
    $('enabled').checked=false
  }
}
document.oninput=()=>{paint();clearTimeout(pending);pending=setTimeout(()=>sync(),40)}
$('import').onclick=async()=>{
  try{
    const r=await fetch('http://127.0.0.1:48736/preset',{signal:AbortSignal.timeout(1500),cache:'no-store'})
    const values=await r.json()
    if(!Array.isArray(values)||values.length!==3||!values.every((n,i)=>Number.isInteger(n)&&n>=0&&n<=(i===2?1:100)))throw Error()
    restore([...values,...config().slice(3)])
    await sync()
    $('note').textContent='Desktop settings copied.'
  }catch{$('note').textContent='Start StreamSharp on this computer and retry.'}
}
paint()
chrome.tabs.query({active:true,currentWindow:true}).then(([active])=>{tab=active.id;sync(true)})
$('nrClip').onclick=async()=>{
 try{const r=await chrome.tabs.sendMessage(tab,{kind:'streamsharp',nrClip:true});$('note').textContent=r.status}
 catch{$('note').textContent='Refresh the YouTube watch page and try again.'}
}
$('live').onclick=async()=>{
 try{const r=await chrome.tabs.sendMessage(tab,{kind:'streamsharp',live:true});$('note').textContent=r.status}
 catch{$('note').textContent='Refresh YouTube and restart the live helper.'}
}
