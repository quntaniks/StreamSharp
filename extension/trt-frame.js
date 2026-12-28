// Only the isolated extension can obtain the per-install capability.
window.onmessage=async e=>{
 if(e.source!==parent||e.origin!=='https://www.youtube.com'||!e.ports[0])return
 const key=await chrome.runtime.sendMessage({kind:'trt-key'})
 if(!key||key!==e.data)return
 window.onmessage=null
 const port=e.ports[0],socket=new WebSocket('ws://127.0.0.1:48738/'+key)
 socket.binaryType='arraybuffer'
 socket.onopen=()=>port.postMessage('ready')
 socket.onmessage=({data})=>port.postMessage(data,[data])
 const heartbeat=setInterval(()=>{if(socket.readyState===1)socket.send(new ArrayBuffer(0))},5000)
 socket.onclose=()=>{clearInterval(heartbeat);port.postMessage('closed')}
 port.onmessage=({data})=>{
   if(data==='close')socket.close()
   else if(data.byteLength===921608&&socket.readyState===1)socket.send(data)
 }
}
