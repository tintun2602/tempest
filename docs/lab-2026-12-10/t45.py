import sys; sys.path.insert(0,'.')
from load import *; from simlib import *
t=pd.read_pickle('lab_trades_all.pkl'); rb=pd.read_pickle('t3_boot.pkl'); ra=pd.read_pickle('t3_roll.pkl')
out=open('tables_t345.md','w')
def P(x=''): out.write(x+'\n')
pc=lambda x:f'{100*x:.0f}'
# T3 boot tables
P('## T3a. Month-block bootstrap (2000 paths); P(goal)/P(ruin) in %, final equity median [p25-p75] from the run that does not stop at the goal')
for pn in rb.pool.unique():
    for H in (12,24):
        for mo in (2,3):
            P(f'\n**pool {pn}, horizon {H} months, max_open {mo}** (cell: P(goal)/P(ruin) | median [p25-p75] USDC)\n')
            P('| var / universe | '+' | '.join(f'f={f}%' for f in sorted(rb.f.unique()))+' |'); P('|---|'+'---|'*rb.f.nunique())
            for V in 'EBA':
                for u in (4,10):
                    d=rb[(rb.pool==pn)&(rb['var']==V)&(rb.univ==u)&(rb.mo==mo)].sort_values('f')
                    P(f'| {V} / {u}p | '+' | '.join(f"{pc(r[f'P{H}'])}/{pc(r[f'ruin{H}'])} {r[f'med{H}']:.0f} [{r[f'p25_{H}']:.0f}-{r[f'p75_{H}']:.0f}]" for _,r in d.iterrows())+' |')
P('\n## T3b. Rolling starts (1st of each month, windows that fit data 2021-01..2026-11); cell as above; n starts: '+f"12m={int(ra.nst12.iloc[0])}, 24m={int(ra.nst24.iloc[0])}\n")
for H in (12,24):
    for mo in (2,3):
        P(f'\n**horizon {H} months, max_open {mo}**\n')
        P('| var / universe | '+' | '.join(f'f={f}%' for f in sorted(ra.f.unique()))+' |'); P('|---|'+'---|'*ra.f.nunique())
        for V in 'EBA':
            for u in (4,10):
                d=ra[(ra['var']==V)&(ra.univ==u)&(ra.mo==mo)].sort_values('f')
                P(f'| {V} / {u}p | '+' | '.join(f"{pc(r[f'P{H}'])}/{pc(r[f'ruin{H}'])} {r[f'med{H}']:.0f} [{r[f'p25_{H}']:.0f}-{r[f'p75_{H}']:.0f}]" for _,r in d.iterrows())+' |')
# T4
SLOT=31*86400000.0; NP=2000
rng=np.random.default_rng(12345)
P('\n## T4. Small-account realism: E, 10 pairs, max_open 2, BTC trade skipped when f*equity/(stop distance in price) < 0.002 BTC\n')
P('| pool | H | f | P(goal) base | P(ruin) base | P(goal) min-qty | P(ruin) min-qty | median base | median min-qty | BTC trades skipped / path (avg) |'); P('|---|---|---|---|---|---|---|---|---|---|')
for pn,(m0,m1) in {'all 2021-01..2026-11':('2021-01','2026-11'),'2023-01..2026-11':('2023-01','2026-11')}.items():
    months=pd.period_range(m0,m1,freq='M')
    draws=rng.integers(0,len(months),size=(NP,24)).astype(np.int64)
    for f in (0.15,0.20):
        for H in (12,24):
            r={}
            for lab,bm in (('base',0.0),('mq',0.002)):
                d=prep(t,'E',10,S4,btc_min=bm); bl=blocks(d,months)
                E,S,K=boot(*bl,draws,H,SLOT,f,2,True,0.0); Ef,_,_=boot(*bl,draws,H,SLOT,f,2,False,0.0)
                r[lab]=(summ(E,S),np.median(Ef),K.mean())
            P(f"| {pn} | {H} | {int(f*100)}% | {pc(r['base'][0]['Pgoal'])} | {pc(r['base'][0]['Pruin'])} | {pc(r['mq'][0]['Pgoal'])} | {pc(r['mq'][0]['Pruin'])} | {r['base'][1]:.0f} | {r['mq'][1]:.0f} | {r['mq'][2]:.1f} |")
