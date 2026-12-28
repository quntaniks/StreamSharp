// The YouTube video remains the sole clock. A miss always falls back to
// the current live render, never a previously decoded portrait.
function attachPreview(video,base,enabled){
  const id=new URL(location.href).searchParams.get('v')
  const read=(i,mode)=>chrome.runtime.sendMessage({kind:'preview',id,i,mode})
  const frames=new Map()
  const layer=document.createElement('canvas')
  layer.width=1920;layer.height=1080;layer.hidden=true
  layer.id='streamsharp-cached-nr'
  const ctx=layer.getContext('2d',{alpha:false})
  let meta,mode,closed=false,visible=0
  const reset=()=>{layer.hidden=true}
  const place=()=>{layer.style.cssText=base.style.cssText;layer.style.opacity=mode===7?'0.32':'1'}
  place();base.after(layer)
  for(const name of ['seeking','emptied','error'])video.addEventListener(name,reset)
  function select(next){
    mode=next;place();meta=null;visible=0
    for(const f of frames.values())f.img?.close()
    frames.clear()
    if(next)read(-1,next).then(m=>{
      if(!closed&&mode===next&&m?.fps>0&&m.fps<=60&&m.count>0&&m.start>=0)meta=m
    }).catch(()=>{})
  }
  async function prepare(i){
    const item={};frames.set(i,item)
    try{
      const b64=await read(i,mode)
      if(!b64)throw Error()
      const bytes=Uint8Array.fromBase64?Uint8Array.fromBase64(b64):Uint8Array.from(atob(b64),c=>c.charCodeAt(0))
      const img=await createImageBitmap(new Blob([bytes],{type:'image/jpeg'}))
      if(frames.get(i)!==item)img.close()
      else item.img=img
    }catch{if(frames.get(i)===item)frames.delete(i)}
  }
  base.previewFrame=t=>{
    reset()
    const next=enabled()
    if(next!==mode)select(next)
    if(!meta||closed||!next||video.seeking||t<0)return
    const i=Math.round((t-meta.start)*meta.fps)
    for(const [k,f] of frames)if(k<i-1||k>i+10){f.img?.close();frames.delete(k)}
    for(let k=Math.max(0,i);k<=Math.min(meta.count-1,i+10);k++)if(!frames.has(k))prepare(k)
    const img=frames.get(i)?.img
    if(img){
      ctx.drawImage(img,0,0)
      layer.hidden=false
      visible++
      layer.dataset.frame=String(i)
      return true
    }
  }
  return {place,status:()=>layer.hidden?'':(mode===7?'Cached RealBasicVSR blend':mode===6?'Cached RealBasicVSR':'Cached Veyra NR')+' · '+visible+' frames · ',destroy(){
    closed=true;base.previewFrame=null;layer.remove()
    for(const name of ['seeking','emptied','error'])video.removeEventListener(name,reset)
    for(const f of frames.values())f.img?.close()
    frames.clear()
  }}
}
