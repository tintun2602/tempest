import pandas as pd
S7=['BTCUSDT','ETHUSDT','BNBUSDT','XRPUSDT','SOLUSDT','DOGEUSDT','ADAUSDT']
def f(p):
    x=pd.read_csv(p); return x[(x.strategy=='breakout')&x.symbol.isin(S7)].reset_index(drop=True)
pairs=[('C_A_M0','S_BASE0'),('C_A_M1','HS_BASE0'),('C_B30_M0','S_B_k1.5_f0.30_X10'),('C_B30_M1','HS_B_k1.5_f0.30_X10'),('C_B20_M0','S_B_k1.5_f0.20_X10'),('C_B20_M1','HS_B_k1.5_f0.20_X10')]
out=['| cout run | compared with (sout) | trades per window | sum ret per window | identical (trade rows, all columns incl. held/refused; add logs for B) |','|---|---|---|---|---|']
for a,b in pairs:
    ok=True;ns=[];ss=[]
    for e,d in [(4,730),(734,730),(1464,730),(704,100),(1434,100)]:
        x=f(f'cout/{a}_e{e}_d{d}.csv'); y=f(f'sout/{b}_e{e}_d{d}.csv'); ok&=x.equals(y[x.columns]) and len(x)==len(y); ns.append(len(x)); ss.append(float(x.ret.sum()))
        if '_B' in a:
            xa=pd.read_csv(f'cout/{a}_e{e}_d{d}_adds.csv'); ya=pd.read_csv(f'sout/{b}_e{e}_d{d}_adds.csv'); xa=xa[xa.symbol.isin(S7)].reset_index(drop=True); ya=ya[ya.symbol.isin(S7)].reset_index(drop=True); ok&=xa.equals(ya)
    out.append(f"| {a} | {b} | {' / '.join(map(str,ns))} | {' / '.join(f'{v:.6f}' for v in ss)} | {'yes' if ok else 'NO'} |")
open('cout/verify.md','w').write('\n'.join(out)+'\n'); print('\n'.join(out))
