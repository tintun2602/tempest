#!/usr/bin/env bash
# Push a status report to a private status repo (default tintun2602/diablo;
# a fork sets STATUS_REPO and STATUS_EMAIL in /etc/tempest/bot.env): bot state, the
# deployed commit, trades and errors from the bot's log, the non-secret
# settings, the latest nightly lab report. Run every 10 minutes by cron and after every deploy (both from apply.sh).
# Does nothing until the deploy key /root/.ssh/diablo_deploy exists.
set -uo pipefail
key=/root/.ssh/diablo_deploy
[[ -f "$key" ]] || exit 0
work=/var/lib/tempest/diablo
export GIT_SSH_COMMAND="ssh -i $key -o IdentitiesOnly=yes -o StrictHostKeyChecking=accept-new"
# STATUS_REPO / STATUS_EMAIL from bot.env, read without sourcing the file.
conf() { grep -E "^$1=" /etc/tempest/bot.env 2>/dev/null | tail -1 | cut -d= -f2- | tr -d "\"'"; }
repo=$(conf STATUS_REPO); repo=${repo:-git@github.com:tintun2602/diablo.git}
email=$(conf STATUS_EMAIL); email=${email:-tintunn26@gmail.com}
git_id=(-c user.name="tempest-server" -c user.email="$email")

if [[ ! -d "$work/.git" ]]; then
  git clone --quiet "$repo" "$work" || exit 1
fi
cd "$work"
git fetch --quiet origin main && git reset --quiet --hard origin/main

# Belt and braces: the bot never logs credentials, but anything shaped like a
# key, secret or Telegram token is blanked before it is written.
scrub() {
  sed -E -e 's/\x1b\[[0-9;]*m//g' \
         -e 's/[0-9]{6,}:[A-Za-z0-9_-]{30,}/[redacted]/g' \
         -e 's/[A-Za-z0-9]{40,}/[redacted]/g'
}
bot=tempest-bot-1
block() { echo '```'; cat; echo '```'; }

{
  echo "# Tempest status"
  echo
  echo "Reported $(date -u '+%Y-%m-%d %H:%M UTC') by the server."
  echo
  echo "## Server"
  {
    echo "deployed commit: $(cut -c1-7 /var/lib/tempest/deployed-commit 2>/dev/null || echo unknown)"
    docker inspect -f 'bot container: running={{.State.Running}} since {{.State.StartedAt}}, restarts {{.RestartCount}}' "$bot" 2>&1
    uptime
    free -m | head -2
    df -h / | tail -1
  } | block
  echo
  echo "## Positions and stop/target orders (watch mode, read by the bot)"
  if [[ -f /var/lib/tempest/bot/book.md ]]; then
    scrub < /var/lib/tempest/bot/book.md | block
  else
    echo "Not written yet (only in watch mode)."
  fi
  echo
  echo "## Settings (no keys, secrets or tokens)"
  # As the bot sees them: the git settings.env wins over bot.env.
  docker exec "$bot" env 2>/dev/null | grep -v -E 'KEY|SECRET|TOKEN|^PATH=|^HOSTNAME=|^HOME=' | sort | scrub | block
  echo
  echo "## Trades, exits, starts and problems, last 24 h"
  docker logs --since 24h "$bot" 2>&1 | scrub \
    | grep -E 'LONG|SHORT|closed|ERROR|WARN|started|Equity|New UTC|no stop|rate limit|banned' \
    | tail -80 | block
  echo
  echo "## Nightly lab (latest LAB_REPORT, run 01:17 UTC)"
  lab=$(ls -1t /var/log/tempest/lab-*.log 2>/dev/null | head -1)
  if [[ -n "$lab" ]]; then
    { echo "log: $(basename "$lab")"; grep -h 'LAB_REPORT' "$lab" | tail -1; } | scrub | block
  else
    echo "No lab log yet."
  fi
  echo
  echo "## Meme paper test (one line per day; CSVs in meme/)"
  meme=/var/lib/tempest/meme
  if [[ -f "$meme/summary.txt" ]]; then
    # Once a day, the latest summary becomes that day's line.
    today=$(date -u +%F)
    grep -q "^$today " "$meme/daily.txt" 2>/dev/null \
      || echo "$today $(paste -sd'|' "$meme/summary.txt")" >> "$meme/daily.txt"
    mkdir -p meme
    cp -f "$meme"/daily.txt "$meme"/trades.csv "$meme"/filtered.csv meme/ 2>/dev/null
    git add meme 2>/dev/null
    cp -f "$meme"/trades_v2.csv "$meme"/filtered_v2.csv meme/ 2>/dev/null
    git add meme 2>/dev/null
    {
      cat "$meme/daily.txt"
      echo "now:"; cat "$meme/summary.txt"; cat "$meme/round.txt" 2>/dev/null
      echo "resources (cpu, memory):"
      docker stats --no-stream --format '{{.Name}} {{.CPUPerc}} {{.MemUsage}}' "$bot" tempest-meme-1 2>&1
    } | scrub | block
  else
    echo "Not started."
  fi
  echo
  echo "## Last 30 log lines"
  docker logs --tail 30 "$bot" 2>&1 | scrub | block
} > status.md

git add status.md
git "${git_id[@]}" commit --quiet -m "status $(date -u '+%Y-%m-%d %H:%M UTC')" || exit 0
git push --quiet origin HEAD:main
