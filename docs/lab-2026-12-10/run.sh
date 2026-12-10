#!/bin/bash
# usage: run.sh <variant A|B|E> <end_days_ago> <leverage> <risk_pct> <pairs-csv> <outfile> [lab_days]
V=$1; END=$2; LEV=$3; RISK=$4; PAIRS=$5; OUT=$6; DAYS=${7:-730}
BIN=SCRATCH/target-lab/release/tempest
# break-even: 75% ROI at 30x = 2.5% price move -> scale with leverage
BE=$(python3 -c "print(2.5*$LEV)")
common="MODE=lab LAB_MARKET=futures BINANCE_API_KEY=x BINANCE_API_SECRET=x QUOTE_ASSET=USDT STRATEGY=breakout TREND_INTERVAL=1d SIGNAL_INTERVAL=4h LEVERAGE=$LEV RISK_PER_TRADE_PCT=$RISK LAB_END_DAYS_AGO=$END TRADING_PAIRS=$PAIRS LAB_DAYS=$DAYS LOG_LEVEL=warn LAB_TRADES_CSV=$OUT LAB_ARCHIVE_CACHE=SCRATCH/labsim/cache"
case $V in
 E) var="BREAKEVEN_ROI_PCT=$BE TRAILING_STOP_ATR=2 LOCK_RSI=15 LOCK_PCT=50 ENTRY_RSI_1H=25 LAB_KEEP_PCT=50 LAB_KEEP_FROM=2.5";;
 B) var="BREAKEVEN_ROI_PCT=$BE TRAILING_STOP_ATR=2 LOCK_RSI=15 LOCK_PCT=50 ENTRY_RSI_1H=25";;
 K) var="BREAKEVEN_ROI_PCT=$BE TRAILING_STOP_ATR=2 LOCK_RSI=15 LOCK_PCT=50 ENTRY_RSI_1H=25";;
 A) var="TRAILING_STOP_ATR=2";;
esac
env $common $var $BIN > ${OUT%.csv}.log 2>&1
