#!/bin/bash
# usage: s_run.sh <name> <end_days_ago> <lab_days> [RISK_PCT]   (extra LAB_* / flags come from the environment)
# Same rules as run3.sh (4h / 96 bars / 1h gate on / live rules at LEVERAGE=2), output in fout5b/.
N=$1; END=$2; DAYS=$3; RISK=${4:-1}
BIN=/tmp/claude-0/s/992696304241/scratchpad/target-lab/release/tempest
SIM=/tmp/claude-0/s/992696304241/scratchpad/labsim
OUT=$SIM/fout5b/${N}_e${END}_d${DAYS}.csv
rm -f ${OUT%.csv}_adds.csv
env LAB_ADDS_CSV=${OUT%.csv}_adds.csv MODE=lab LAB_MARKET=futures BINANCE_API_KEY=x BINANCE_API_SECRET=x QUOTE_ASSET=USDT STRATEGY=${F_STRAT:-breakout} TREND_INTERVAL=${F_TREND:-1d} SIGNAL_INTERVAL=${F_SIG:-4h} LEVERAGE=2 RISK_PER_TRADE_PCT=$RISK LAB_END_DAYS_AGO=$END TRADING_PAIRS=BTCUSDT,ETHUSDT,BNBUSDT,XRPUSDT,SOLUSDT,DOGEUSDT,ADAUSDT LAB_DAYS=$DAYS LOG_LEVEL=warn LAB_TRADES_CSV=$OUT LAB_ARCHIVE_CACHE=$SIM/cache BREAKEVEN_ROI_PCT=5 TRAILING_STOP_ATR=2 LOCK_RSI=15 LOCK_PCT=50 LAB_KEEP_PCT=15 LAB_KEEP_FROM=2.5 LAB_BREAKOUT_BARS=${F_BARS:-96} ENTRY_RSI_1H=${F_GATE:-25} $BIN > ${OUT%.csv}.log 2>&1
