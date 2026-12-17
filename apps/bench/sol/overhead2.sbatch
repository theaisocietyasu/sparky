#!/bin/bash
# Second overhead pass: listen backlog of the stub Platform raised to 1024, and the engine's own time per turn
# read from its traces (turn time minus model and tool time).
#SBATCH -J sparky-overhead2
#SBATCH -p htc
#SBATCH -q public
#SBATCH -c 16
#SBATCH --mem=32G
#SBATCH -t 00:45:00
#SBATCH -o /scratch/%u/bench-sparky/logs/%x-%j.out
set -uo pipefail
ulimit -n $(ulimit -Hn)
source /scratch/$USER/bench-sparky/repo/apps/bench/sol/env.sh
source $B/repo/apps/bench/sol/common.sh
R=$B/results/overhead2; mkdir -p $R
W=/tmp/sparky-$SLURM_JOB_ID; mkdir -p $W; trap 'kill $(jobs -p) 2>/dev/null; rm -rf $W' EXIT
{ hostname; lscpu | grep -E "Model name|^CPU\(s\)"; echo "cpus allotted $SLURM_CPUS_PER_TASK"; } > $R/machine.txt
engine_env $W http://127.0.0.1:8000/v1
start_platform
$PY $BENCH/stubs/stub_model.py 8000 0 > $W/model.log 2>&1 &
wait_http http://127.0.0.1:8000/props 30
export SPARKY_AGENT__MODEL_SLOTS=1024 SPARKY_AGENT__MAX_TURNS=1024 SPARKY_AGENT__MODEL_QUEUE_WAIT_SECS=60 SPARKY_AGENT__TURN_QUEUE_WAIT_SECS=60
start_engine
$PY $BENCH/engine_load.py http://127.0.0.1:8080 $R/warmup.json 8 200 > /dev/null
for rep in 1 2 3; do
  for c in 1 8 32 128; do
    rm -rf $W/traces/*
    n=$(( c == 1 ? 300 : 2000 ))
    $PY $BENCH/engine_load.py http://127.0.0.1:8080 $R/load-c$c-r$rep.json $c $n $ENGINE_PID >> $R/load.txt
    sleep 1
    $PY $BENCH/trace_overhead.py $W/traces $R/engine-time-c$c-r$rep.json >> $R/engine-time.txt
  done
done
stop_engine
echo done
