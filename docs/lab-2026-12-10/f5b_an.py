"""Fast-signal study tables -> fout5/fivemin_report.md"""
import sys; sys.path.insert(0,'/tmp/claude-0/s/992696304241/scratchpad/labsim')
from s_lib import *
import sload, os
CFGS=[f'{p}{iv}{t}{g}' for p in 'MP' for iv in ('5','15') for t in ('d','h4','h1') for g in (('','n') if p=='M' else ('',))]
import re
DESC={}
for c in CFGS:
    m=re.match(r'([MP])(5|15)(d|h4|h1)(n?)$',c); iv=m.group(2)+'m'; t={'d':'1d','h4':'4h','h1':'1h'}[m.group(3)]
    DESC[c]=('MR ' if m.group(1)=='M' else 'PB ')+iv+'/'+t+(' no 1h gate' if m.group(4) else '')
DESC['F0']='BREAKOUT 4h/1d (base)'; DESC['F1']='BREAKOUT 5m/1d (live now)'
ROWS={'F0':DESC['F0'],'F1':DESC['F1']}
for c in CFGS: ROWS[c]=DESC[c]
def load_x(name,strat,risk,d0):
    fr=[]
    runs=[(4,730,None),(734,730,None),(1464,730,None),(704,100,734),(1434,100,1464)]
    for e,d,w in runs:
        x=pd.read_csv(f'{d0}/{name}_e{e}_d{d}.csv'); x=x[(x.strategy==strat)&x.symbol.isin(S7)].copy()
        if w is not None:
            S=sload.NOW0-w*86400000; x=x[(x.entry_time_ms>=S)&(x.entry_time_ms<S+97*H4)].copy()
        fr.append(x)
    d=pd.concat(fr,ignore_index=True); d['R']=d.ret/risk
    d['entry_t']=pd.to_datetime(d.entry_time_ms,unit='ms'); d['exit_t']=pd.to_datetime(d.exit_time_ms,unit='ms'); d['hold_h']=(d.exit_time_ms-d.entry_time_ms)/3.6e6
    d['stop_pct']=abs(d.first_entry-d.initial_stop)/d.first_entry; d['rk']=d.symbol.map(RK); d['m']=d.entry_t.dt.to_period('M')
    return d.sort_values(['entry_time_ms','rk']).reset_index(drop=True)
def rname(c): return c+'r' if os.path.exists(f'fout5b/{c}r_e4_d730.csv') else c
RISK={}; D={}
for r in ROWS:
    for cs in ('','h','z'):
        if r in ('F0','F1'): D[r+cs]=load_s(r+cs,0,0.01,False,'fout5')[0]; RISK[r]=0.01
        else:
            rn=rname(r); strat='mean_reversion' if r[0]=='M' else 'trend_pullback'; rk=0.0025 if rn.endswith('r') else 0.01
            D[r+cs]=load_x(rn+cs,strat,rk,'fout5b'); RISK[r]=rk
SPAN_D=3*730+2*97*4/24; MONTHS=SPAN_D/30.44; YEARS=SPAN_D/365.25
def taken(d,maxopen=3):
    a=d.sort_values('entry_time_ms'); open_=[]; n=0
    for en,ex in zip(a.entry_time_ms.values,a.exit_time_ms.values):
        open_=[x for x in open_ if x>en]
        if len(open_)<maxopen: open_.append(ex); n+=1
    return n
def taken_month(d):
    d=d.assign(m=d.entry_t.dt.to_period('M')); c=[taken(g) for _,g in d.groupby('m')]; return np.median(c)
per=[('2020-12-01','2023-01-01'),('2023-01-01','2025-01-01'),('2025-01-01','2027-01-01')]
out=[]; P=out.append
P('## T1. Trade statistics per row (7 pairs, live exit rules at LEVERAGE 2, five windows = 2,222 days, RISK 1 % (rows with a trade above the 1.9x notional cap at 1 % were rerun at 0.25 %, see column cap; R = ret / risk); costs 5 bps fee + 5 bps slippage per fill)\n')
P('Months = 73.0 (2,222 days), years = 6.09. "Taken" = entries a three-slot book accepts when run through the whole history in time order. Exits: stop / signal exit / end of window (the lock sells half in place and is not an exit; the 2R target is off with the trailing stop).\n')
P('| row | signal / trend / channel | trades | per month (7 pairs) | per month taken, 3 slots | win % | avg R | median R | PF | total R | R / yr | median / p90 hold h | exits stop / signal / end | median stop % | median first position x acct (f=0.30, cap 9.5) | cap > 1.9 |'); P('|'+'---|'*16)
st={}
for r,desc in ROWS.items():
    d=D[r]; R=d.R; s=st_(d); st[r]=s
    rs=d.reason.value_counts(); ex=' / '.join(f"{100*rs.get(k,0)/len(d):.0f} %" for k in ('stop','signal','end'))
    fp=np.median(np.minimum(0.30/d.stop_pct,C_LIVE)); capn=int((RISK[r]/d.stop_pct>1.9).sum()); capold=int((0.01/d.stop_pct>1.9).sum())
    P(f"| {r} | {desc} | {len(d)} | {len(d)/MONTHS:.1f} | {taken(d)/MONTHS:.1f} | {s['win']:.1f} | {s['avg']:+.3f} | {s['med']:+.2f} | {s['pf']:.2f} | {s['tot']:+.1f} | {s['tot']/YEARS:+.1f} | {d.hold_h.median():.0f} / {d.hold_h.quantile(.9):.0f} | {ex} | {100*d.stop_pct.median():.2f} | {fp:.1f} | {capold} at 1 % -> {capn} |")
