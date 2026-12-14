import time,lib,fam
from runner import World
t=time.time(); W=World(lib.DEV_END,lib.DEV_START); print('load',time.time()-t)
t=time.time()
for a in (0.5,1.0,1.5):
    r,_,_=W.eval(fam.wick,a=a,b=1.0,c=2.0,N=12,mode='both',detail=True); print(a,{k:(round(v,2) if isinstance(v,float) else v) for k,v in r.items()}); 
print(time.time()-t)
