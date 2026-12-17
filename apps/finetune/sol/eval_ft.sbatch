#!/bin/bash
# Engine evals on one GPU node (writes to $SPARKY_FT_DIR/results/).
# Usage: CTX=32768 EXTRA=$SPARKY_BENCH_DIR/evalrun/cfg.env [GGUF=...] [ALIAS=...] \
#        sbatch eval_ft.sbatch LABEL ENGINE_BIN REPS SET=CASES_DIR [SET=CASES_DIR ...]
#SBATCH -J sparky-ft-eval
#SBATCH -p htc
#SBATCH -q public
#SBATCH -G a100:1
#SBATCH -N 1
#SBATCH -c 8
#SBATCH --mem=32G
#SBATCH -t 03:00:00
#SBATCH -o %x-%j.out
set -uo pipefail
ulimit -n $(ulimit -Hn)
# SPARKY_BENCH_DIR: engine build, llama.cpp, llama-server, recorded Platform. SPARKY_FT_DIR: venv, weights, data, models.
B=${SPARKY_BENCH_DIR:?set SPARKY_BENCH_DIR}
FT=${SPARKY_FT_DIR:?set SPARKY_FT_DIR}
REPO=${SPARKY_REPO:?set SPARKY_REPO to a sparky checkout}
LABEL=$1 ENGINE=$2 REPS=$3; shift 3
module load gcc/12.5.0 cuda-12.9.0-gcc-12.1.0
R=$FT/results/$LABEL-$SLURM_JOB_ID; mkdir -p $R
W=/tmp/sparky-ft-eval-$SLURM_JOB_ID; mkdir -p $W
trap 'kill $(jobs -p) 2>/dev/null; rm -rf $W' EXIT

read PM PP PE < <(python3 -c 'import socket
s=[socket.socket() for _ in range(3)]
[x.bind(("127.0.0.1",0)) for x in s]
print(*[x.getsockname()[1] for x in s])')
wait_http() { for _ in $(seq 1 $(( $2 * 5 ))); do curl -sf -o /dev/null "$1" && return 0; sleep 0.2; done; echo "timeout $1" >&2; return 1; }
{ hostname; echo "ctx ${CTX:-16384} extra ${EXTRA:-none} nocaps ${NOCAPS:-}"; [ -z "${EXTRA:-}" ] || cat "$EXTRA"; nvidia-smi --query-gpu=name,memory.total,driver_version --format=csv,noheader; echo "engine $ENGINE model ${ALIAS:-default} ${GGUF:-default} llama_extra ${LLAMA_EXTRA:-}"; sha256sum $ENGINE; } > $R/machine.txt

MODEL=${ALIAS:-unsloth/Qwen3.5-9B-GGUF:Q4_K_M}
$B/bin/llama-server -m ${GGUF:-$B/models/Qwen3.5-9B-Q4_K_M.gguf} --alias $MODEL --host 127.0.0.1 --port $PM \
  --ctx-size ${CTX:-16384} --parallel 2 --cache-type-k q8_0 --cache-type-v q8_0 --flash-attn on --n-gpu-layers 99 \
  --jinja --metrics ${LLAMA_EXTRA:-} > $R/llama.log 2>&1 &
wait_http http://127.0.0.1:$PM/health 3000 || { tail -30 $R/llama.log; exit 1; }
nvidia-smi --query-gpu=memory.used --format=csv,noheader | sed "s/^/gpu memory after model load: /" >> $R/machine.txt

cp $B/evalrun/replay.jsonl $W/replay.jsonl
$B/pvenv/bin/python $B/evalrun/recorded_platform.py $PP $B/platform $REPO/apps/bench/corpus/pages.jsonl \
  $W/replay.jsonl > $R/platform.log 2>&1 &
wait_http http://127.0.0.1:$PP/health 120 || { tail -30 $R/platform.log; exit 1; }

export SPARKY_CONFIG_FILE=$REPO/sparky.toml SPARKY_APP__ENV=eval SPARKY_APP__HTTP_ADDR=127.0.0.1:$PE
export SPARKY_APP__LOG_LEVEL=info SPARKY_ENGINE__BASE_URL=http://127.0.0.1:$PE
export SPARKY_MODEL__BASE_URL=http://127.0.0.1:$PM/v1 SPARKY_MODEL__API_KEY=local SPARKY_MODEL__NAME=$MODEL
export SPARKY_SANDBOX__ENABLED=true SPARKY_SANDBOX__REQUIRED=false SPARKY_SANDBOX__RUNTIME=wasm SPARKY_SANDBOX__EGRESS=false
export SPARKY_SANDBOX__WASM_PACKAGES=$B/wasm SPARKY_SANDBOX__WASM_CACHE=$B/evalrun/wasm-cache
export SPARKY_PROMPT__SANDBOX_RETRY_LINE=
[ -n "${NOCAPS:-}" ] || export SPARKY_AGENT__CAPABILITIES_BUDGET_TOKENS=1000
[ -z "${EXTRA:-}" ] || source "$EXTRA"
export SPARKY_PLATFORM__URL=http://127.0.0.1:$PP SPARKY_PLATFORM__TOKEN=eval-platform-token
export SPARKY_ENGINE__SERVICE_TOKEN=eval-token-not-a-secret SPARKY_EVALS__ENGINE_SERVICE_TOKEN=eval-token-not-a-secret
export SPARKY_EVALS__ENGINE_URL=http://127.0.0.1:$PE SPARKY_TELEMETRY__PHOENIX_URL= SPARKY_DISCORD__GUILD_ID=0

for set in "$@"; do
  name=${set%%=*} cases=${set#*=}
  for rep in $(seq 1 $REPS); do
    run=$W/$name-$rep; mkdir -p $run/.sparky
    export SPARKY_MEMORY__KEY=$(head -c 32 /dev/urandom | base64)
    export SPARKY_STORE__PATH=$run/sparky.db SPARKY_TRACE__DIR=$run/.sparky/traces
    export SPARKY_SANDBOX__WASM_WORK=$run/sandbox SPARKY_EVALS__STATE_DIR=$run/.sparky
    export SPARKY_EVALS__CASES_DIR=$cases
    (cd $run && exec $ENGINE) > $R/engine-$name-$rep.log 2>&1 &
    EPID=$!
    wait_http http://127.0.0.1:$PE/health/live 300 || { tail -30 $R/engine-$name-$rep.log; exit 1; }
    t0=$(date +%s.%N)
    (cd $REPO/apps/evals && $B/pvenv/bin/eval run --out $R/$name-$rep.json) > $R/$name-$rep.txt 2>&1
    rc=$?; t1=$(date +%s.%N)
    echo "$name $rep exit $rc wall_s $(echo "$t1 - $t0" | bc)" >> $R/runs.txt
    kill $EPID; wait $EPID 2>/dev/null
    tar -C $run/.sparky -czf $R/traces-$name-$rep.tgz traces
  done
done
echo done >> $R/runs.txt
