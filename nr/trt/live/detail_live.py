"""Causal live reconstruction for the Rust companion. No frame files or lookahead."""
import queue
import threading
import time
import traceback

import cv2 as cv
import numpy as np
from networks import TorchFace, TRT, t, F

cv.setNumThreads(4)
t.set_num_threads(2)
SIZE = (1920,1080)
TARGET = np.array([[192.98,239.95],[318.90,240.19],[256.63,314.02],
                   [201.26,371.41],[313.09,371.15]])
# Full-range sRGB to studio range BT.709.
TO_YUV = np.float32([[.182586,.614231,.062007,0,16],
                     [-.100644,-.338572,.439216,0,128],
                     [.439216,-.398942,-.040274,0,128]])

def align(pts):
    ctr=pts.mean(0)
    z=(pts-ctr)@np.array([1,1j])
    a=(z.conj()@(TARGET@np.array([1,1j])))/max(1.,(abs(z)**2).sum())
    b=TARGET.mean(0)@np.array([1,1j])-a*(ctr@np.array([1,1j]))
    return np.float32([[a.real,-a.imag,b.real],[a.imag,a.real,b.imag]])

def luma(x):
    return x[:,0]*.2126+x[:,1]*.7152+x[:,2]*.0722

class Detail:
    def __init__(self):
        self.det=cv.FaceDetectorYN.create('target/v25/yunet.onnx','',(640,360),.78)
        self.face=TorchFace('target/v25/study/more/fast.onnx')
        self.sr=TRT('target/general20.plan')
        self.patch=t.zeros((1,3,512,512),device='cuda')
        self.image=t.zeros((1,3,360,640),device='cuda',dtype=t.half)
        self.graph=t.cuda.CUDAGraph()
        stream=t.cuda.Stream()
        t.cuda.synchronize()
        with t.cuda.stream(stream):
            for _ in range(4):
                self.face(self.patch)
                self.sr(self.image)
        t.cuda.synchronize()
        with t.cuda.graph(self.graph):
            self.pred=self.face(self.patch)
        yy,xx=np.mgrid[:512,:512].astype('f')
        radius=np.sqrt(((xx-256)/211)**2+((yy-232)/263)**2)
        alpha=np.clip((1.09-radius)*6,0,1)*np.clip(np.minimum(yy,511-yy)/38,0,1)
        self.mask=t.tensor(alpha*alpha*(3-2*alpha),device='cuda')
        self.x=t.arange(1920,device='cuda',dtype=t.float32)[None,:]
        self.y=t.arange(1080,device='cuda',dtype=t.float32)[:,None]
        self.host=t.empty((3,360,640),dtype=t.uint8,pin_memory=True)
        self.stream=t.cuda.Stream()
        t.cuda.synchronize()

    def background(self,rgb):
        # Launch first so detection and face alignment overlap the background network.
        self.host.copy_(t.from_numpy(rgb).permute(2,0,1))
        self.image.copy_(self.host,non_blocking=True)
        self.image.div_(255)
        residual=F.pixel_shuffle(self.sr(self.image),4)
        gray=luma(self.image.float())[:,None]
        sr=luma(residual.float())[:,None]+F.interpolate(gray,scale_factor=4,mode='nearest')
        bg=F.interpolate(sr,SIZE[::-1],mode='bilinear',align_corners=False).clamp(0,1)
        base=F.interpolate(gray,SIZE[::-1],mode='bicubic',align_corners=False)
        d=(bg-base)*219
        low=F.avg_pool2d(d,(1,15),stride=1,padding=(0,7),count_include_pad=False)
        low=F.avg_pool2d(low,(15,1),stride=1,padding=(7,0),count_include_pad=False)
        return ((d-.78*low)*.93)[0,0]

    def merge(self,delta,mat):
        # Constrain generated detail to the measured face. GFPGAN can shift an
        # eyelid or change cheek shading even on an almost stationary input.
        def blur(z,r):
            z=F.avg_pool2d(z,(1,2*r+1),1,(0,r),count_include_pad=False)
            return F.avg_pool2d(z,(2*r+1,1),1,(r,0),count_include_pad=False)
        source=luma(self.patch)[:,None]*109.5
        residual=luma(self.pred)[:,None]*109.5-source
        # Reject broad luminance changes, keep supported fine structure.
        # Gain follows local contrast, independent of absolute skin color.
        structure=blur((source-blur(source,5)).abs(),4)
        support=structure/(structure+2.5)
        fine=residual-blur(residual,2)
        band=residual-blur(residual,7)
        limit=5.+32.*support
        detail=(.42+.46*support)*band+.10*fine
        d=limit*t.tanh(detail/limit)
        x,y=self.x,self.y
        gx=x*float(mat[0,0])+y*float(mat[0,1])+float(mat[0,2])
        gy=x*float(mat[1,0])+y*float(mat[1,1])+float(mat[1,2])
        uv=(t.stack((gx,gy),-1)[None]+.5)/256-1
        pair=t.stack((self.mask*d[0,0],self.mask))[None]
        add,weight=F.grid_sample(pair,uv,align_corners=False)[0]
        return delta*(1-weight)+add

    def key(self,rgba,y):
        rgb=cv.cvtColor(rgba,cv.COLOR_RGBA2RGB)
        delta=self.background(rgb)
        hit=self.det.detect(cv.cvtColor(rgb,cv.COLOR_RGB2BGR))[1]
        use=hit is not None and hit[:,2].max()>=40
        if use:
            f=max(hit,key=lambda v:v[2]*v[3])
            mat=align(f[4:14].reshape(5,2)*3+1)
            low=mat.copy()
            low[:,2]+=low[:,0]+low[:,1]
            low[:,:2]*=3
            patch=cv.warpAffine(rgb,low,(512,512),flags=cv.INTER_CUBIC,borderMode=cv.BORDER_REFLECT101)
            self.patch.copy_(t.from_numpy(patch).cuda().permute(2,0,1).float()/127.5-1)
            self.graph.replay()
            delta=self.merge(delta,mat)
        encoded=(delta*1.9+128.5).clamp(5,251).byte()
        return encoded.cpu().numpy().tobytes(),use

