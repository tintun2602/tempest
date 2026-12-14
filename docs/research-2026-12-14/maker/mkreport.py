import json,pandas as pd,grids
R=json.load(open('final_results.json')); fin=json.load(open('finalists.json'))['finalists']
tf=json.load(open('dev_touchfill_diag.json'))
def f(x,n=1): return f'{x:.{n}f}'
L=[]
A=L.append
rows=pd.concat([pd.read_csv(f'dev_{k}.csv').assign(fam=k) for k in grids.G])
ntot=len(rows)
A('# Maker-side (resting limit order) tactics on 5m candles: backtest report\n')
A('## Summary\n')
S=[
f'1. NOTHING PASSES. All {ntot} pre-declared configurations (7 families) lose money on DEV (2021-01 to 2024-06) at the 2 bps maker fee, and also at a 0 bps maker fee (best of all {ntot}: {rows.mean_m0.max():.2f} bps/trade) and with taker 5 bps. Zero configurations had mean net > 0, so zero reached the t>=3 bar.',
'2. No qualified finalist exists. To report TEST once anyway, the 8 least-bad DEV configurations (best mean per family, plus best two-sided wick catcher) were frozen in finalists.json (all flagged qualified=false) and run once on TEST (2024-07 to 2026-11). All 8 lose on TEST too, in every pair (0 of 7 positive pairs each), at 0 and 2 bps maker fee, under stress costs and under the harsher fill model.',
f'3. Best DEV mean net per trade by family (2 bps maker, 4 bps taker): wick catcher {rows[rows.fam=="F1_wick"]["mean"].max():.1f}, bands {rows[rows.fam=="F2_bands"]["mean"].max():.1f}, flush bids {rows[rows.fam=="F3_flush"]["mean"].max():.1f}, passive entry {rows[rows.fam=="F4_passive"]["mean"].max():.1f}, symmetric grid {rows[rows.fam=="F5_grid"]["mean"].max():.1f}, imbalance fade {rows[rows.fam=="F6a_imbalance"]["mean"].max():.1f}, BTC lead-lag {rows[rows.fam=="F6b_lead"]["mean"].max():.1f} bps.',
'4. The loss is not a fee problem. Before ANY cost (zero fees, zero slippage) the best configs average -2.1 to -7.7 bps per trade on DEV (finalist table, column gross). It is adverse selection: a resting limit fills when price trades through it, and what follows is on average against the fill. Limit take-profits win +13 to +84 bps (17-94 % of trades, depending on family) but stop-outs lose -47 to -182 bps (6-35 % of trades) and time exits lose on average (decomposition table).',
'5. Even the most generous fill model (fill when price merely touches the limit, 0 bps maker fee, 4 bps taker; DEV only, dev_touchfill_diag.json) leaves every finalist negative net (-2.4 to -9.4 bps) and gross within -0.3 to -5.7 bps. Nearest to zero gross: imbalance fade -0.26 bps, with only 7 000 trades.',
'6. The harsher fill model (2 bps through, drop the best 30 % of fills) makes things much worse (-23 to -58 bps), as expected; stress costs (x1.5 taker and slippage) cost a further 0.3-3 bps.',
'7. Results are stable across the three periods: DEV and TEST means differ by 0.5 to 1.4 bps per family, same sign in every year (2021-2026) and every pair. This is not a dataset or regime quirk.',
'8. Trend filter does not rescue the wick catcher: with-trend, against-trend and both-sides families all average -9 to -13 bps over their grids (F1 table). Quiet-regime filter on bands likewise does not (best bands is a quiet-regime config at -12.9).',
'9. What this does not rule out: strategies that rely on queue priority at the best bid/ask, rebates beyond maker 0 bps, order-book information (depth, imbalance at the touch) or sub-minute reaction. The bot polls once a minute and the data has only 1-minute bars; none of that can be tested here.',
'10. Maker execution alone (family 4) does cut costs (4 bps taker on entry becomes 2 bps maker), but the fill selection costs more than that: mean gross of the passive breakout entry is -3.1 bps on DEV and -3.5 bps on TEST.',
'11. Confidence: high that a positive edge is not available from these tactics under the stated fill and stop model (594 configs, 3.5 years DEV, 2.4 years TEST, 7 pairs, 0/594 positive). Medium on the absolute level of the loss, which depends on the pessimistic one-minute rules (stop wins ties, 1 bp through, entry and stop in one bar = stopped). Even without those rules (touch fills, 0 fees) nothing turns positive.',
'12. Leak checks: 200 random DEV timestamps, 10 configs, 16 000 order comparisons, plus 200 trigger-timestamps, 1 200 comparisons: 0 mismatches between orders from truncated and full data.',
'13. Recommendation for the bot: do not build resting-limit tactics of these kinds on 5-minute candles. Nothing here supports changing the live strategy.',
f'14. Configurations tried: {ntot} in total (F1 270, F2 128, F3 48, F4 96, F5 32, F6a 12, F6b 8). 8 run on TEST, once. No second round.',
'15. Not verified: the USDC contracts (USDT perpetuals used as proxy, per task), real queue position, real partial fills, real post-only rejects, funding payments (not included; holds are mean 3 to 40 minutes), and the 2 bps maker fee being the right standard rate.',
]
for s in S: A(s)
A('\n## Method (what was simulated)\n')
A('''- Data: 1-minute klines of 7 USDT perpetuals, 2020-12 to 2026-12, downloaded from data.binance.vision (all 7 pairs, the whole period, 595 files; 7 daily files for 2026-12-14 did not exist yet; XRP and SOL have a 5-day gap, filled flat at the previous close). 5-minute bars are built from the 1-minute bars (bar k = minutes 5k..5k+4). DEV runs load only data before 2024-07-01; TEST data was first loaded by final.py after finalists.json was written.
- Orders are decided at a 5-minute close (inputs: bars up to and including it). They are live from the 1-minute bar starting one minute after the close for exactly five 1-minute bars; the next decision replaces or cancels them with the same one-minute lag. Order lifetime of K bars (families 3, 4, 6) is implemented by re-issuing the same order at the next decisions unless a newer order replaces it. Each order fills at most once.
- Post-only sanity: a buy limit must be <= the decision bar's close, a sell limit >= it, else no order.
- Fill: buy fills at the limit if a 1-minute low is <= limit x (1 - 1 bp) (2 bps in the harsher model). Mirror for sells. Exits by limit use the same rule and are live from the bar after the fill.
- Stops: stop-market, trigger when the bar trades at the stop; fill at the stop minus 5 bps (or at the open if the bar opened through), taker fee. Entry and own stop in the same 1-minute bar = stopped. If stop and take-profit are touched in the same bar the stop wins. Time exit: market at the open of the bar N x 5 minutes after the fill, taker fee plus slippage 1 bp (BTC, ETH) or 2 bps (others).
- One position per pair for F1-F4 and F6 (a second signal while in a position is ignored; the cancel of the other-side order is treated as instant, a small simplification). F5 allows one long and one short at the same time, each with a floating exit quote at close +/- e x ATR re-set every 5-minute bar, a fixed stop from the fill, and a time flatten.
- Costs: net bps are of entry notional. Maker 2 bps per maker fill (0 bps reported as "maker 0"), taker 4 bps (5 bps reported as "taker 5"), stress = taker fee and all slippage x1.5 with 2 bps maker. Funding not included.
- Harsher fill model: 2 bps through, then the 30 % best trades by net P&L are dropped (pooled over pairs).
- Statistics: orders = order instances that were live while the pair was flat; fill % = trades / orders (above 100 % is impossible since each order fills at most once; includes both sides); t = mean of daily P&L sums (all 7 pairs, days without trades count as zero, daily sum of net bps) / its standard error; R = net return / stop distance; worst day and max drawdown are in bps of notional summed over pairs (one unit of notional per trade).
- ATR = 14-bar simple mean of true range on 5-minute bars (bar included). Trend = sign(previous completed daily close minus its EMA200 span-200 weighted from the start of data; first 100 days no trend, no trade in trend modes).
- Engine unit tests (t_engine.py): not-live-yet bar does not fill, 1 bp rule, TP, entry and stop same bar, stop beats TP, time exit, open gap through the stop, order expiry after five bars: all pass.''')
A('\n## Pre-declared grids (written in grids.py before any run)\n')
for k,g in grids.G.items():
    n=sum(1 for _ in grids.configs(k)); A(f'- {k} ({n} configs): '+', '.join(f'{a}={v}' for a,v in g['axes'].items()))
