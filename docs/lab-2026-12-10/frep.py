import pandas as pd, numpy as np
S=pd.read_pickle('f_stats.pkl'); rb=pd.read_pickle('f_boot.pkl'); ra=pd.read_pickle('f_roll.pkl')
cf=[l.split() for l in open('configs.txt').read().strip().split('\n')]; names=[c[0] for c in cf]
out=open('freq_tables.md','w'); P=lambda x='':out.write(x+'\n')
pc=lambda x:f'{100*x:.0f}'
def bt(pool,n,u,mo,f,H):
    r=rb[(rb.pool==pool)&(rb.cfg==n)&(rb.u==u)&(rb.mo==mo)&(rb.f==f)].iloc[0]; return f"{pc(r[f'P{H}'])}/{pc(r[f'R{H}'])}"
def rl(n,u,mo,f,H):
    r=ra[(ra.cfg==n)&(ra.u==u)&(ra.mo==mo)&(ra.f==f)].iloc[0]; return f"{pc(r[f'rP{H}'])}/{pc(r[f'rR{H}'])}"
P('## T1a. Core statistics per config and universe (72 months; trades/month = signals taken by the lab, one slot per symbol, no cross-symbol limit)\n')
P('| config | univ | trades/mo | win % | avg R | median R | PF | total R | total R/yr | max loss streak | avg hold d | avg R long | avg R short | cost R/trade (fees+slip) |'); P('|'+'---|'*14)
for n in names:
    for u in ('4p','10p'):
        s=S[(n,u)]; P(f"| {n} | {u} | {s['tpm']:.1f} | {s['win']:.1f} | {s['avg']:+.3f} | {s['med']:+.2f} | {s['pf']:.2f} | {s['tot']:+.1f} | {s['ty']:+.1f} | {s['maxL']} | {s['hold']:.1f} | {s['lg']:+.3f} | {s['sh']:+.3f} | {s['cost']:.3f} |")
P('\n## T1b. By period (entry date): avg R (n) and total R\n')
P('| config | univ | avg R 2020-12..22 | 2023-24 | 2025-26 | total R 2020-12..22 | 2023-24 | 2025-26 |'); P('|'+'---|'*8)
for n in names:
    for u in ('4p','10p'):
        s=S[(n,u)]; P(f"| {n} | {u} | "+' | '.join(f"{s[f'avg{k}']:+.3f} ({s[f'n{k}']})" for k in range(3))+' | '+' | '.join(f"{s[f'tot{k}']:+.1f}" for k in range(3))+' |')
P('\n## T1c. Total R per calendar year of entry (2020 = December only)\n')
P('| config | univ | 2020 | 2021 | 2022 | 2023 | 2024 | 2025 | 2026 |'); P('|'+'---|'*9)
for n in names:
    for u in ('4p','10p'):
        s=S[(n,u)]; P(f"| {n} | {u} | "+' | '.join(f"{s[f'y{y}']:+.1f}" for y in range(2020,2027))+' |')
P('\n## T2. Month-block bootstrap (73 calendar months, 4000 resamples) 95 % interval of total R minus the baseline 4h/96/gate on\n')
P('Baseline 4p: n=354, +56.9 R, avg +0.161; baseline 10p: total +%.1f R. "vs 4p base" = config total (its universe) minus baseline 4-pair total; "vs same univ" = minus the baseline of the same universe. * = interval excludes 0.\n'%S[('4h_96_on','10p')]['tot'])
P('| config | univ | total R | diff vs 4p base [95 %] | diff vs same-universe base [95 %] |'); P('|---|---|---|---|---|')
for n in names:
    for u in ('4p','10p'):
        s=S[(n,u)]; a=s['ci4']; b=s['cis']; fa='*' if a[0]>0 or a[1]<0 else ''; fb='*' if b[0]>0 or b[1]<0 else ''
        P(f"| {n} | {u} | {s['tot']:+.1f} | {s['d4']:+.1f} [{a[0]:+.1f}, {a[1]:+.1f}]{fa} | {s['ds']:+.1f} [{b[0]:+.1f}, {b[1]:+.1f}]{fb} |")
