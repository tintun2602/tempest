import sys; sys.path.insert(0,'/tmp/claude-0/s/992696304241/scratchpad/research/taker')
from fam import *
d=feats('ETHUSDT',DEV1)
def ref(d,sig,stop,maxb,tgtk,trailk,cond):
    n=d.n; trades=[]; i=0
    while i<n-2:
        dr=sig[i]
        if dr==0 or not d.valid[i]: i+=1; continue
        e=i+1; ep=d.o[e]; st=stop[i]
        if not np.isnan(st) and dr*(ep-st)<=0: i+=1; continue
        tgt=ep+dr*tgtk*abs(ep-st) if tgtk>0 else None
        ext=ep; j=e
        while True:
            hit=None
            if dr==1:
                if d.o[j]<=st: hit=(d.o[j],1)
                elif d.l[j]<=st: hit=(st,1)
            else:
                if d.o[j]>=st: hit=(d.o[j],1)
                elif d.h[j]>=st: hit=(st,1)
            if hit is None and tgt is not None:
                if dr==1 and d.h[j]>=tgt: hit=(max(tgt,d.o[j]),2)
                if dr==-1 and d.l[j]<=tgt: hit=(min(tgt,d.o[j]),2)
            if hit: trades.append((i,j,dr,dr*(hit[0]/ep-1)*1e4,hit[1])); i=j; break
            if (j-e+1>=maxb) or j>=n-2 or (cond is not None and ((dr==1 and cond[j]&1) or (dr==-1 and cond[j]&2))):
                trades.append((i,j+1,dr,dr*(d.o[j+1]/ep-1)*1e4,0)); i=j+1; break
            if trailk>0:
                if dr==1:
                    ext=max(ext,d.c[j]); st=max(st,ext-trailk*d.atr[j])
                else:
                    ext=min(ext,d.c[j]); st=min(st,ext+trailk*d.atr[j])
            j+=1
    return trades
for name,kw in [('fail',dict(p=dict(N=72,mr=0),maxb=36,tgtk=2.0,trailk=0)),('impulse',dict(p=dict(k=2,m=1.5,rg=0),maxb=288,tgtk=0,trailk=2.0)),('flush',dict(p=dict(k=2.5,m=1,ts=0,rg=0),maxb=48,tgtk=0,trailk=0))]:
    sig,stop=SIGFN[name](d,kw['p'])
    cond=None
    if name=='flush': cond=((d.c>=d.ema36)*1+(d.c<=d.ema36)*2).astype(np.int8)
    r=run_sym(d,sig,stop,cond=cond,maxb=kw['maxb'],tgtk=kw['tgtk'],trailk=kw['trailk'])
    tr=ref(d,np.where(d.valid,sig,0),stop,kw['maxb'],kw['tgtk'],kw['trailk'],cond)
    a=np.array([(x[0],x[1],x[2],x[3],x[4]) for x in tr]); b=np.c_[r.ti,r.tx,r.td,r.g,r.fl]
    print(name,len(a),len(b), np.allclose(a,b) if len(a)==len(b) else 'LEN DIFF', 'stopfrac',(r.fl==1).mean(),'tgtfrac',(r.fl==2).mean())
