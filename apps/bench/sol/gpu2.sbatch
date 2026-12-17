#!/bin/bash
# Full turns through the engine with 8 llama-server slots and 8 engine model slots, against the shipped 2.
#SBATCH -J sparky-gpu2
#SBATCH -p htc
#SBATCH -q public
#SBATCH -G a100:1
#SBATCH -c 8
#SBATCH --mem=32G
#SBATCH -t 01:00:00
#SBATCH -o /scratch/%u/bench-sparky/logs/%x-%j.out
set -uo pipefail
ulimit -n $(ulimit -Hn)
source /scratch/$USER/bench-sparky/repo/apps/bench/sol/env.sh
source $B/repo/apps/bench/sol/common.sh
module load cuda-12.9.0-gcc-12.1.0
R=$B/results/gpu2-$SLURM_JOB_ID; mkdir -p $R
W=/tmp/sparky-$SLURM_JOB_ID; mkdir -p $W; trap 'kill $(jobs -p) 2>/dev/null; rm -rf $W' EXIT
{ hostname; nvidia-smi --query-gpu=name,memory.total,driver_version --format=csv; } > $R/machine.txt
engine_env $W http://127.0.0.1:8000/v1; start_platform
for slots in 2 8; do
  $B/bin/llama-server -m $B/models/Qwen3-4B-Q4_K_M.gguf --host 127.0.0.1 --port 8000 --ctx-size $((8192 * slots)) \
    --parallel $slots --cache-type-k q8_0 --cache-type-v q8_0 --flash-attn on --n-gpu-layers 99 --jinja --metrics \
    --alias Qwen/Qwen3-4B-GGUF:Q4_K_M > $R/llama-$slots.log 2>&1 &
  LLAMA_PID=$!; wait_http http://127.0.0.1:8000/health 300
  export SPARKY_AGENT__MODEL_SLOTS=$slots
  rm -rf $W/sparky.db* $W/traces; start_engine
  $PY $BENCH/engine_load.py http://127.0.0.1:8080 $R/warmup-$slots.json 4 8 > /dev/null
  for rep in 1 2 3; do for c in 1 4 8 16; do
    $PY $BENCH/engine_load.py http://127.0.0.1:8080 $R/turns-s$slots-c$c-r$rep.json $c 32 $ENGINE_PID >> $R/turns.txt
  done; done
  stop_engine; kill $LLAMA_PID; wait $LLAMA_PID 2>/dev/null
done
echo done
