"""Convert the GFPGAN 1.4 ONNX export used on this machine to static convolutions.
Run from the repository root. The graph layout is specific to that export.
"""
from pathlib import Path
import onnx,numpy as np
from onnx import helper as h,numpy_helper as nh
m=onnx.load('target/v25/model.onnx')
g=m.graph
w={a.name:nh.to_array(a) for a in g.initializer}
nodes=[]
def const(name,x):
 g.initializer.append(nh.from_array(np.asarray(x),name))
 return name
def emit(op,inputs,name,**attrs):
 nodes.append(h.make_node(op,inputs,[name],name=name,**attrs))
 return name
for i,n in enumerate(g.node):
 if i>233 and n.op_type=='Gemm':
  style=n.output[0]
 if i>233 and n.op_type=='Mul' and n.input[0] in w and 'modulated_convdotweight' in n.input[0]:
  weight=w[n.input[0]][0]
 if i>233 and n.op_type=='Conv':
  k='fast'+str(i)
  shape=const(k+'shape',np.int64([1,-1,1,1]))
  s=emit('Reshape',[style,shape],k+'scale')
  scaled=emit('Mul',[n.input[0],s],k+'input')
  out=n.output[0]
  if weight.shape[-1]==3:
   norm=const(k+'norm',np.square(weight).sum((2,3)).T.copy())
   sq=emit('Mul',[style,style],k+'sq')
   variance=emit('MatMul',[sq,norm],k+'var')
   add=emit('Add',[variance,const(k+'eps',np.float32(1e-8))],k+'add')
   denom=emit('Reshape',[emit('Sqrt',[add],k+'sqrt'),shape],k+'denom')
   result=emit('Conv',[scaled,const(k+'kernel',weight)],k+'conv',pads=[1]*4)
   emit('Div',[result,denom],out)
  else:emit('Conv',[scaled,const(k+'kernel',weight)],out)
 else:nodes.append(n)
used={'output'}
keep=[]
for n in reversed(nodes):
 if used.intersection(n.output):
  used.update(n.input);keep.append(n)
del g.node[:];g.node.extend(keep[::-1])
weights=[a for a in g.initializer if a.name in used]
del g.initializer[:];g.initializer.extend(weights)
del g.value_info[:]
onnx.checker.check_model(m)
assert sum(node.op_type=='Conv' and node.name.startswith('fast') for node in g.node)==15
out=Path('target/v25/study/more/fast.onnx')
out.parent.mkdir(parents=True,exist_ok=True)
onnx.save(m,out)
print('rewrote',len(g.node))
