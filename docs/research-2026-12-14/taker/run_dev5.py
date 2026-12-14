import sys; sys.path.insert(0,'/tmp/claude-0/s/992696304241/scratchpad/research/taker')
from run_dev4 import *
from run_dev3 import xs_prepare, xs_trades
fs=load_all(DEV1)
for d in fs: add_oi(d,DEV1)
EX=[dict(xt='time',xp=3),dict(xt='time',xp=12),dict(xt='ema',xp=48)]
df=run_family('F1oi2','flush_oi',grid(k=[4.5,6],zo=[3,4.5,6],w=[3,6],rg=[0,30]),EX,['all','against'],fs,OI0,DEV1)
df.to_pickle(HERE+'res_F1oi2.pkl')
c=['view','s_k','s_zo','s_w','s_rg','xt','xp','n','per_day','gross','mean','t','pairs_pos','years_pos']
print(len(df),df['mean'].max(),df['t'].max()); print(df.sort_values('mean',ascending=False)[c].head(8).to_string())
idx,O,Cc,SG=xs_prepare(DEV1); rows=[]
for L in [2,3,6]:
  for R in [6,12,24]:
    for nl in [1,2]:
      for zmin in [2,2.5,3.5]:
        rs=xs_trades(idx,O,Cc,SG,L,R,'rev',nl,zmin); st=stats(rs,DEV0,DEV1)
        row=dict(fam='F8b',Lb=L,Hd=R,mode='rev',nl=nl,zmin=zmin,**{k:v for k,v in st.items() if k not in('pair_means','year_means')}); row['pair_means']=st.get('pair_means'); row['year_means']=st.get('year_means'); rows.append(row)
d8=pd.DataFrame(rows); d8.to_pickle(HERE+'res_F8b.pkl')
print(len(d8),d8['mean'].max(),d8.t.max()); print(d8.sort_values('t',ascending=False)[['Lb','Hd','nl','zmin','n','per_day','gross','mean','t','pairs_pos','years_pos','year_means']].head(6).to_string())
