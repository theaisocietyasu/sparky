#!/bin/bash
# Release build of the engine, the Rust test suite three times, and llama-server with CUDA. CPU node.
#SBATCH -J sparky-build
#SBATCH -p htc
#SBATCH -q public
#SBATCH -c 16
#SBATCH --mem=48G
#SBATCH -t 02:30:00
#SBATCH -o /scratch/%u/bench-sparky/logs/%x-%j.out
set -uo pipefail
source /scratch/$USER/bench-sparky/repo/apps/bench/sol/env.sh
R=$B/results/build; mkdir -p $R $B/bin
T=/tmp/sparky-$SLURM_JOB_ID; mkdir -p $T; trap 'rm -rf $T' EXIT
lscpu | grep -E "Model name|^CPU\(s\)" > $R/machine.txt; nproc >> $R/machine.txt; hostname >> $R/machine.txt
cd $B/repo; git rev-parse HEAD > $R/commit.txt; rustc --version >> $R/commit.txt

# 1. Cold release build of the engine, the profile in Cargo.toml (thin LTO, codegen-units 1, strip).
export CARGO_TARGET_DIR=$T/target
/usr/bin/time -v cargo build --release -p engine --locked > $R/release-build.log 2>&1
echo "release exit $?" >> $R/release-build.log
cp $T/target/release/engine $B/bin/engine
ls -l $B/bin/engine > $R/binary-size.txt; size $B/bin/engine >> $R/binary-size.txt 2>&1

# 2. Test suite: one build, then three timed runs.
/usr/bin/time -v cargo test --workspace --locked --no-run > $R/test-build.log 2>&1
for i in 1 2 3; do
  /usr/bin/time -v cargo test --workspace --locked > $R/test-run-$i.log 2>&1
  echo "test exit $?" >> $R/test-run-$i.log
done

# 3. llama-server with CUDA, static, for A100, A30, L40 and H100.
module load cuda-12.9.0-gcc-12.1.0 cmake/3.30.2
cd $B/llama.cpp; git rev-parse --short HEAD > $R/llama-commit.txt
cmake -S . -B $T/llama -DGGML_CUDA=ON -DCMAKE_CUDA_ARCHITECTURES="80;86;89;90" -DBUILD_SHARED_LIBS=OFF \
  -DLLAMA_CURL=OFF -DCMAKE_BUILD_TYPE=Release > $R/llama-cmake.log 2>&1
cmake --build $T/llama -j 16 --target llama-server llama-bench > $R/llama-build.log 2>&1
echo "llama exit $?" >> $R/llama-build.log
cp $T/llama/bin/llama-server $T/llama/bin/llama-bench $B/bin/ 2>>$R/llama-build.log
echo done
