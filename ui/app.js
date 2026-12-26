// Desktop host events. Rust owns controls, media selection, and pixel processing.
const $ = id => document.getElementById(id)
async function run() {
  await wasm_bindgen({module_or_path:'core_bg.wasm'})
  const video = $('video')
  const ui = new wasm_bindgen.Controls(document,video)
  const player = attachPlayer(video,$('output'),state=>{
    if (state.error) {
      $('enabled').checked=false
      $('note').textContent='Processing paused. Original video is playing. '+state.error
      ui.refresh()
    }
    $('backend').textContent=state.mode || 'Original'
    $('size').textContent=state.width ? state.width+' × '+state.height : '—'
    $('fps').textContent=state.fps ? state.fps+' fps' : '—'
    if (state.mode==='CPU' && !neural.disabled) { $('neural').disabled=true; ui.act('light') }
  },location.search==='?cpu')
  let timer
  async function pulse() {
    const response=await fetch('pulse/'+Array.from(ui.config().slice(0,3)).join(','),{method:'POST'}).catch(()=>null)
    $('link').textContent=response?.ok?'Desktop preset ready':'Desktop link unavailable'
  }
  function apply() {
    ui.refresh()
    player.set(ui.config())
    if (!$('enabled').checked) {
      $('backend').textContent='Original'
      $('size').textContent=$('fps').textContent='—'
    }
    clearTimeout(timer)
    timer=setTimeout(pulse,130)
  }
  for(const id of ['open','play','audio','full','light','neural','reset']) $(id).onclick=()=>{ui.act(id);apply()}
  for(const id of ['sharp','clean','enabled','compare','wipe']) $(id).oninput=apply
  $('stage').onclick=e=>{if(e.target!==$('wipe'))ui.act('play')}
  $('stage').ondblclick=()=>ui.act('full')
  $('seek').oninput=()=>ui.act('seek')
  video.ontimeupdate=()=>ui.progress()
  for(const event of ['play','pause','loadedmetadata','resize']) video.addEventListener(event,()=>ui.refresh())
  video.onerror=()=>ui.act('error')
  function open(file){if(file) { ui.media(file);apply() }}
  $('file').onchange=e=>{open(e.target.files[0]);e.target.value=''}
  window.ondragover=e=>e.preventDefault()
  window.ondrop=e=>{e.preventDefault();open(e.dataTransfer.files[0])}
  window.onkeydown=e=>{
    if (e.target.matches('input,button')) return
    if (e.code==='Space') {e.preventDefault();ui.act('play')}
    if (e.code==='KeyF') ui.act('full')
  }
  apply()
  setInterval(pulse,5000)
}
run().catch(e=>{$('error').hidden=false;$('error').textContent=String(e)})
window.addEventListener('pagehide',()=>navigator.sendBeacon('close'))

