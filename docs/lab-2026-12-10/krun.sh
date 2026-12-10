#!/bin/bash
cd SCRATCH/labsim
P=BTCUSDT,ETHUSDT,BNBUSDT,XRPUSDT
job(){ # name V keep from
  n=$1; V=$2; k=$3; fr=$4
  for w in 0 730 1460; do LAB_KEEP_PCT=$k LAB_KEEP_FROM=$fr ./run.sh $V $w 2 1 $P kout/${n}_w${w}.csv 730 & done
  for e in 700 1430; do LAB_KEEP_PCT=$k LAB_KEEP_FROM=$fr ./run.sh $V $e 2 1 $P kout/${n}_fill${e}.csv 100 & done
  wait
}
job E E 0 0; job B B 0 0
for v in 50/5 50/7.5 50/10 50/15 33/2.5 33/5 33/10 25/2.5 25/5 25/10; do k=${v%/*}; f=${v#*/}; job K${k}_${f} K $k $f; done
echo done > kout/ALLDONE
