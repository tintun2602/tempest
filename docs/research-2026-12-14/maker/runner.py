import numpy as np, pandas as pd, time, json, sys
import lib, fam
from lib import SYMS
class World:
    def __init__(s,end_ms,start_ms):
        s.a={};s.I={}
        for sym in SYMS:
            s.a[sym]=lib.load(sym,end_ms); s.I[sym]=lib.indicators(s.a[sym])
        s.j0=int(lib.jidx(start_ms)); s.start=start_ms; s.end=end_ms
    def trades(self_,gen,thr=1e-4,**kw):
        trs={};no=0
        for sym in SYMS:
            I=self_.I[sym]
            if gen is fam.lead: O=gen(I,self_.I['BTCUSDT'],**kw)
            else: O=gen(I,**kw)
            df,n=lib.run_pair(I,self_.a[sym],O,self_.j0,thr); trs[sym]=df; no+=n
        return trs,no
    def eval(self_,gen,detail=False,**kw):
        trs,no=self_.trades(gen,**kw)
        return lib.stats(trs,self_.start,self_.end,no,detail=detail),trs,no
