import sys; sys.path.insert(0,'/tmp/claude-0/s/992696304241/scratchpad/research/taker')
from fam import *
# ---- F8 cross-section, 7 pairs, common 5m grid
def xs_prepare(end):
    fs=load_all(end)
    idx=None
    for s in fs:
        idx=s.t if idx is None else np.intersect1d(idx,s.t)
    O=np.column_stack([pd.Series(s.o,index=s.t).reindex(idx).values for s in fs])
    Cc=np.column_stack([pd.Series(s.c,index=s.t).reindex(idx).values for s in fs])
    SG=np.column_stack([pd.Series(s.sigma,index=s.t).reindex(idx).values for s in fs])
    return idx,O,Cc,SG
def xs_trades(idx,O,Cc,SG,L,R,mode,nl,zmin,phase=0):
    n=len(idx); i=np.arange(max(L,300)+phase,n-R-2,R)       # rebalance at close of bar i
    lr=Cc[i]/Cc[i-L]-1
    z=lr/(SG[i]*np.sqrt(L))
    order=np.argsort(lr,axis=1)                  # ascending
    legs=[]
    for k in range(nl):
        lo=order[:,k]; hi=order[:,6-k]
        # reversal: long losers (lo), short winners (hi); momentum: reverse
        dlo=1 if mode=='rev' else -1
        for col,dr in [(lo,dlo),(hi,-dlo)]:
            zz=z[np.arange(len(i)),col]
            ok=np.abs(zz)>=zmin if zmin>0 else np.ones(len(i),bool)
            legs.append((i[ok],col[ok],np.full(ok.sum(),dr)))
    rs=[]
    for s in range(7):
        ii=np.concatenate([l[0][l[1]==s] for l in legs]); dd=np.concatenate([l[2][l[1]==s] for l in legs])
        g=dd*(O[ii+1+R,s]/O[ii+1,s]-1)*1e4
        r=T(); r.sym=SYMS[s]; r.ti=ii; r.tx=ii+1+R; r.td=dd.astype(np.int8); r.g=g; r.fl=np.zeros(len(ii),np.int8); r.risk=np.full(len(ii),np.nan)
        r.t=idx[ii+1]; r.tex=idx[ii+1+R]; rs.append(r)
    return rs
if __name__=='__main__':
    idx,O,Cc,SG=xs_prepare(DEV1)
    rows=[]
    for L in [1,3,12,36]:
        for R in [1,3,12]:
            for mode in ['rev','mom']:
                for nl in [1,2]:
                    for zmin in [0,2.5]:
                        rs=xs_trades(idx,O,Cc,SG,L,R,mode,nl,zmin)
                        st=stats(rs,DEV0,DEV1)
                        row=dict(fam='F8',Lb=L,Hd=R,mode=mode,nl=nl,zmin=zmin,**{k:v for k,v in st.items() if k not in('pair_means','year_means')})
                        row['pair_means']=st.get('pair_means'); row['year_means']=st.get('year_means')
                        # gross mean for information
                        row['gross']=np.concatenate([r.g for r in rs]).mean() if st['n'] else np.nan
                        rows.append(row)
    df=pd.DataFrame(rows); df.to_pickle('res_F8.pkl')
    print(len(df),df['mean'].max(),df['t'].max(),df['gross'].max())
    print(df.sort_values('mean',ascending=False)[['Lb','Hd','mode','nl','zmin','n','per_day','gross','mean','t','pairs_pos']].head(8).to_string())
