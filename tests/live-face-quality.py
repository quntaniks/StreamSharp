"""Compare aligned studio crops against the 1080p Y plane from tools/pairs21.ps1."""
import json
import sys
from pathlib import Path
import cv2 as cv
import numpy as np

def read(path):
    assert Path(path).stat().st_size==120*1620*1920
    return np.memmap(path,np.uint8,'r',shape=(120,1620,1920))[:,:1080]

ref=read('target/v21/face.yuv')
eyes=np.load('target/v25/study/det.npy')
assert list(eyes[:,0])==list(range(120))
def measure(frames):
    prev=None
    samples=[]
    for i,frame in enumerate(frames):
        x,y=eyes[i,5:9].reshape(2,2).sum(0).astype(int)
        err=frame.astype('f')-ref[i]
        crops=[np.s_[y-175:y+190,x-144:x+144],np.s_[y-42:y+42,x-115:x+115],
               np.s_[y-105:y-53,x-60:x+60],np.s_[y+28:y+83,x+54:x+120],
               np.s_[130:455,120:590]]
        stats=[]
        for roi in crops:
            residual=err[roi]
            fine=residual-cv.GaussianBlur(residual,(9,9),1.35)
            temporal=np.nan if prev is None else np.abs(residual-prev[roi]).mean()
            stats.append([np.abs(residual).mean(),np.abs(fine).mean(),temporal])
        samples.append(stats)
        prev=err
    return np.nanmean(samples,axis=0).round(4)
print('Rows: face, eyes, forehead, cheek, helmets. Columns: luma MAE, high-pass MAE, frame difference MAE')
print('Bicubic',measure(read('target/v25/study/og.yuv')))
for name in sys.argv[1:]:
    base='target/qa30/'+name
    assert json.loads(Path(base+'.json').read_text())['ids']==list(range(120))
    print(name,measure(read(base+'.yuv')))
