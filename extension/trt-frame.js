// Only the isolated extension can obtain the per-install capability.
window.onmessage=async e=>{
  const port=e.ports[0]
  if(e.source!==parent||e.origin!=='https://www.youtube.com'||!port)return
  const key=await chrome.runtime.sendMessage({kind:'trt-key'}).catch(()=>null)
  if(!key||key!==e.data){port.postMessage({issue:'key'});return}
  window.onmessage=null
  const detail=location.hash==='#detail'
  const url=detail?'ws://127.0.0.1:48739/detail-v1':'ws://127.0.0.1:48738/'+key
  let socket,timer,deadline,heartbeat,failures=0,ready=false,stopped=false
  function release(){
    clearTimeout(timer);clearTimeout(deadline);clearInterval(heartbeat)
    ready=false
    if(socket){
      socket.onclose=socket.onopen=socket.onmessage=null
      socket.close()
      socket=null
    }
  }
  function failed(issue,code){
    release()
    if(stopped)return
    const delay=issue==='pairing'||issue==='protocol'?0:Math.min(10,2**Math.min(4,failures++))
    port.postMessage({issue,code,delay})
    if(delay)timer=setTimeout(connect,delay*1000)
  }
  function connected(){
    clearTimeout(deadline)
    failures=0;ready=true
    heartbeat=setInterval(()=>{if(socket?.readyState===1)socket.send(new ArrayBuffer(0))},5000)
    port.postMessage('ready')
  }
  function connect(){
    if(stopped)return
    release()
    try{socket=new WebSocket(url)}catch{failed('blocked');return}
    socket.binaryType='arraybuffer'
    deadline=setTimeout(()=>failed('timeout'),4000)
    socket.onopen=()=>{if(detail)socket.send(key);else connected()}
    socket.onmessage=({data})=>{
      if(!ready&&data==='ready'){connected();return}
      if(data==='busy'||data==='pairing'){failed(data);return}
      if(!ready||!(data instanceof ArrayBuffer)){failed('protocol');return}
      port.postMessage(data,[data])
    }
    socket.onclose=e=>failed(ready?'lost':'offline',e.code)
  }
  port.onmessage=({data})=>{
    if(data==='close'){stopped=true;release()}
    else if(data==='retry')connect()
    else if(data==='stalled')failed('stalled')
    else if(data.byteLength===921608&&ready&&socket?.readyState===1)socket.send(data)
  }
  window.addEventListener('pagehide',()=>{stopped=true;release()},{once:true})
  connect()
}
