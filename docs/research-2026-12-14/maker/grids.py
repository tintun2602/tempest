import itertools
G={}
G['F1_wick']=dict(gen='wick',axes=dict(a=[0.5,1,1.5,2,3],b=[0.5,1,2],c=[1,2,3],N=[6,12],mode=['both','with','against']))
G['F2_bands']=dict(gen='bands',axes=dict(W=[48,144],mtype=['ema','vwap'],k=[1.5,2,2.5,3],s=[1,2],N=[12,36],quiet=[0,1]))
G['F3_flush']=dict(gen='flush',axes=dict(m=[2,3],q=[2,3],d=[0,0.5,1],K=[3],b=[1,2],c=[1.5,3],N=[12]))
G['F4_passive']=dict(gen='passive',axes=dict(sp=[('brk',48),('brk',96),('mom',1.5),('mom',2.5)],p=[0,0.25,0.5],K=[1,3],b=[1.5,3],N=[12,36]))
G['F5_grid']=dict(gen='grid',axes=dict(a=[0.5,1,1.5,2],e=[0,0.5],c=[2,4],N=[12,36]))
G['F6a_imbalance']=dict(gen='imbalance',axes=dict(x=[0.3,0.5],d=[0.25,0.5,1],K=[3],b=[1,2],N=[12]))
G['F6b_lead']=dict(gen='lead',axes=dict(x=[1.5,2.5],d=[0,0.25],K=[3],b=[1,2],N=[12]))
def configs(fam):
    ax=G[fam]['axes']; names=list(ax)
    for vals in itertools.product(*[ax[n] for n in names]):
        yield dict(zip(names,vals))
def kw(fam,cfg):
    c=dict(cfg)
    if 'sp' in c: c['sig'],c['par']=c.pop('sp')
    return c
if __name__=='__main__':
    print({k:sum(1 for _ in configs(k)) for k in G}, sum(sum(1 for _ in configs(k)) for k in G))
