chrome.runtime.onMessage.addListener((m,s,reply)=>{
 if(m.kind!=='trt-key'||!s.tab||!(s.url?.startsWith('https://www.youtube.com/watch?')||[chrome.runtime.getURL('trt-frame.html'),chrome.runtime.getURL('trt-frame.html')+'#detail'].includes(s.url)))return
 fetch(chrome.runtime.getURL('trt-key.js')).then(r=>r.text())
  .then(source=>reply(source.match(/streamSharpKey='([0-9a-f]{32})'/)?.[1]||null),()=>reply(null))
 return true
})
chrome.runtime.onMessage.addListener((m,s,reply)=>{
 if(m.kind!=='liveChunk'||!s.url?.startsWith('https://www.youtube.com/watch?')||!s.tab||!(/^[a-f0-9]{32}$/.test(m.key)))return
 fetch('http://127.0.0.1:48737/'+m.key,{method:'POST',body:Uint8Array.from(atob(m.data),c=>c.charCodeAt(0)),headers:{'Content-Type':'video/webm'},signal:AbortSignal.timeout(4000),redirect:'error'}).then(r=>reply(r.ok),()=>reply(false))
 return true
})
// Only the extension reads these optional local files. Never expose them
// as web-accessible resources or accept a URL supplied by a page.
chrome.runtime.onMessage.addListener((m,s,reply)=>{
  if(m.kind!=='preview'||!s.tab||!s.url?.startsWith('https://www.youtube.com/watch?'))return
  const id=new URL(s.url).searchParams.get('v')
  if(!id||!/^[a-zA-Z0-9_-]{11}$/.test(id)||id!==m.id)return
  const file=m.i===-1?'index.json':Number.isSafeInteger(m.i)&&m.i>=0?m.i+'.jpg':null
  if(!file)return
  const dir=(m.mode===6||m.mode===7)?'realbasicvsr/':'previews/'
  fetch(chrome.runtime.getURL(dir+id+'/'+file)).then(async r=>{
    if(!r.ok)throw Error()
    if(m.i===-1)return r.json()
    const bytes=new Uint8Array(await r.arrayBuffer())
    let raw=''
    for(let k=0;k<bytes.length;k+=16384)raw+=String.fromCharCode(...bytes.subarray(k,k+16384))
    return btoa(raw)
  }).then(reply,()=>reply(null))
  return true
})