A('''
Family definitions: F1 wick catcher: buy limit close - a ATR, sell limit close + a ATR, TP at fill -/+ b ATR, stop c ATR beyond the fill, time exit N bars; modes both-always, with-trend only, against-trend only. F2 bands: mean = EMA(W) or rolling VWAP(W) of 5m bars, sigma = rolling std of close over W, limits at mean -/+ k sigma, TP = the mean at decision, stop at mean -/+ (k+s) sigma, quiet filter = efficiency ratio over 48 bars < 0.25. F3 flush: down bar with body >= m ATR and volume >= q x median(288) -> buy limit d ATR below that bar's low, live K=3 decisions (squeeze mirror on up bars); the "ladder" is reduced to one level per run (different depths d are different runs), because the engine holds one entry order per side. F4 passive entry: signal = close beyond the prior 48/96-bar channel, or 12-bar return / (ATR x sqrt 12) >= z (1.5, 2.5); entry limit close -/+ p ATR, live K decisions, TP b ATR, stop 2 ATR, time exit N. F5 grid: bids/asks at close -/+ a ATR, exit quote close +/- e ATR re-set every bar, stop c ATR, flatten after N bars. F6a imbalance fade (own idea): taker-buy share of a 5m bar with imbalance <= -x and volume >= median -> buy limit d ATR below close (mirror), expecting that exhausted aggressive sellers get absorbed (liquidity-provision reversal). F6b lead-lag (own idea): BTC bar moved >= x BTC-ATR and this pair moved less than half as much -> passive entry in BTC's direction, expecting the laggard to catch up.''')
A('\n## DEV tables per family (best 6 of each family by mean net, 2 bps maker / 4 bps taker; DEV 2021-01 to 2024-06)\n')
cols=['cfg','trades','tpd','fill','mean','median','win','pf','t','R','hold','worst_day','worst_trade','maxdd','pairs_pos','mean_m0','mean_t5']
for k in grids.G:
    d=pd.read_csv(f'dev_{k}.csv').sort_values('mean',ascending=False)
    A(f'\n**{k}**: {len(d)} configs, mean>0 in {(d["mean"]>0).sum()}, t>=3 in {(d.t>=3).sum()}, median of means {d["mean"].median():.1f}, worst {d["mean"].min():.1f} bps\n')
    A('| config | trades | /day | fill % | mean | median | win % | PF | daily t | R | hold min | worst day | worst trade | max DD | pairs+ | mean m0 | mean tk5 |')
    A('|'+'---|'*17)
    for _,r in d.head(6).iterrows():
        A('| '+' | '.join([r.cfg.replace('|','/'),str(int(r.trades)),f(r.tpd),f(r.fill),f(r['mean'],2),f(r['median'],2),f(r.win,1),f(r.pf,2),f(r.t,1),f(r.R,2),f(r.hold,1),f(r.worst_day,0),f(r.worst_trade,0),f(r.maxdd,0),f"{int(r.pairs_pos)}/7",f(r.mean_m0,2),f(r.mean_t5,2)])+' |')
