#!/bin/bash
# Engine overhead with a stub model and stub Platform: cold start, added latency, throughput, memory per turn.
#SBATCH -J sparky-overhead
#SBATCH -p htc
#SBATCH -q public
#SBATCH -c 16
#SBATCH --mem=32G
#SBATCH -t 01:30:00
#SBATCH -o /scratch/%u/bench-sparky/logs/%x-%j.out
set -uo pipefail
ulimit -n $(ulimit -Hn)
source /scratch/$USER/bench-sparky/repo/apps/bench/sol/env.sh
source $B/repo/apps/bench/sol/common.sh
R=$B/results/overhead; mkdir -p $R
W=/tmp/sparky-$SLURM_JOB_ID; mkdir -p $W; trap 'kill $(jobs -p) 2>/dev/null; rm -rf $W' EXIT
{ hostname; lscpu | grep -E "Model name|^CPU\(s\)"; echo "cpus allotted $SLURM_CPUS_PER_TASK"; } > $R/machine.txt
engine_env $W http://127.0.0.1:8000/v1
start_platform
$PY $BENCH/stubs/stub_model.py 8000 0 > $W/model.log 2>&1 & MODEL_PID=$!
wait_http http://127.0.0.1:8000/props 30

# 1. Cold start: exec to /health/live answering, 10 runs, fresh store each time.
for i in $(seq 1 10); do
  rm -rf $W/sparky.db* $W/traces
  t0=$(date +%s%N); start_engine || { echo "engine did not start" >> $R/cold-start.jsonl; continue; }; t1=$(date +%s%N)
  echo "{\"run\": $i, \"ms\": $(( (t1 - t0) / 1000000 ))}" >> $R/cold-start.jsonl
  stop_engine
done

# 2. Direct stub chain, the floor a turn cannot beat.
$PY $BENCH/stub_chain.py http://127.0.0.1:8000/v1 http://127.0.0.1:8100 500 $R/stub-chain.json > $R/stub-chain.txt

# 3. Turns through the engine with the stub model. Gates raised so the engine, not its config, is measured.
export SPARKY_AGENT__MODEL_SLOTS=1024 SPARKY_AGENT__MAX_TURNS=1024 SPARKY_AGENT__MODEL_QUEUE_WAIT_SECS=60 SPARKY_AGENT__TURN_QUEUE_WAIT_SECS=60
rm -rf $W/sparky.db* $W/traces; start_engine
grep -E "^VmRSS" /proc/$ENGINE_PID/status > $R/rss-idle.txt
$PY $BENCH/engine_load.py http://127.0.0.1:8080 $R/warmup.json 8 200 > /dev/null
for rep in 1 2 3; do
  for c in 1 8 32 128; do
    n=$(( c == 1 ? 300 : 2000 ))
    $PY $BENCH/engine_load.py http://127.0.0.1:8080 $R/load-c$c-r$rep.json $c $n $ENGINE_PID >> $R/load.txt
  done
done
du -sh $W/traces >> $R/load.txt; ls $W/traces | wc -l >> $R/load.txt
stop_engine

# 4. Memory per turn in flight: the stub holds each model reply 20 s, so N turns are open at once.
kill $MODEL_PID; wait $MODEL_PID 2>/dev/null
$PY $BENCH/stubs/stub_model.py 8000 20000 > $W/model.log 2>&1 & MODEL_PID=$!
wait_http http://127.0.0.1:8000/props 30
for n in 100 500 1000; do
  rm -rf $W/sparky.db* $W/traces; start_engine; sleep 2
  $PY $BENCH/engine_load.py http://127.0.0.1:8080 $R/held-$n.json $n $n $ENGINE_PID >> $R/held.txt
  stop_engine
done

# 5. Same load with the shipped gates (16 turns, 2 model slots), to show what a client sees when they fill.
kill $MODEL_PID; wait $MODEL_PID 2>/dev/null
$PY $BENCH/stubs/stub_model.py 8000 1000 > $W/model.log 2>&1 & MODEL_PID=$!
wait_http http://127.0.0.1:8000/props 30
unset SPARKY_AGENT__MODEL_SLOTS SPARKY_AGENT__MAX_TURNS SPARKY_AGENT__MODEL_QUEUE_WAIT_SECS SPARKY_AGENT__TURN_QUEUE_WAIT_SECS
rm -rf $W/sparky.db* $W/traces; start_engine
$PY $BENCH/engine_load.py http://127.0.0.1:8080 $R/shipped-gates-c64.json 64 256 $ENGINE_PID >> $R/shipped-gates.txt
stop_engine
cp $W/engine.log $R/engine-last.log
echo done
