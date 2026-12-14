import sys,os,glob; sys.path.insert(0,'/tmp/claude-0/s/992696304241/scratchpad/research/broad')
import bp
alt=json.load(open('/tmp/claude-0/s/992696304241/scratchpad/research/taker/coins30.json')) if False else None
import json
alt=json.load(open('/tmp/claude-0/s/992696304241/scratchpad/research/taker/coins30.json'))
seven=['BTCUSDT','ETHUSDT','BNBUSDT','XRPUSDT','SOLUSDT','DOGEUSDT','ADAUSDT']
for s in alt:
    for f in glob.glob(f'alt/k-{s}-*.zip'):
        m=f.split(f'k-{s}-')[1]; dst=f'k1h/{s}-{m}'
        if not os.path.exists(dst): os.symlink(os.path.abspath(f),dst)
    for f in glob.glob(f'alt/f-{s}-*.zip'):
        m=f.split(f'f-{s}-')[1]; dst=f'fr/{s}-{m}'
        if not os.path.exists(dst): os.symlink(os.path.abspath(f),dst)
U=seven+[s for s in alt if s not in seven]
def ff(sym):
    fs=sorted(glob.glob(bp.B+f'k1h/{sym}-*.zip')); m=fs[0].split(f'{sym}-')[-1][:7]
    if m<='2020-12': return bp.T0
    y,mm=map(int,m.split('-')); mm+=1
    if mm==13: y+=1; mm=1
    return bp.ms(f'{y}-{mm:02d}-01')
bp.COINS=U; bp.first_full=ff
from fams import *
import fams
p=bp.build_panel(DEV1); print('alt universe',len(U),'eligible at 2021-07:',int(p.elig[np.searchsorted(p.T,ms('2021-07-01'))].sum()),'2023-07:',int(p.elig[np.searchsorted(p.T,ms('2023-07-01'))].sum()))
for fam,q in [('F4',dict(L=168,hold=8,k=1,mode='mom')),('F4',dict(L=168,hold=8,k=2,mode='mom')),('F1',dict(avg=0,k=2,hold=24,mode='long',thr=True)),('F3',dict(L=168,hold=24,k=2,mode='mom',wt='eq'))]:
    W=build_W(p,fam,q); ev=evaluate(p,W,DEV0,DEV1); r=summarize(ev,DEV0,DEV1,q['hold'])
    print(fam,q,'mean',round(r['mean_bps'],1),'t',round(r['t'],2),'years',{k:round(v) for k,v in r['year'].items()},'nofund t',round(r['nofund_t'],2))