A('\n(F1 by mode, mean of grid means: ')
d=pd.read_csv('dev_F1_wick.csv'); d['mode']=d.cfg.map(lambda s:json.loads(s)['mode'])
A('; '.join(f'{m}: {v:.1f} bps (best {d[d["mode"]==m]["mean"].max():.1f})' for m,v in d.groupby('mode')['mean'].mean().items())+')')
A('\n## Finalists table (near-misses only; none met the DEV bar), DEV vs TEST\n')
A('Columns: mean net bps per trade. base = maker 2 / taker 4; m0 = maker 0; tk5 = taker 5; stress = taker and slippage x1.5; harsh = 2 bps through and best 30 % dropped; gross = no fees, no slippage; pairs+ = pairs with positive mean (of 7).\n')
A('| config | period | trades | /day | fill % | base | t | median | win % | PF | m0 | tk5 | stress | harsh | gross | pairs+ | hold | worst day | worst trade | max DD |')
A('|'+'---|'*20)
for r in R:
    b=r['base']; c=json.dumps(r['cfg']); 
    A('| '+' | '.join([r['family']+' '+c,r['period'],str(b['trades']),f(b['tpd']),f(b['fill']),f(b['mean'],2),f(b['t'],1),f(b['median'],1),f(b['win'],1),f(b['pf'],2),f(r['maker0']['mean'],2),f(r['taker5']['mean'],2),f(r['stress']['mean'],2),f(r['harsh']['mean'],2),f(r['gross']['mean'],2),f"{b['pairs_pos']}/7",f(b['hold'],1),f(b['worst_day'],0),f(b['worst_trade'],0),f(b['maxdd'],0)])+' |')
