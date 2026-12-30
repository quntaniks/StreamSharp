// The WebGL canvas draws both sides. This layer adds accessible controls only.
globalThis.liveComparison=(canvas,onChange)=>{
  const layer=document.createElement('div')
  layer.id='streamsharp-comparison'
  layer.style.cssText='position:absolute;inset:0;pointer-events:none;z-index:10;overflow:hidden;display:none;font:700 13px/1.2 system-ui,sans-serif;color:white'
  const label=(side,text,color)=>{
    const tag=document.createElement('span')
    tag.textContent=text
    tag.style.cssText='position:absolute;top:5%;'+side+':2%;padding:7px 10px;background:#101319ed;border-radius:5px;letter-spacing:.4px;box-shadow:0 2px 8px #0006;border-bottom:3px solid '+color
    layer.append(tag)
    return tag
  }
  label('left','A  ·  ORIGINAL','#e6edf4')
  const output=label('right','B  ·  ENHANCED','#65f0c6')
  const line=document.createElement('div'),handle=document.createElement('button')
  line.style.cssText='position:absolute;top:0;bottom:0;width:3px;transform:translateX(-50%);background:#fff;box-shadow:0 0 0 1px #000a,0 0 9px #000'
  handle.type='button'
  handle.setAttribute('role','slider')
  handle.setAttribute('aria-label','Original and enhanced divider')
  handle.setAttribute('aria-valuemin','10')
  handle.setAttribute('aria-valuemax','90')
  handle.style.cssText='all:initial;display:grid;place-items:center;pointer-events:auto;position:absolute;top:74%;left:50%;transform:translate(-50%,-50%);width:48px;height:38px;border-radius:22px;color:white;background:#101319;border:2px solid white;box-shadow:0 2px 8px #000a;cursor:ew-resize;touch-action:none;user-select:none;font:bold 21px system-ui'
  handle.textContent='‹  ›'
  handle.onfocus=()=>{handle.style.outline='3px solid #65f0c6'}
  handle.onblur=()=>{handle.style.outline='none'}
  line.append(handle);layer.append(line)
  let split=0
  function place(){
    if(!split||canvas.hidden){layer.style.display='none';return}
    if(!layer.isConnected)canvas.after(layer)
    const {left,top,width,height}=canvas.style
    Object.assign(layer.style,{display:'block',left,top,width,height})
    line.style.left=split+'%'
    handle.setAttribute('aria-valuenow',String(split))
    handle.setAttribute('aria-valuetext',split+'% original, '+(100-split)+'% enhanced')
    output.textContent=canvas.dataset.reference==='yes'?'B  ·  ENHANCED':'B  ·  WAITING FOR DETAIL'
  }
  function change(value){onChange(Math.max(10,Math.min(90,Math.round(value))))}
  handle.onpointerdown=e=>{e.preventDefault();e.stopPropagation();handle.setPointerCapture(e.pointerId)}
  handle.onpointermove=e=>{
    if(!handle.hasPointerCapture(e.pointerId))return
    const r=layer.getBoundingClientRect()
    change((e.clientX-r.left)*100/r.width)
  }
  for(const type of ['click','dblclick','pointerup','mousedown','mouseup'])handle.addEventListener(type,e=>e.stopPropagation())
  handle.onkeydown=e=>{
    const value={ArrowLeft:split-1,ArrowRight:split+1,Home:10,End:90}[e.key]
    if(value!=null){e.preventDefault();e.stopPropagation();change(value)}
  }
  const observer=new MutationObserver(place)
  observer.observe(canvas,{attributes:true,attributeFilter:['hidden','data-reference']})
  return {set(n){split=n;place()},place,destroy(){observer.disconnect();layer.remove()}}
}
