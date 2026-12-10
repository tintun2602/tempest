#!/bin/bash
cd SCRATCH/labsim
P=BTCUSDT,ETHUSDT,BNBUSDT,XRPUSDT,SOLUSDT,DOGEUSDT,ADAUSDT,LINKUSDT,AVAXUSDT,LTCUSDT
for L in 5 30; do for V in E B A; do for w in 0 730 1460; do
  [ -f out/${V}_L${L}_w${w}_r1.csv ] && [ $V$L = E5 ] && continue
  ./run.sh $V $w $L 1 $P out/${V}_L${L}_w${w}_r1.csv 730 &
done; wait; done; done
# audit 6: risk 2, window 0
./run.sh E 0 5 2 $P out/E_L5_w0_r2.csv 730 &
./run.sh E 0 30 2 $P out/E_L30_w0_r2.csv 730 &
./run.sh E 0 3 1 $P out/E_L3_w0_r1.csv 730 &
wait
echo done > out/ALLDONE
