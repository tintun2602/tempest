"""Fast-signal study tables -> fout5/fivemin_report.md"""
import sys; sys.path.insert(0,'/tmp/claude-0/s/992696304241/scratchpad/labsim')
from s_lib import *
ROWS={'F0':'BASE 4h/1d/96','F1':'5m/1d/96','F2':'5m/4h/96','F3':'5m/1h/96','F4':'5m/1d/288','F5':'15m/1d/96','F6':'15m/4h/96','F7':'15m/1h/96'}
D={}
for r in ROWS:
    for cs in ('','h','z'):
        D[r+cs]=load_s(r+('r' if r in ('F3','F7') else '')+cs,0,0.0025 if r in ('F3','F7') else 0.01,False,'fout5')[0]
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
P('## T1. Trade statistics per row (7 pairs, live exit rules at LEVERAGE 2, five windows = 2,222 days, RISK 1 % (F3 and F7 at RISK 0.25 % because their tight stops exceeded the 1.9x notional cap at 1 %; R = ret / risk in both cases); costs 5 bps fee + 5 bps slippage per fill)\n')
P('Months = 73.0 (2,222 days), years = 6.09. "Taken" = entries a three-slot book accepts when run through the whole history in time order. Exits: stop / signal exit / end of window (the lock sells half in place and is not an exit; the 2R target is off with the trailing stop).\n')
P('| row | signal / trend / channel | trades | per month (7 pairs) | per month taken, 3 slots | win % | avg R | median R | PF | total R | R / yr | median / p90 hold h | exits stop / signal / end | median stop % | median first position x acct (f=0.30, cap 9.5) | cap > 1.9 |'); P('|'+'---|'*16)
st={}
for r,desc in ROWS.items():
    d=D[r]; R=d.R; s=st_(d); st[r]=s
    rs=d.reason.value_counts(); ex=' / '.join(f"{100*rs.get(k,0)/len(d):.0f} %" for k in ('stop','signal','end'))
    fp=np.median(np.minimum(0.30/d.stop_pct,C_LIVE)); capn=int(((0.0025 if r in ('F3','F7') else 0.01)/d.stop_pct>1.9).sum()); capold=int((0.01/d.stop_pct>1.9).sum())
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
open('fout5/tables.md','w').write('\n'.join(out)+'\n')
pd.to_pickle({r:(len(D[r]),st[r]) for r in ROWS},'fout5/f5.pkl'); print('ok')