class Live:
    def __init__(self):
        self.jobs=queue.Queue(1)
        self.latest=None
        self.last=None
        self.pending=False
        self.epoch=self.seq=self.keys=self.hits=0
        self.init=threading.Event()
        self.error=None
        self.flow=cv.DISOpticalFlow_create(cv.DISOPTICAL_FLOW_PRESET_ULTRAFAST)
        self.flow.setFinestScale(2)
        self.flow.setGradientDescentIterations(6)
        self.smallgrid=np.stack(np.meshgrid(np.arange(640,dtype='f'),np.arange(360,dtype='f')),2)
        self.sent=None
        threading.Thread(target=self.worker,daemon=True).start()
        self.init.wait()
        if self.error: raise RuntimeError(self.error)
        print('Live Detail',t.cuda.get_device_name(),flush=True)

    @t.inference_mode()
    def worker(self):
        try:
            engine=Detail()
            self.init.set()
            while True:
                epoch,seq,rgba,y,small=self.jobs.get()
                begin=time.perf_counter()
                with t.cuda.stream(engine.stream):
                    encoded,face=engine.key(rgba,y)
                self.latest=(epoch,seq,small,encoded)
                self.keys+=1
                self.pending=False
                if self.keys%40==1:
                    print('Key',self.keys,'face',face,'ms',round((time.perf_counter()-begin)*1000),flush=True)
        except Exception:
            self.error=traceback.format_exc()
            print(self.error,flush=True)
            self.init.set()

    def frame(self,raw,reset):
        if self.error:raise RuntimeError(self.error)
        rgba=np.frombuffer(raw,np.uint8).reshape(360,640,4)
        y=cv.transform(rgba,TO_YUV[:1])
        small=y
        self.seq+=1
        now=time.monotonic()
        if reset or self.last is None or now-self.when>.24 or cv.mean(cv.absdiff(small,self.last))[0]>26:
            self.epoch+=1
            self.latest=None
        self.last,self.when=small,now
        if not self.pending:
            self.pending=True
            self.jobs.put_nowait((self.epoch,self.seq,rgba,y,small))
        key=self.latest
        if key is not None and key[0]==self.epoch and self.seq-key[1]<=14:
            self.hits+=1
            _,_,previous,delta=key
            flow=self.flow.calc(small,previous,None)
            flow2=cv.resize(flow,(320,180))*0.5
            reproj=cv.remap(previous[::2,::2],self.smallgrid[:180,:320]+flow2,None,cv.INTER_LINEAR,borderMode=cv.BORDER_REPLICATE)
            mismatch=cv.blur(cv.absdiff(reproj,small[::2,::2]),(3,3)).astype('f')
            # Suppress stale details at occlusions, blinking eyes and moving lips.
            weight=1/(1+(mismatch/11)**2)
            unit=1
            while unit<128 and cv.norm(flow2,cv.NORM_INF)*32>126*unit:
                unit*=2
            packet=np.empty((180,320,4),np.uint8)
            packet[:,:,:2]=np.clip(flow2*(32/unit)+128.5,0,255).astype(np.uint8)
            packet[:,:,2]=cv.convertScaleAbs(weight,alpha=255)
            packet[:,:,3]=0
            # Link a neural refresh to its actual input in the browser's bounded history.
            # Zero is reserved for older companions that don't identify the frame.
            packet[0,0,3]=1+self.seq-key[1]
            refresh=self.sent!=key[1]
            self.sent=key[1]
            return bytes([unit])+packet.tobytes()+(delta if refresh else b'')
        return b'\x00'