P('\n### T1b. Periods and sides (avg R)\n')
P('| row | 2020-12..22 | 2023-24 | 2025-26 | long | short | n long / short |'); P('|---|---|---|---|---|---|---|')
for r in ROWS:
    d=D[r]; pr=[d[(d.entry_t>=a)&(d.entry_t<b)].R.mean() for a,b in per]; lg=d[d.side=='long']; sh=d[d.side=='short']
    P(f"| {r} | {pr[0]:+.3f} | {pr[1]:+.3f} | {pr[2]:+.3f} | {lg.R.mean():+.3f} | {sh.R.mean():+.3f} | {len(lg)} / {len(sh)} |")
P('\n## T2. Costs (R units of the 1 % risk)\n')
P('Costs are charged at the fills (fee on the notional, slippage in the fill price), so a trade list does not allow an exact recomputation of half costs (the stop and exit prices move with the slippage). Method: three full lab runs per row: full costs, half costs (2.5 + 2.5 bps), zero costs (gross, before fees and slippage; funding is included in all three). Costs in R = gross total R minus net total R of the same row.\n')
P('| row | trades | gross total R (0 bps) | net total R (5+5) | costs total R | costs per trade R | net total R at half costs (2.5+2.5) | avg R full / half / gross | trades half vs full |'); P('|---|---|---|---|---|---|---|---|---|')
for r in ROWS:
    g=D[r+'z']; n=D[r]; h=D[r+'h']
    P(f"| {r} | {len(n)} | {g.R.sum():+.1f} | {n.R.sum():+.1f} | {g.R.sum()-n.R.sum():.1f} | {(g.R.sum()-n.R.sum())/len(n):.3f} | {h.R.sum():+.1f} | {n.R.mean():+.3f} / {h.R.mean():+.3f} / {g.R.mean():+.3f} | {len(h)} vs {len(n)} |")
# T3
def cum(d,f,pool,Hs=(1,3,12)):
    mths,draws=draws_for(pool); a=arr(d); bl=blocks(a,mths); o={}
    for H in Hs:
        E,S,_=boot(*bl,draws,H,SLOT,f,3,True,C_LIVE); Ef,_,_=boot(*bl,draws,H,SLOT,f,3,False,C_LIVE)
        o[H]=((S==1).mean(),(S==2).mean(),float(np.median(Ef)))
    return o
P('\n## T3. Account (start 54, goal 1000, ruin below 12, three slots, capm 9.5, month-block bootstrap, 2000 paths, pool all months 2021-01..2026-11)\n')
P('Cell = P(goal) % / P(ruin) %, median end equity, after 1, 3 and 12 months. "Median trades in the first month" = trades a three-slot book takes in a calendar month starting empty (median over the 71 months of the pool), the bootstrap itself draws whole months.\n')
for lab,key in (('net costs (5+5 bps)',''),('half costs (2.5+2.5 bps)','h')):
    for f in (0.30,0.10):
        P(f'\n**{lab}, f={f:.2f}**\n'); P('| row | 1 month | 3 months | 12 months | median trades taken in a month |'); P('|---|---|---|---|---|')
        for r in ROWS:
            d=D[r+key]; o=cum(d,f,'all'); c=lambda H:f"{100*o[H][0]:.1f} / {100*o[H][1]:.0f}, {o[H][2]:.0f}"
            P(f"| {r} | {c(1)} | {c(3)} | {c(12)} | {taken_month(d):.0f} |")
open('fout5b/tables.md','w').write('\n'.join(out)+'\n')
pd.to_pickle({r:(len(D[r]),st[r]) for r in ROWS},'fout5b/f5.pkl'); print('ok')
