import subprocess, os
from concurrent.futures import ThreadPoolExecutor
SIM='/tmp/claude-0/s/992696304241/scratchpad/labsim'
WIN=[(4,730),(734,730),(1464,730),(704,100),(1434,100)]
COST={'':{}, 'h':dict(TAKER_FEE_BPS='2.5',MAKER_FEE_BPS='1',SLIPPAGE_BPS='2.5'), 'z':dict(TAKER_FEE_BPS='0',MAKER_FEE_BPS='0',SLIPPAGE_BPS='0')}
ROWS={'F3':('5m','1h'),'F7':('15m','1h')}
def run(a):
    name,e_,end,days=a; e=dict(os.environ); e.update(e_); e.update(LAB_TRADES_HELD='1',LAB_NOW_MS='1797260400000',LAB_ONLY_BREAKOUT='1',LAB_NO_GRID='1')
    subprocess.run([f'{SIM}/f5_run.sh',name,str(end),str(days),'0.25'],env=e,check=True)
tasks=[(r+'r'+cs,dict(F_SIG=sg,F_TREND=tr,F_BARS='96',**COST[cs]),en,d) for cs in COST for r,(sg,tr) in ROWS.items() for en,d in WIN]
with ThreadPoolExecutor(4) as ex: list(ex.map(run,tasks))
print('done')
