const $=id=>document.getElementById(id)
let tab, pending
const config=()=>[+$('sharp').value,+$('clean').value,+$('mode').value,$('compare').checked?+$('split').value:0,+$('enabled').checked]
function paint(){
  const trt=['13','14','15','16','17','18'].includes($('mode').value)
  $('sharp').disabled=trt
  $('compare').disabled=trt&&$('mode').value!=='18'
  if($('compare').disabled)$('compare').checked=false
  const reupload=['9','10','11','12','13','14','15','16','17','18'].includes($('mode').value)
  $('clean').disabled=reupload
  $('s').value=$('sharp').value+'%'
  $('c').value=reupload?'Automatic':$('clean').value+'%'
  $('comparison').hidden=!$('compare').checked
  $('position').value=$('split').value+'%'
  $('mode').title=$('mode').selectedOptions[0]?.textContent||''
}
function restore([a,b,m,s,e]){
  $('sharp').value=a;$('clean').value=b;$('mode').value=m
  $('compare').checked=!!s;$('split').value=s||50;$('enabled').checked=!!e
  paint()
}
function show(result){
  $('status').textContent=result.status
  $('status').classList.toggle('issue',!!result.issue)
  $('retry').hidden=!result.issue||!result.config[4]||![13,18].includes(result.config[2])
}
async function sync(read=false,retry=false){
  try{
    const result=await chrome.tabs.sendMessage(tab,{kind:'streamsharp',retry,config:read?null:config()})
    show(result)
    if(read || !result.config[4])restore(result.config)
  }catch{
    $('status').textContent='Open or refresh a YouTube watch page first.'
    $('enabled').checked=false
  }
}
let editing=false,revision=0
document.oninput=()=>{
  const rev=++revision
  editing=true;paint();clearTimeout(pending)
  pending=setTimeout(async()=>{await sync();if(rev===revision)editing=false},30)
}
$('retry').onclick=()=>sync(false,true)
// Poll only while this popup is open. Never send stale controls during a status read.
setInterval(async()=>{
  if(!tab||editing||!$('enabled').checked)return
  const rev=revision
  try{
    const result=await chrome.tabs.sendMessage(tab,{kind:'streamsharp'})
    if(editing||rev!==revision)return
    show(result)
    if(!result.config[4])restore(result.config)
    else if(result.config[3]&&document.activeElement!==$('split')){
      $('split').value=result.config[3];paint()
    }
  }catch{$('status').textContent='Tab unavailable. Refresh YouTube and reopen StreamSharp.'}
},400)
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
