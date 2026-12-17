#!/bin/bash
# Qwen3-4B Q4_K_M on llama-server with the repo's flags: serving load test, then the eval through the real engine.
#SBATCH -J sparky-gpu
#SBATCH -p htc
#SBATCH -q public
#SBATCH -G a100:1
#SBATCH -c 8
#SBATCH --mem=32G
#SBATCH -t 04:00:00
#SBATCH -o /scratch/%u/bench-sparky/logs/%x-%j.out
set -uo pipefail
ulimit -n $(ulimit -Hn)
source /scratch/$USER/bench-sparky/repo/apps/bench/sol/env.sh
source $B/repo/apps/bench/sol/common.sh
module load cuda-12.9.0-gcc-12.1.0
R=$B/results/gpu-$SLURM_JOB_ID; mkdir -p $R
W=/tmp/sparky-$SLURM_JOB_ID; mkdir -p $W; trap 'kill $(jobs -p) 2>/dev/null; rm -rf $W' EXIT
GGUF=$B/models/Qwen3-4B-Q4_K_M.gguf
{ hostname; nvidia-smi --query-gpu=name,memory.total,driver_version --format=csv; lscpu | grep "Model name"; } > $R/machine.txt
llama() {  # $1 ctx, $2 parallel, $3 log
  $B/bin/llama-server -m $GGUF --host 127.0.0.1 --port 8000 --ctx-size $1 --parallel $2 \
    --cache-type-k q8_0 --cache-type-v q8_0 --flash-attn on --n-gpu-layers 99 --jinja --metrics \
    --alias Qwen/Qwen3-4B-GGUF:Q4_K_M > $3 2>&1 &
  LLAMA_PID=$!; wait_http http://127.0.0.1:8000/health 300
}
stop_llama() { kill $LLAMA_PID; wait $LLAMA_PID 2>/dev/null; }

# 0. The .env.example values (ctx 8192, parallel 2): does the engine boot against them?
llama 8192 2 $R/llama-envexample.log
curl -s http://127.0.0.1:8000/props | $PY -c "import json,sys;print('n_ctx per slot', json.load(sys.stdin)['default_generation_settings']['n_ctx'])" > $R/envexample-boot.txt
engine_env $W http://127.0.0.1:8000/v1; start_platform $R/search-queries.jsonl
(cd $W && timeout 60 $B/bin/engine) >> $R/envexample-boot.txt 2>&1; echo "engine exit $?" >> $R/envexample-boot.txt
stop_llama

# 1. Serving: the shipped flags (ctx 16384, 2 slots), then 8 slots for comparison. 3 repeats per level.
llama 16384 2 $R/llama-p2.log
nvidia-smi --query-gpu=memory.used --format=csv > $R/vram-p2.txt
$PY $BENCH/serve_bench.py http://127.0.0.1:8000/v1 $R/warmup.json 2 8 > /dev/null
for rep in 1 2 3; do for c in 1 2 4 8; do
  $PY $BENCH/serve_bench.py http://127.0.0.1:8000/v1 $R/serve-p2-c$c-r$rep.json $c 24 >> $R/serve.txt
done; done

# 2. The eval through the engine on the shipped flags, three runs of every question.
start_engine
for run in 1 2 3; do
  $PY $BENCH/eval.py http://127.0.0.1:8080 $W/traces $R/eval.jsonl --split all --run $run >> $R/eval.log 2>&1
done
# 3. Full turns at once through the engine (shipped gates: 16 turns, 2 model slots).
for rep in 1 2 3; do for c in 1 4 8; do
  $PY $BENCH/engine_load.py http://127.0.0.1:8080 $R/turns-c$c-r$rep.json $c 24 $ENGINE_PID >> $R/turns.txt
done; done
stop_engine
# 4. Ablation of the grounding check (#154): the same eval with [grounding] off, same binary and model.
export SPARKY_GROUNDING__ENABLED=false
start_engine
for run in 1 2 3; do
  $PY $BENCH/eval.py http://127.0.0.1:8080 $W/traces $R/eval-nogrounding.jsonl --split all --run $run >> $R/eval.log 2>&1
done
stop_engine; unset SPARKY_GROUNDING__ENABLED
tar czf $R/traces.tgz -C $W traces
stop_llama

llama 65536 8 $R/llama-p8.log
nvidia-smi --query-gpu=memory.used --format=csv > $R/vram-p8.txt
$PY $BENCH/serve_bench.py http://127.0.0.1:8000/v1 $R/warmup8.json 8 16 > /dev/null
for rep in 1 2 3; do for c in 8 16; do
  $PY $BENCH/serve_bench.py http://127.0.0.1:8000/v1 $R/serve-p8-c$c-r$rep.json $c 48 >> $R/serve.txt
done; done
stop_llama
echo done
