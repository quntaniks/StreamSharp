import assert from 'node:assert/strict'
import '../extension/weights24.js'

const w=new WebAssembly.Instance(new WebAssembly.Module(Buffer.from(globalThis.motion24,'base64'))).exports
const state=w.init()
const frame=(shift,cut=false)=>{
  const y=new Uint8Array(w.memory.buffer,w.input(state),640*360)
  for(let i=0;i<y.length;i++)y[i]=cut?235:50+((i%640+shift)%37)*3+(Math.floor(i/640)%25)
  const start=w.step(state)
  return new Uint8Array(w.memory.buffer,start,640*360*4)
}
try{
  assert.equal(Buffer.from(globalThis.weights24,'base64').length,45*40*2*4)
  assert(frame(0).every(x=>x===128))
  assert(frame(1).every(x=>x===128),'an exactly translated patch must align')
  const input=new Uint8Array(w.memory.buffer,w.input(state),640*360)
  input.fill(100)
  input[151*640+121]=110
  const f=new Uint8Array(w.memory.buffer,w.step(state),640*360*4)
  assert(f.some(x=>x!==128),'history is active')
  assert(frame(0,true).every(x=>x===128),'cut discards both references')
  w.reset(state)
  assert(frame(2).every(x=>x===128),'seek clears the history')
}finally{w.release(state)}
