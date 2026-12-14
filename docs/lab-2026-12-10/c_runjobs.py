#!/usr/bin/env python3
"""python3 c_runjobs.py <stage>; stages: pre (A M4 prefetch of 5m data), all (every row not yet run)"""
import subprocess, sys, os
from concurrent.futures import ThreadPoolExecutor
SIM='/tmp/claude-0/s/992696304241/scratchpad/labsim'
WIN=[(4,730),(734,730),(1464,730),(704,100),(1434,100)]
PYR=dict(LAB_PYRAMID_N='3',LAB_PYRAMID_STEP_ATR='0.5',LAB_PYRAMID_STOP='S1',LAB_PYRAMID_KEEP='0.5')
MODES={'M0':{},'M1':dict(LAB_STOP_INTERVAL='1h'),
 'M2':dict(LAB_STOP_INTERVAL='1h',LAB_RATCHET='bar'),'M3':dict(LAB_STOP_INTERVAL='1h',LAB_RATCHET='bar',LAB_ADD_STOP='bar'),
 'M4':dict(LAB_STOP_INTERVAL='5m'),'M5':dict(LAB_STOP_INTERVAL='5m',LAB_RATCHET='bar'),'M6':dict(LAB_STOP_INTERVAL='5m',LAB_RATCHET='bar',LAB_ADD_STOP='bar')}
def rows():
    J=[]
    for m in ('M0','M1','M2','M4','M5'): J.append((f'C_A_{m}',dict(MODES[m])))
    for f in ('0.30','0.20'):
        for m in MODES:
            e=dict(PYR); e.update(MODES[m]); e.update(LAB_PYRAMID_LIQ=f'{f}:3',LAB_PYRAMID_MAXX=f'{f}:10:9.5')
            J.append((f'C_B{int(float(f)*100)}_{m}',e))
    return J
def run(a):
    name,env,end,days=a
    if os.path.exists(f'{SIM}/cout/{name}_e{end}_d{days}_adds.csv') and 'LAB_REPORT' in open(f'{SIM}/cout/{name}_e{end}_d{days}.log',errors='ignore').read(): return
    e=dict(os.environ); e.update(env); e['LAB_TRADES_HELD']='1'; e['LAB_NOW_MS']='1797260400000'
    subprocess.run([f'{SIM}/c_run.sh',name,str(end),str(days),'1'],env=e,check=True)
if __name__=='__main__':
    J=rows()
    if sys.argv[1]=='pre': J=[j for j in J if j[0]=='C_A_M4']
    tasks=[(n,e,en,d) for n,e in J for en,d in WIN]
    with ThreadPoolExecutor(4) as ex: list(ex.map(run,tasks))
    print('done',sys.argv[1],len(tasks))