d=prep(t,'E',10,S4); btc=d[d.symbol=='BTCUSDT']
P(f"\nBTC share of E/10p trades: {len(btc)}/{len(d)}; BTC stop distance in price: median {btc.dist.median():.0f} USDT (range {btc.dist.min():.0f}-{btc.dist.max():.0f}); min equity for 0.002 BTC at f=15%: median {0.002*btc.dist.median()/0.15:.0f} USDT, at f=20%: {0.002*btc.dist.median()/0.20:.0f} USDT.")
# leverage/margin-cap sensitivity
P('\n## T3c. Sensitivity: live margin cap (notional <= 0.95 x 30 x equity / max_open) applied per trade, E, f large; 24m, pool all\n')
P('| univ | max_open | f | P(goal) no cap | P(ruin) no cap | P(goal) capped | P(ruin) capped |'); P('|---|---|---|---|---|---|---|')
months=pd.period_range('2021-01','2026-11',freq='M'); draws=rng.integers(0,len(months),size=(NP,24)).astype(np.int64)
for u in (4,10):
    d=prep(t,'E',u,S4); bl=blocks(d,months)
    for mo in (2,3):
        for f in (0.30,0.40):
            E,S,_=boot(*bl,draws,24,SLOT,f,mo,True,0.0); a=summ(E,S)
            E,S,_=boot(*bl,draws,24,SLOT,f,mo,True,0.95*30/mo); b=summ(E,S)
            P(f"| {u} | {mo} | {int(f*100)}% | {pc(a['Pgoal'])} | {pc(a['Pruin'])} | {pc(b['Pgoal'])} | {pc(b['Pruin'])} |")
# T5
P('\n## T5. Best f for P(goal in 24 months) and P(goal)/P(ruin) at f=10/15/20 (bootstrap; max_open 2; both pools)\n')
P('| pool | var | universe | best f | P(goal)/P(ruin) at best f | f=10 | f=15 | f=20 |'); P('|---|---|---|---|---|---|---|---|')
for pn in rb.pool.unique():
    for u in (10,4):
        for V in 'EBA':
            d=rb[(rb.pool==pn)&(rb['var']==V)&(rb.univ==u)&(rb.mo==2)].set_index('f')
            bf=d.P24.idxmax()
            g=lambda f:f"{pc(d.loc[f,'P24'])}/{pc(d.loc[f,'ruin24'])}"
            P(f"| {pn} | {V} | {u}p | {bf}% | {g(bf)} | {g(10)} | {g(15)} | {g(20)} |")
P('\nSame, max_open 3:\n'); P('| pool | var | universe | best f | P(goal)/P(ruin) at best f | f=10 | f=15 | f=20 |'); P('|---|---|---|---|---|---|---|---|')
for pn in rb.pool.unique():
    for u in (10,4):
        for V in 'EBA':
            d=rb[(rb.pool==pn)&(rb['var']==V)&(rb.univ==u)&(rb.mo==3)].set_index('f')
            bf=d.P24.idxmax()
            g=lambda f:f"{pc(d.loc[f,'P24'])}/{pc(d.loc[f,'ruin24'])}"
            P(f"| {pn} | {V} | {u}p | {bf}% | {g(bf)} | {g(10)} | {g(15)} | {g(20)} |")
P('\nRolling starts, max_open 2, 24 months:\n'); P('| var | universe | best f | P(goal)/P(ruin) at best f | f=10 | f=15 | f=20 |'); P('|---|---|---|---|---|---|---|')
for u in (10,4):
    for V in 'EBA':
        d=ra[(ra['var']==V)&(ra.univ==u)&(ra.mo==2)].set_index('f'); bf=d.P24.idxmax()
        g=lambda f:f"{pc(d.loc[f,'P24'])}/{pc(d.loc[f,'ruin24'])}"
        P(f"| {V} | {u}p | {bf}% | {g(bf)} | {g(10)} | {g(15)} | {g(20)} |")
out.close(); print(open('tables_t345.md').read())
