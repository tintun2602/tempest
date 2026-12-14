import sys,os; sys.path.insert(0,'/tmp/claude-0/s/992696304241/scratchpad/research/taker')
from rule import *
OUT=HERE+'test_result.json'
assert not os.path.exists(OUT),'TEST already used: no second run'
fs=load_all(TEST1)
for d in fs: add_oi(d,TEST1)
print('OI coverage',{d.sym:round(float(np.isfinite(d.oi[d.t>=TEST0]).mean()),3) for d in fs},flush=True)
def build(delay):
    rs=[]
    for d in fs:
        epx=None
        if delay:
            s1=load1m_open(d.sym,TEST1); e=s1.reindex(d.t+60000).values; epx=np.where(np.isfinite(e),e,0.0)
        rs.append(rule_trades(d,OI0,epx=epx))
    return rs
res={}
for dl in [False,True]:
    rs=build(dl)
    for per,(a,b) in {'DEV':(OI0,DEV1),'TEST':(TEST0,TEST1)}.items():
        for lab,mult,fee in [('base',1.0,4.0),('x1.5',1.5,4.0),('fee5',1.0,5.0)]:
            st=detail(rs,a,b,mult,fee); st={k:(float(v) if np.isscalar(v) else v) for k,v in st.items()}
            st['pair_means']=[float(x) for x in st['pair_means']] if 'pair_means' in st else None
            st['year_means']={int(k):float(v) for k,v in st.get('year_means',{}).items()}
            res[f"{per}|{'delay1m' if dl else 'nodelay'}|{lab}"]=st
json.dump(res,open(OUT,'w'),indent=1,default=float)
for k,v in res.items(): print(k,v['n'],round(v['mean'],1),round(v['t'],2))
