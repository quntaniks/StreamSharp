import torch as t,onnx,numpy as np,torch.nn.functional as F
from onnx import numpy_helper as nh
class TorchFace:
 def __init__(self,path):
  graph=onnx.load(path).graph
  self.params={a.name:t.tensor(nh.to_array(a),device='cuda') for a in graph.initializer}
  self.params.update({a.name:nh.to_array(a) for a in graph.initializer if a.data_type==7})
  self.ops=[]
  for n in graph.node:
   op=n.op_type;args=list(n.input);attrs={a.name:onnx.helper.get_attribute_value(a) for a in n.attribute}
   if op=='Constant':
    self.params[n.output[0]]=nh.to_array(attrs['value'])
    continue
   if op=='Conv':
    for k in args[1:]:
     w=self.params[k].half()
     self.params[k]=w.contiguous(memory_format=t.channels_last) if w.ndim==4 else w
   self.ops.append((op,args,list(n.output)))
 def __call__(self,x):
  d=dict(self.params,input=x.contiguous(memory_format=t.channels_last))
  for op,args,outs in self.ops:
   a,*rest=[d[k] for k in args]
   b=rest[0] if rest else None
   if op=='Conv':v=F.conv2d(a.half().contiguous(memory_format=t.channels_last),*rest,padding=b.size(3)//2)
   elif op=='Add':v=a+b.to(a.dtype)
   elif op=='Mul':v=a*(float(b.item()) if isinstance(b,np.ndarray) else b.to(a.dtype))
   elif op=='Resize':v=F.interpolate(a,scale_factor=float(rest[1][-1]),mode='bilinear',align_corners=False)
   elif op=='Reshape':v=a.reshape(tuple(b))
   elif op=='LeakyRelu':v=F.leaky_relu(a,.2)
   elif op=='Gemm':v=F.linear(a.float(),*rest)
   elif op=='Gather':v=a[:,int(b.item())]
   elif op=='MatMul':v=a@b
   elif op=='Sqrt':v=a.sqrt()
   elif op=='Div':v=a/b.half()
   elif op=='Split':
    d.update(zip(outs,a.chunk(2,dim=1)));continue
   elif op=='Concat':v=t.cat([a,*rest],1)
   elif op in ['Identity','Expand','Tile','ConstantOfShape']:v=a
   else:raise ValueError(op)
   d[outs[0]]=v
  return d['output'].float()
from pathlib import Path
import tensorrt_bindings as trt
log=trt.Logger(trt.Logger.ERROR)
class TRT:
 def __init__(self,fn):
  self.rt=trt.Runtime(log)
  self.eng=self.rt.deserialize_cuda_engine(Path(fn).read_bytes())
  self.ctx=self.eng.create_execution_context()
  self.x,self.y=[self.eng.get_tensor_name(i) for i in range(2)]
  self.shape=tuple(self.eng.get_tensor_shape(self.y))
  print(fn,self.x,self.y,self.shape)
 def __call__(self,x):
  y=t.empty(self.shape,dtype=x.dtype,device=x.device)
  self.ctx.set_tensor_address(self.x,x.data_ptr())
  self.ctx.set_tensor_address(self.y,y.data_ptr())
  if not self.ctx.execute_async_v3(t.cuda.current_stream().cuda_stream):
   raise RuntimeError('Real-ESRGAN inference failed')
  return y
