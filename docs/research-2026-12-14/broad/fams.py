import sys; sys.path.insert(0,'/tmp/claude-0/s/992696304241/scratchpad/research/broad')
from bp import *
_cache={}
def sc(p,key):
    k=(id(p),key)
    if k in _cache: return _cache[k]
    kind=key[0]
    if kind=='fund': v=sc_fund(p,key[1])
    elif kind=='ret': v=sc_ret(p,key[1])
    elif kind=='res': v=sc_resid(p,key[1])
    elif kind=='vol': v=vol_mat(p,key[1])
    elif kind=='fz':   # z of last settled funding vs trailing 90 days of events
        F=p.F; s,c=roll_sum(F,90*24); s2,_=roll_sum(F*F,90*24); m=s/np.maximum(c,1); sd=np.sqrt(np.maximum(s2/np.maximum(c,1)-m*m,1e-14))
        last=pd.DataFrame(F).ffill().values
        z=(last-m)/sd; z[c<60]=np.nan; v=lag(z,1)
        # m,sd include the event itself at row; acceptable only after lag: both shifted together
    elif kind=='rank':  # cross-sectional percentile rank of another score
        base=sc(p,key[1]); v=pd.DataFrame(base).rank(axis=1,pct=True).values
    _cache[k]=v; return v
def build_W(p,fam,q):
    if fam=='F1':
        S=-sc(p,('fund',q['avg'])); thr=None
        if q['thr']: thr=0.0032*8/q['hold']
        # S=-fund so spread S_hi-S_lo = fund_short_mean - fund_long_mean
        return make_w_cs(p,S,q['k'],q['hold'],q['mode'],'eq',thr=thr,phase=0)
    if fam=='F2':
        if q['sig']=='abs':
            f=sc(p,('fund',0)); x=q['x']*1e-4
            sg=np.where(f>x,-1,np.where(f<-x,1,0))
        else:
            z=sc(p,('fz',0)); zt=q['x']
            sg=np.where(z>zt,-1,np.where(z<-zt,1,0))
        sg=np.where(np.isfinite(sc(p,('fund',0))),sg,0)
        if q['side']=='long': sg=np.where(sg>0,sg,0)
        if q['side']=='short': sg=np.where(sg<0,sg,0)
        return make_w_ts(p,sg,q['hold'],6)
    if fam=='F3':
        S=sc(p,('ret',q['L'])); S=S if q['mode']=='mom' else -S
        V=sc(p,('vol',168)) if q['wt']=='vol' else None
        return make_w_cs(p,S,q['k'],q['hold'],'ls',q['wt'],V=V)
    if fam=='F4':
        S=sc(p,('res',q['L'])); S=S if q['mode']=='mom' else -S
        return make_w_cs(p,S,q['k'],q['hold'],'ls','eq')
    if fam=='F5a':
        S=sc(p,('rank',('fund',3)))*(-1)+sc(p,('rank',('ret',q['L'])))
        S=np.where(np.isfinite(sc(p,('fund',3)))&np.isfinite(sc(p,('ret',q['L']))),S,np.nan)
        return make_w_cs(p,S,q['k'],q['hold'],'ls','eq')
    if fam=='F5b':
        S=-sc(p,('vol',q['W']))
        return make_w_cs(p,S,q['k'],q['hold'],'ls','eq')
    raise ValueError(fam)
HOLD_KEY={'F1':'hold','F2':'hold','F3':'hold','F4':'hold','F5a':'hold','F5b':'hold'}
GRIDS={
 'F1':dict(avg=[0,1,3,7],k=[1,2,3],hold=[8,24],mode=['ls','long','short'],thr=[False,True]),
 'F2':[dict(sig=['abs'],x=[3,5,10],hold=[8,24,72,168],side=['both','long','short']),dict(sig=['z'],x=[1.5,2.5],hold=[8,24,72,168],side=['both','long','short'])],
 'F3':dict(L=[4,24,72,168,336,720],hold=[4,24,168],k=[1,2,3],mode=['mom','rev'],wt=['eq','vol']),
 'F4':dict(L=[24,72,168,336,720],hold=[8,24,168],k=[1,2,3],mode=['mom','rev']),
 'F5a':dict(L=[72,168],k=[1,2,3],hold=[8,24,168]),
 'F5b':dict(W=[168,720],k=[2,3],hold=[24,168]),
}
def expand(g):
    gs=g if isinstance(g,list) else [g]; out=[]
    for gg in gs:
        ks=list(gg); out+=[dict(zip(ks,v)) for v in itertools.product(*[gg[k] for k in ks])]
    return out
def neighbours(fam,q,grid):
    gs=grid if isinstance(grid,list) else [grid]; out=[]
    for gg in gs:
        if not all(q[k] in gg[k] for k in gg): continue
        for k,vals in gg.items():
            if all(isinstance(v,(int,float)) and not isinstance(v,bool) for v in vals) and len(vals)>1:
                i=vals.index(q[k])
                for j in (i-1,i+1):
                    if 0<=j<len(vals): out.append({**q,k:vals[j]})
    return out
