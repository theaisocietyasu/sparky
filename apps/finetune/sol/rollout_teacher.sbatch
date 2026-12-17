#!/bin/bash
# Teacher rollout on a CPU node: Sparky engine + recorded Platform + logging proxy -> an OpenAI-compatible teacher.
# Usage: TEACHER_BASE_URL=... TEACHER_API_KEY=... VMODEL=qwen35-397b-a17b [HINT_FILE=...] \
#        sbatch rollout_teacher.sbatch LABEL CASES_DIR
# Never prints, logs, or writes TEACHER_API_KEY anywhere.
#SBATCH -J sparky-ft-rollout
#SBATCH -p htc
#SBATCH -q public
#SBATCH -N 1
#SBATCH -c 4
#SBATCH --mem=16G
#SBATCH -t 01:30:00
#SBATCH -o %x-%j.out
set -uo pipefail
ulimit -n $(ulimit -Hn)

# SPARKY_BENCH_DIR: engine build, llama.cpp, llama-server, recorded Platform. SPARKY_FT_DIR: venv, weights, data, models.
B=${SPARKY_BENCH_DIR:?set SPARKY_BENCH_DIR}
FT=${SPARKY_FT_DIR:?set SPARKY_FT_DIR}
REPO=${SPARKY_REPO:?set SPARKY_REPO to a sparky checkout}
LABEL=$1
CASES_DIR=$2
MODEL=${VMODEL:?set VMODEL}
UPSTREAM=${TEACHER_BASE_URL:?set TEACHER_BASE_URL}
[ -n "${TEACHER_API_KEY:-}" ] || { echo "no TEACHER_API_KEY in environment" >&2; exit 1; }

module load gcc/12.5.0 cuda-12.9.0-gcc-12.1.0 2>/dev/null || true

R=$FT/data/rollouts/$LABEL-$SLURM_JOB_ID
W=/tmp/sparky-ft-rollout-$SLURM_JOB_ID
mkdir -p $R $W/run/.sparky
trap 'kill $(jobs -p) 2>/dev/null; rm -rf $W' EXIT

read PX PP PE < <(python3 -c 'import socket
s=[socket.socket() for _ in range(3)]
[x.bind(("127.0.0.1",0)) for x in s]
print(*[x.getsockname()[1] for x in s])')

wait_http() { for _ in $(seq 1 $(( $2 * 5 ))); do curl -sf -o /dev/null "$1" && return 0; sleep 0.2; done; echo "timeout $1" >&2; return 1; }

echo "host=$(hostname) model=$MODEL cases=$CASES_DIR hint=${HINT_FILE:-none}" > $R/meta.txt

# 1. Start logging proxy (reads TEACHER_API_KEY from its environment, unset here after start)
$B/pvenv/bin/python $REPO/apps/finetune/teacher_proxy.py \
  --port $PX --upstream $UPSTREAM \
  --log $R/proxy_calls.jsonl \
  --system-hint-file "${HINT_FILE:-}" > $R/proxy.log 2>&1 &
unset TEACHER_API_KEY
wait_http http://127.0.0.1:$PX/health 60 || { tail -30 $R/proxy.log; exit 1; }

# 2. Start recorded Platform on a fresh copy of replay.jsonl
cp $B/evalrun/replay.jsonl $W/replay.jsonl
$B/pvenv/bin/python $B/evalrun/recorded_platform.py $PP $B/platform $REPO/apps/bench/corpus/pages.jsonl \
  $W/replay.jsonl > $R/platform.log 2>&1 &
wait_http http://127.0.0.1:$PP/health 120 || { tail -30 $R/platform.log; exit 1; }

# 3. Start Sparky engine pointed at our local proxy & recorded Platform with cfg.env
export SPARKY_CONFIG_FILE=$REPO/sparky.toml SPARKY_APP__ENV=eval SPARKY_APP__HTTP_ADDR=127.0.0.1:$PE
export SPARKY_APP__LOG_LEVEL=info SPARKY_ENGINE__BASE_URL=http://127.0.0.1:$PE
export SPARKY_MODEL__BASE_URL=http://127.0.0.1:$PX/v1 SPARKY_MODEL__API_KEY=proxy-local SPARKY_MODEL__NAME=$MODEL
export SPARKY_SANDBOX__ENABLED=true SPARKY_SANDBOX__REQUIRED=false SPARKY_SANDBOX__RUNTIME=wasm SPARKY_SANDBOX__EGRESS=false
export SPARKY_SANDBOX__WASM_PACKAGES=$B/wasm SPARKY_SANDBOX__WASM_CACHE=$B/evalrun/wasm-cache
export SPARKY_PROMPT__SANDBOX_RETRY_LINE=
source $B/evalrun/cfg.env
export SPARKY_PLATFORM__URL=http://127.0.0.1:$PP SPARKY_PLATFORM__TOKEN=eval-platform-token
export SPARKY_ENGINE__SERVICE_TOKEN=eval-token-not-a-secret SPARKY_EVALS__ENGINE_SERVICE_TOKEN=eval-token-not-a-secret
export SPARKY_EVALS__ENGINE_URL=http://127.0.0.1:$PE SPARKY_TELEMETRY__PHOENIX_URL= SPARKY_DISCORD__GUILD_ID=0

export SPARKY_MEMORY__KEY=$(head -c 32 /dev/urandom | base64)
export SPARKY_STORE__PATH=$W/run/sparky.db SPARKY_TRACE__DIR=$W/run/.sparky/traces
export SPARKY_SANDBOX__WASM_WORK=$W/run/sandbox SPARKY_EVALS__STATE_DIR=$W/run/.sparky
export SPARKY_EVALS__CASES_DIR=$CASES_DIR

(cd $W/run && exec $B/bin/engine) > $R/engine.log 2>&1 &
EPID=$!
wait_http http://127.0.0.1:$PE/health/live 300 || { tail -30 $R/engine.log; exit 1; }

t0=$(date +%s.%N)
(cd $REPO/apps/evals && $B/pvenv/bin/eval run --out $R/report.json) > $R/eval.txt 2>&1
rc=$?
t1=$(date +%s.%N)
echo "exit=$rc wall_s=$(echo "$t1 - $t0" | bc)" >> $R/meta.txt

kill $EPID; wait $EPID 2>/dev/null || true
tar -C $W/run/.sparky -czf $R/traces.tgz traces
echo "done" >> $R/meta.txt
