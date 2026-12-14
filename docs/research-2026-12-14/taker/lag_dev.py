import sys; sys.path.insert(0,'/tmp/claude-0/s/992696304241/scratchpad/research/taker')
from rule import *
fs=load_all(DEV1)
for d in fs: add_oi(d,DEV1)
for lag in [0,1,2]:
    rs=[]
    for d in fs:
        d2=d; oi0=d.oi.copy(); d2.oi=pd.Series(oi0).shift(lag).values
        rs.append(rule_trades(d2,OI0)); d2.oi=oi0
    st=detail(rs,OI0,DEV1); print('DEV OI lagged by',lag,'bars: n',st['n'],'mean',round(st['mean'],1),'t',round(st['t'],2),'pairs+',st['pairs_pos'])
