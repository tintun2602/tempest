import sys; sys.path.insert(0,'/tmp/claude-0/s/992696304241/scratchpad/research/taker')
from fam import *
import zoneinfo, glob, io, zipfile
fs=load_all(DEV1)
H1=(DEV0,ms('2022-10-01')); H2=(ms('2022-10-01'),DEV1)
def mk(sym,ti,tx,dr,g,t,tex):
    r=T(); r.sym=sym; r.ti=ti; r.tx=tx; r.td=dr; r.g=g; r.fl=np.zeros(len(ti),np.int8); r.risk=np.full(len(ti),np.nan); r.t=t; r.tex=tex
    return r
def clock(d,js,h,dr):
    js=np.asarray(js); ok=(js>=1)&(js+h<d.n); js=js[ok]
    dr=np.asarray(dr)[ok] if np.ndim(dr)>0 else np.full(len(js),dr)
    g=dr*(d.o[js+h]/d.o[js]-1)*1e4
    return mk(d.sym,js-1,js+h,dr.astype(np.int8),g,d.t[js],d.t[js+h])
def cat_r(d,parts):
    return mk(d.sym,*[np.concatenate([getattr(p,a) for p in parts]) for a in ['ti','tx','td','g','t','tex']])
def tstat_days(x,t,t0,t1):
    nd=int((t1-t0)//MS); ds=np.bincount(((t-t0)//MS).astype(int),weights=x,minlength=nd)[:nd]
    return ds.mean()/(ds.std(ddof=1)/np.sqrt(nd))
cost=lambda sym: 2*FEE+2*slip(sym)
res6=[]
# ---- 6a slot of day, hold h; choose top 10 slots by |t| (gross) on H1, evaluate net on H2
for h in [1,3,12]:
    rows=[]
    for s_ in fs:
        slot=((s_.t%MS)//300000).astype(int); j=np.arange(s_.n-h)
        rows.append(pd.DataFrame({'slot':slot[j],'day':s_.t[j]//MS,'g':(s_.o[j+h]/s_.o[j]-1)*1e4,'t':s_.t[j]}))
    A=pd.concat(rows); a1=A[(A.t>=H1[0])&(A.t<H1[1])]
    dd=a1.groupby(['slot','day']).g.sum().unstack('slot').fillna(0)
    nd=len(dd); tt=dd.mean()/(dd.std()/np.sqrt(nd))
    top=tt.abs().sort_values(ascending=False).index[:10]
    sel=[(int(s),int(np.sign(tt[s]))) for s in top]
    rs=[]
    for s_ in fs:
        slot=((s_.t%MS)//300000).astype(int)
        rs.append(cat_r(s_,[clock(s_,np.flatnonzero(slot==sl),h,dr) for sl,dr in sel]))
    s1=stats(rs,*H1); s2=stats(rs,*H2)
    res6.append(dict(cell=f'slot-of-day (288 slots) top10 by |t| on H1, hold {h*5}min',n_hyp=288,H1_t_sel=float(tt[top].abs().mean()),H1_mean=s1['mean'],H1_t=s1['t'],H2_n=s2['n'],H2_mean=s2['mean'],H2_t=s2['t'],H2_pairs_pos=s2['pairs_pos']))
    print(res6[-1],flush=True)
# ---- 6a2 hour-of-week, hold 12
h=12; rows=[]
for s_ in fs:
    j=np.arange(s_.n-h); dtm=pd.to_datetime(s_.t[j],unit='ms'); ok=dtm.minute.values==0
    rows.append(pd.DataFrame({'how':(dtm.dayofweek.values*24+dtm.hour.values)[ok],'day':(s_.t[j]//MS)[ok],'g':((s_.o[j+h]/s_.o[j]-1)*1e4)[ok],'t':s_.t[j][ok]}))
A=pd.concat(rows); a1=A[(A.t>=H1[0])&(A.t<H1[1])]
dd=a1.groupby(['how','day']).g.sum().unstack('how')
tt=pd.Series({k:dd[k].dropna().mean()/(dd[k].dropna().std()/np.sqrt(dd[k].notna().sum())) for k in dd.columns})
top=tt.abs().sort_values(ascending=False).index[:10]; sel=[(int(s),int(np.sign(tt[s]))) for s in top]
rs=[]
for s_ in fs:
    dtm=pd.to_datetime(s_.t,unit='ms'); how=dtm.dayofweek.values*24+dtm.hour.values; mn=dtm.minute.values
    rs.append(cat_r(s_,[clock(s_,np.flatnonzero((how==sl)&(mn==0)),h,dr) for sl,dr in sel]))
s1=stats(rs,*H1); s2=stats(rs,*H2)
res6.append(dict(cell='hour-of-week (168) top10 by |t| on H1, hold 60min',n_hyp=168,H1_t_sel=float(tt[top].abs().mean()),H1_mean=s1['mean'],H1_t=s1['t'],H2_n=s2['n'],H2_mean=s2['mean'],H2_t=s2['t'],H2_pairs_pos=s2['pairs_pos']))
print(res6[-1],flush=True)
# ---- 6b funding windows
def fund(sym):
    dfs=[]
    for f in sorted(glob.glob(C+f'*fundingRate_{sym}_{sym}-fundingRate-*.zip')):
        z=zipfile.ZipFile(f); x=pd.read_csv(io.BytesIO(z.read(z.namelist()[0])),header=None)
        x=x[pd.to_numeric(x.iloc[:,0],errors='coerce').notna()]
        dfs.append(pd.DataFrame({'t':x.iloc[:,0].astype('int64').values,'rate':x.iloc[:,2].astype(float).values}))
    f=pd.concat(dfs).drop_duplicates('t').sort_values('t'); f['t']=(f.t//300000)*300000
    return f
def bucket(r): return np.where(r<=0,'neg',np.where(r<0.9e-4,'low',np.where(r<=1.1e-4,'base',np.where(r<=3e-4,'high','extreme'))))
cells=[]
for s_ in fs:
    f=fund(s_.sym); f=f[(f.t>=DEV0)&(f.t<DEV1)]
    f=f.assign(j=pd.Series(np.arange(s_.n),index=s_.t).reindex(f.t.values).values).dropna(subset=['j'])
    f['j']=f.j.astype(int); f['b']=bucket(f.rate.values); f['hr']=((f.t%MS)//3600000).astype(int); f=f[f.hr.isin([0,8,16])]
    for w in [6,12]:
        for side in ['pre','post']:
            j0=f.j.values-w if side=='pre' else f.j.values
            ok=(j0>=1)&(j0+w<s_.n); ff=f[ok]; jj=j0[ok]
            cells.append(pd.DataFrame({'sym':s_.sym,'w':w,'side':side,'hr':ff.hr.values,'b':ff.b.values,'g':(s_.o[jj+w]/s_.o[jj]-1)*1e4,'t':s_.t[jj]}))
cells=pd.concat(cells)
spec=[(hr,w,side,b) for hr in [0,8,16] for w in [6,12] for side in ['pre','post'] for b in ['any','neg','low','base','high','extreme']]
out=[]
for hr,w,side,b in spec:
    c=cells[(cells.hr==hr)&(cells.w==w)&(cells.side==side)]
    if b!='any': c=c[c.b==b]
    c1=c[(c.t>=H1[0])&(c.t<H1[1])]; c2=c[(c.t>=H2[0])&(c.t<H2[1])]
    if len(c1)<150 or len(c2)<150: continue
    dr=np.sign(c1.g.mean())
    t1=tstat_days(c1.g.values,c1.t.values,*H1)
    n1=dr*c1.g.values-np.array([cost(s) for s in c1.sym]); n2=dr*c2.g.values-np.array([cost(s) for s in c2.sym])
    out.append(dict(cell=f'funding {hr:02d}:00 {side} {w*5}min rate={b}',dir=int(dr),H1_n=len(c1),H1_gross_dir=dr*c1.g.mean(),H1_t_gross=abs(t1),H1_net=n1.mean(),H2_n=len(c2),H2_gross_dir=dr*c2.g.mean(),H2_net=n2.mean(),H2_t=tstat_days(n2,c2.t.values,*H2),n_hyp=len(spec)))
fo=pd.DataFrame(out); fo.to_pickle('res_F6_funding.pkl')
print(fo.sort_values('H1_t_gross',ascending=False).head(10).to_string())
print('funding cells',len(fo),'with H2 net>0:',(fo.H2_net>0).sum(),'with H2 t>=2:',(fo.H2_t>=2).sum(),flush=True)
# ---- 6c US open 09:30 America/New_York (DST aware)
ny=zoneinfo.ZoneInfo('America/New_York')
for h in [6,12]:
  for off in [-6,0]:
    parts=[]
    for s_ in fs:
        days=np.unique(s_.t//MS); tt_=[]
        for dday in days:
            dt_=pd.Timestamp(int(dday)*MS,unit='ms',tz='UTC'); oe=pd.Timestamp(dt_.year,dt_.month,dt_.day,9,30,tz=ny).tz_convert('UTC')
            tt_.append(int(oe.value//10**6)+off*300000)
        jj=pd.Series(np.arange(s_.n),index=s_.t).reindex(tt_).dropna().astype(int).values
        jj=jj[(jj>=1)&(jj+h<s_.n)]
        parts.append(pd.DataFrame({'sym':s_.sym,'g':(s_.o[jj+h]/s_.o[jj]-1)*1e4,'t':s_.t[jj]}))
    A=pd.concat(parts); a1=A[(A.t>=H1[0])&(A.t<H1[1])]; a2=A[(A.t>=H2[0])&(A.t<H2[1])]
    dr=np.sign(a1.g.mean())
    n1=dr*a1.g.values-np.array([cost(x) for x in a1.sym]); n2=dr*a2.g.values-np.array([cost(x) for x in a2.sym])
    res6.append(dict(cell=f'US open 09:30 ET, start {off*5:+d}min, hold {h*5}min, dir={int(dr)}',n_hyp=4,H1_t_sel=abs(tstat_days(a1.g.values,a1.t.values,*H1)),H1_mean=n1.mean(),H1_t=tstat_days(n1,a1.t.values,*H1),H2_n=len(a2),H2_mean=n2.mean(),H2_t=tstat_days(n2,a2.t.values,*H2),H2_pairs_pos=np.nan))
    print(res6[-1],flush=True)
pd.DataFrame(res6).to_pickle('res_F6_clock.pkl')
