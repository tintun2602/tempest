import sys; sys.path.insert(0,'/tmp/claude-0/s/992696304241/scratchpad/research/taker')
from rule import *
fs=load_all(DEV1)
for d in fs: add_oi(d,DEV1)
rs=[rule_trades(d,OI0) for d in fs]
st=detail(rs,OI0,DEV1); print({k:v for k,v in st.items() if k not in('pair_means','year_means')}); print(st['pair_means'],st['year_means'])
