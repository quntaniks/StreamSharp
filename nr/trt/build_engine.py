"""Offline TensorRT compiler for the official Real-ESRGAN general x4v3 checkpoint."""
from pathlib import Path
import hashlib, json, time
import numpy as np
import torch
import tensorrt_bindings as trt

root=Path("target")
weights=root/"general20.pth"
assert hashlib.sha256(weights.read_bytes()).hexdigest()=="8dc7edb9ac80ccdc30c3a5dca6616509367f05fbc184ad95b731f05bece96292"
sd=torch.load(weights,map_location="cpu",weights_only=True)["params"]
log=trt.Logger(trt.Logger.WARNING)
builder=trt.Builder(log)
assert builder.platform_has_fast_fp16
network=builder.create_network(0)
config=builder.create_builder_config()
config.set_flag(trt.BuilderFlag.FP16)
config.set_memory_pool_limit(trt.MemoryPoolType.WORKSPACE,1<<30)
config.profiling_verbosity=trt.ProfilingVerbosity.DETAILED
cache=config.create_timing_cache(b"")
config.set_timing_cache(cache,False)
params={k:v.numpy().astype(np.float16) for k,v in sd.items()}
x=network.add_input("rgb",trt.float16,(1,3,360,640))
for i in range(0,67,2):
    w=params[f"body.{i}.weight"]
    conv=network.add_convolution_nd(x,len(w),(3,3),w,params[f"body.{i}.bias"])
    conv.padding_nd=(1,1)
    conv.name=f"conv{i//2}"
    x=conv.get_output(0)
    if i<66:
        slope=network.add_constant((1,64,1,1),params[f"body.{i+1}.weight"])
        x=network.add_parametric_relu(x,slope.get_output(0)).get_output(0)
x.name="residual"
network.mark_output(x)
x.dtype=trt.float16
print("Building",trt.__version__,torch.cuda.get_device_name(),flush=True)
start=time.perf_counter()
plan=builder.build_serialized_network(network,config)
if plan is None: raise RuntimeError("Engine build failed")
runtime=trt.Runtime(log)
engine=runtime.deserialize_cuda_engine(plan)
inspector=engine.create_engine_inspector()
(root/"trt-layers.json").write_text(inspector.get_engine_information(trt.LayerInformationFormat.JSON))
ctx=engine.create_execution_context()
a=torch.rand((1,3,360,640),device="cuda",dtype=torch.float16)
b=torch.empty((1,48,360,640),device="cuda",dtype=torch.float16)
ctx.set_tensor_address("rgb",a.data_ptr())
ctx.set_tensor_address("residual",b.data_ptr())
stream=torch.cuda.Stream()
torch.cuda.synchronize()
for k in range(110):
    if k==10:
        stream.synchronize()
        t=time.perf_counter()
    assert ctx.execute_async_v3(stream.cuda_stream)
stream.synchronize()
print("ms",10*(time.perf_counter()-t),"build+bench",time.perf_counter()-start,flush=True)
ref=a.float()
for i in range(0,67,2):
    ref=torch.nn.functional.conv2d(ref,sd[f"body.{i}.weight"].cuda(),sd[f"body.{i}.bias"].cuda(),padding=1)
    if i<66: ref=torch.prelu(ref,sd[f"body.{i+1}.weight"].cuda())
err=(ref-b.float()).abs().mean().item()
print("FP32 mean absolute difference",err,flush=True)
assert err<0.01
(root/"general20.plan").write_bytes(bytes(plan))