P('\n## T3. Sizing: start 54, goal 1000, ruin <12; month-block bootstrap 2000 paths, same draws for every config; cell = P(goal)/P(ruin) %\n')
P('Columns: pool "all" = 2021-01..2026-11, 24 months unless 12m; f = risk fraction of equity per trade; mo = max_open. Last two columns: rolling starts (first of month, 48 starts of 24 months), f=20, mo 2 and 3. Full grid (f 10/15/20, mo 2/3/4, H 12/24, medians and quartiles at f=20 24m) in f_boot.csv and f_roll.csv.\n')
P('| config | univ | all 24m f10 mo2 | f15 mo2 | f20 mo2 | f20 mo3 | f20 mo4 | all 12m f20 mo2 | 2023+ 24m f20 mo2 | f20 mo3 | f20 mo4 | rolling 24m f20 mo2 | mo3 |'); P('|'+'---|'*13)
for n in names:
    for u in ('4p','10p'):
        P(f"| {n} | {u} | {bt('all',n,u,2,10,24)} | {bt('all',n,u,2,15,24)} | {bt('all',n,u,2,20,24)} | {bt('all',n,u,3,20,24)} | {bt('all',n,u,4,20,24)} | {bt('all',n,u,2,20,12)} | {bt('2023+',n,u,2,20,24)} | {bt('2023+',n,u,3,20,24)} | {bt('2023+',n,u,4,20,24)} | {rl(n,u,2,20,24)} | {rl(n,u,3,20,24)} |")
P('\n### Trades per month: signals in the lab vs taken when the slots are full (real order of history, ties BTC,ETH,BNB,XRP,SOL,DOGE,ADA,LINK,AVAX,LTC)\n')
P('| config | univ | signals/mo | taken mo2 | mo3 | mo4 |'); P('|---|---|---|---|---|---|')
for n in names:
    for u in ('4p','10p'):
        s=S[(n,u)]; P(f"| {n} | {u} | {s['tpm']:.1f} | {s['tk2']:.1f} | {s['tk3']:.1f} | {s['tk4']:.1f} |")
# T4 ranking
P('\n## T4. Ranking: configs with positive avg R in ALL three periods, sorted by total R per year\n')
for u in ('4p','10p'):
    P(f'\n**Universe {u}**\n'); P('| rank | config | total R/yr | avg R | PF | signals/mo | taken mo2 | taken mo3 | P(goal)/P(ruin) f20 24m mo2 (all / 2023+) | mo3 (all / 2023+) | min period avg R |'); P('|'+'---|'*11)
    ok=[n for n in names if all(S[(n,u)][f'avg{k}']>0 for k in range(3))]
    ok.sort(key=lambda n:-S[(n,u)]['ty'])
    for i,n in enumerate(ok,1):
        s=S[(n,u)]; P(f"| {i} | {n} | {s['ty']:+.1f} | {s['avg']:+.3f} | {s['pf']:.2f} | {s['tpm']:.1f} | {s['tk2']:.1f} | {s['tk3']:.1f} | {bt('all',n,u,2,20,24)} / {bt('2023+',n,u,2,20,24)} | {bt('all',n,u,3,20,24)} / {bt('2023+',n,u,3,20,24)} | {min(s[f'avg{k}'] for k in range(3)):+.3f} |")
    P(f'\nConfigs failing the three-period test ({u}), with the failing period(s) and the avg R there:\n'); P('| config | failing period(s) | total R/yr | avg R | signals/mo |'); P('|---|---|---|---|---|')
    pn=['2020-12..22','2023-24','2025-26']
    for n in names:
        if n in ok: continue
        s=S[(n,u)]; f=', '.join(f"{pn[k]} ({s[f'avg{k}']:+.3f})" for k in range(3) if not s[f'avg{k}']>0)
        P(f"| {n} | {f} | {s['ty']:+.1f} | {s['avg']:+.3f} | {s['tpm']:.1f} |")
out.close(); print(open('freq_tables.md').read()[:200])