A('\n### Per pair (base, mean net bps)\n')
A('| config | period | '+' | '.join(['BTC','ETH','BNB','XRP','SOL','DOGE','ADA'])+' |'); A('|'+'---|'*9)
for r in R:
    pp=r['base']['per_pair']; A('| '+r['family']+' | '+r['period']+' | '+' | '.join((f(pp[s+'USDT'],1) if s+'USDT' in pp else 'n/a') for s in ['BTC','ETH','BNB','XRP','SOL','DOGE','ADA'])+' |')
A('\n### Per calendar year (base, mean net bps)\n')
A('| config | period | years |'); A('|---|---|---|')
for r in R: A('| '+r['family']+' | '+r['period']+' | '+', '.join(f'{y}: {v}' for y,v in r['base']['per_year'].items())+' |')
A('\n### DEV only, generous fills (touch = 0 bps through, 0 bps maker, 4 bps taker) and gross\n')
A('| config | trades | net | gross |'); A('|---|---|---|---|')
for t in tf: A(f"| {t['family']} {json.dumps(t['cfg'])} | {t['trades']} | {t['touch_fill_maker0_mean']:.2f} | {t['touch_fill_gross']:.2f} |")
A('\n## Decomposition of the best DEV config per family, by exit type (typ 0 = limit TP, 1 = stop, 2 = time exit, 3 = stop gap), net / gross bps\n')
dg=json.load(open('diag_dev.json'))
A('| family | exit | share % | trades | mean net | mean gross |'); A('|---|---|---|---|---|---|')
for k,v in dg.items():
    for t,x in v['by_type'].items(): A(f"| {k} | {t} | {x['share%']:.1f} | {int(x['n'])} | {x['net']:.1f} | {x['gross']:.1f} |")
A('\n## Count of configurations tried\n')
A(f'594 on DEV (F1 270, F2 128, F3 48, F4 96, F5 32, F6a 12, F6b 8), 8 on TEST (once each), plus 8 DEV-only touch-fill diagnostics of those 8. Nothing else was tried; no grid was changed after seeing results.')
A('\n## Leak checks (leak.py, extra.py)\n')
A('Orders computed from 1-minute data truncated at the close of a random 5-minute bar equal those from the full series: 200 random DEV timestamps x 10 configs (all 7 generators, incl. trend-dependent and cross-pair) x 8 order fields = 16 000 comparisons, 0 mismatches; plus 200 timestamps chosen where trigger families actually had an order (4 configs x 50) x 6 fields = 1 200 comparisons, 0 mismatches. Engine causality: a decision at bar k only affects 1-minute bars after the next minute (unit-tested).')
A('\n## Rule specification for configurations that pass TEST\n')
A('None passed, so there is nothing to implement. Live-bot notes for a future attempt: it would need post-only (GTX) limit orders, a cancel/replace each 5-minute close (one-minute polling means the new order is live about one minute late), exit limit plus separate stop-market orders (as Algo orders as now), and handling of partial fills (not modelled here: this backtest fills whole orders).')
A('\n## Files\n')
A('lib.py (engine, costs, stats), fam.py (order generators), grids.py (declared grids), devrun.py, dev_*.csv, finalists.json, final.py, final_results.json, leak.py, leak.log, extra.py, dev_touchfill_diag.json, diag.py, diag_dev.json, t_engine.py, build.py, dl.py. Data: /tmp/claude-0/s/992696304241/scratchpad/research/data1m/.')
open('report.md','w').write('\n'.join(L))
