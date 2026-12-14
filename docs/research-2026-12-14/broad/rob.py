import sys; sys.path.insert(0,'/tmp/claude-0/s/992696304241/scratchpad/research/broad')
from fams import *
p=build_panel(DEV1)
FIN=[('F4',dict(L=168,hold=8,k=1,mode='mom')),('F4',dict(L=168,hold=8,k=2,mode='mom')),('F1',dict(avg=0,k=2,hold=24,mode='long',thr=True))]
for fam,q in FIN:
    print(fam,q)
    W=build_W(p,fam,q)
    for lab,cost in [('base',p.cost),('x1.5',p.cost*1.5),('fee5',p.cost5)]:
        ev=evaluate(p,W,DEV0,DEV1,cost); r=summarize(ev,DEV0,DEV1,q['hold']); print('  ',lab,round(r['mean_bps'],1),round(r['t'],2))
    # phase robustness for cross-sectional
    if fam=='F4':
        for ph in range(1,8):
            S=sc(p,('res',168)); W2=make_w_cs(p,S,q['k'],8,'ls','eq',phase=ph); ev=evaluate(p,W2,DEV0,DEV1); r=summarize(ev,DEV0,DEV1,8); print('   phase',ph,round(r['mean_bps'],1),round(r['t'],2))
    # contribution per coin (price pnl)
    nxt=np.full((p.n,p.N),np.nan); nxt[:-1]=p.O[1:]/p.O[:-1]-1
    sel=(p.T>=DEV0)&(p.T<DEV1); contrib=np.nansum(W[sel]*nxt[sel],axis=0)*1e4/1277
    o=np.argsort(-contrib)[:5]; print('   top coin contrib bps/day',[(COINS[i][:-4],round(contrib[i],1)) for i in o],' total',round(contrib.sum(),1),' coins ever held',int((np.abs(W[sel]).sum(0)>0).sum()))
