#!/bin/bash
cd SCRATCH/labsim
P=BTCUSDT,ETHUSDT,BNBUSDT,XRPUSDT
for k in 10 15 20 40 45; do n=K${k}_2.5
  for w in 0 730 1460; do LAB_KEEP_PCT=$k LAB_KEEP_FROM=2.5 ./run.sh K $w 2 1 $P kout/${n}_w${w}.csv 730 & done
  for e in 700 1430; do LAB_KEEP_PCT=$k LAB_KEEP_FROM=2.5 ./run.sh K $e 2 1 $P kout/${n}_fill${e}.csv 100 & done
  wait
done
echo done > kout/ALLDONE2
