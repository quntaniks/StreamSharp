"""Run from the repository root in the Live Detail environment."""
import numpy as np
from unittest.mock import patch
from detail_live import Live
with patch('threading.Thread.start'),patch('threading.Event.wait'),patch('torch.cuda.get_device_name',return_value='fixture'):
    app=Live()
raw=np.full((360,640,4),72,np.uint8)
raw[:,:,3]=255
raw=raw.tobytes()
assert app.frame(raw,True)==bytes(1)
queueitem=app.jobs.get()
key=(*queueitem[:2],queueitem[-1],bytes([129])*(1920*1080))
app.latest=key
fresh=app.frame(raw,False)
assert len(fresh)==2304001 and fresh[4]==2, 'wrong refresh anchor'
flow=app.frame(raw,False)
assert len(flow)==230401 and flow[4]==3, 'motion did not follow the same anchor'
for age in range(3,15):
    update=app.frame(raw,False)
    assert len(update)==230401 and update[4]==1+age
assert app.frame(raw,False)==bytes(1), 'expired key used'
assert app.frame(raw,True)==bytes(1) and app.latest is None
app.latest=key
assert app.frame(raw,False)==bytes(1)
app.latest=(app.epoch,app.seq,*key[2:])
assert app.frame(bytes([245])*len(raw),False)==bytes(1)
assert app.latest is None
app.latest=(app.epoch,app.seq,*key[2:])
app.when-=.5
assert app.frame(bytes([245])*len(raw),False)==bytes(1)
assert app.latest is None
app.latest=(app.epoch,app.seq-15,*key[2:])
assert app.frame(bytes([245])*len(raw),False)==bytes(1)
print('PASS startup, key payload, flow payload, seek reset, cross-epoch rejection, scene reset, idle reset, stale suppression')
