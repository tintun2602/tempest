import sys; sys.path.insert(0,'/tmp/claude-0/s/992696304241/scratchpad/research/taker')
import rule, run_dev4, eng
from rule import *
import glob, zipfile, io, json
ENDC=ms('2024-03-01')
coins=json.load(open(HERE+'coins30.json'))
def coin_oi(sym,end):
    rows=[]
    for f in sorted(glob.glob(HERE+f'coins/{sym}-metrics-*.zip')):
        try: z=zipfile.ZipFile(f); x=pd.read_csv(io.BytesIO(z.read(z.namelist()[0])))
        except Exception: continue
        rows.append(x[['create_time','sum_open_interest']])
    if not rows: return pd.Series(dtype=float)
    x=pd.concat(rows); x['t']=pd.to_datetime(x.create_time).values.astype('datetime64[ms]').astype('int64')
    x=x.drop_duplicates('t').sort_values('t'); return pd.Series(x.sum_open_interest.values,index=x.t.values)
run_dev4.load_oi=coin_oi
def prep(sym):
    fs=sorted(glob.glob(HERE+f'coins/{sym}-5m-*.zip'))
    if not fs: return False
    df=pd.concat([read_zip(f) for f in fs]); t=df.t.values; df['t']=np.where(t>1e14,t//1000,t).astype('int64')
    df=df.drop_duplicates('t').sort_values('t').reset_index(drop=True); df.to_pickle(HERE+f'{sym}_5m.pkl')
    ds=sorted(glob.glob(HERE+f'vol2021/{sym}-1d-*.zip'))+sorted(glob.glob(HERE+f'coins/{sym}-1d-*.zip'))
    d=pd.concat([read_zip(f) for f in ds]).drop_duplicates('t').sort_values('t'); t=d.t.values.astype('int64'); t=np.where(t>1e14,t//1000,t)
    eng._daily[sym]=pd.Series(d.c.values,index=t//MS)
    return True
if __name__=='__main__':
    out=[]; allr={}
    for s in coins:
        if not prep(s): print('no data',s); continue
        if s not in eng.SYMS: eng.SYMS.append(s)
        d=feats(s,DEV1); add_oi(d,DEV1)
        if d.oi_cov==0: print('no OI',s); continue
        allr[s]=rule_trades(d,OI0); print(s,d.n,round(d.oi_cov,2),len(allr[s].t),flush=True)
    res={}
    for label,sl in [('slip 2 bps',lambda s:2.0),('slip 5 bps',lambda s:5.0)]:
        eng.slip=sl
        rows=[]
        for s,r in allr.items():
            st=stats([r],OI0,ENDC); rows.append(dict(coin=s,n=st['n'],mean=st['mean'],t=st['t'],win=st['win'],gross=st['gross']))
        pooled=stats(list(allr.values()),OI0,ENDC)
        res[label]=(pd.DataFrame(rows),{k:v for k,v in pooled.items() if k not in('pair_means','year_means')})
        print(label,pooled['n'],pooled['mean'],pooled['t'])
    pd.to_pickle(res,HERE+'res_coins.pkl')
