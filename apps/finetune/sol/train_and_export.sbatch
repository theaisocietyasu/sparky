#!/bin/bash
# LoRA fine-tune Qwen/Qwen3.5-9B on 1x A100-80GB, merge, convert to GGUF bf16, quantize to Q4_K_M.
# Usage: sbatch train_and_export.sbatch RUN_NAME DATA_JSONL [EPOCHS] [LR] [LORA_R]
#SBATCH -J sparky-ft-train
#SBATCH -p public,htc
#SBATCH -q public
#SBATCH -G a100:1
#SBATCH -N 1
#SBATCH -c 16
#SBATCH --mem=96G
#SBATCH -t 04:00:00
#SBATCH -o %x-%j.out
set -euo pipefail

# SPARKY_BENCH_DIR: engine build, llama.cpp, llama-server, recorded Platform. SPARKY_FT_DIR: venv, weights, data, models.
B=${SPARKY_BENCH_DIR:?set SPARKY_BENCH_DIR}
FT=${SPARKY_FT_DIR:?set SPARKY_FT_DIR}
REPO=${SPARKY_REPO:?set SPARKY_REPO to a sparky checkout}
RUN_NAME=$1
DATA_JSONL=$2
EPOCHS=${3:-3}
LR=${4:-1.5e-4}
LORA_R=${5:-16}
LORA_ALPHA=$((LORA_R * 2))

module load gcc/12.5.0 cuda-12.9.0-gcc-12.1.0

unset HF_TOKEN HUGGING_FACE_HUB_TOKEN || true
export HF_HOME=$FT/hf
export HF_HUB_OFFLINE=1
export TRANSFORMERS_OFFLINE=1
export HF_HUB_DISABLE_TELEMETRY=1

W=/tmp/sparky-ft-train-$SLURM_JOB_ID
mkdir -p $W/merged $FT/models/$RUN_NAME
trap 'rm -rf $W' EXIT

echo "=== Host & GPU ==="
hostname
nvidia-smi --query-gpu=name,memory.total,driver_version --format=csv,noheader

echo "=== 1. LoRA Training ==="
$FT/venv/bin/python $REPO/apps/finetune/train_lora.py \
  --model-dir $FT/hf/Qwen3.5-9B \
  --data $DATA_JSONL \
  --adapter-out $FT/models/$RUN_NAME/adapter \
  --merged-out $W/merged \
  --metrics-out $FT/models/$RUN_NAME/train_metrics.json \
  --epochs $EPOCHS \
  --lr $LR \
  --lora-r $LORA_R \
  --lora-alpha $LORA_ALPHA \
  --grad-accum 8 \
  --max-seq-len 12288

echo "=== 2. Convert merged HF model -> GGUF bf16 ==="
t0=$(date +%s)
$FT/venv/bin/python $B/llama.cpp/convert_hf_to_gguf.py \
  $W/merged \
  --outfile $W/$RUN_NAME-bf16.gguf \
  --outtype bf16
ls -lh $W/$RUN_NAME-bf16.gguf

echo "=== 3. Quantize GGUF bf16 -> Q4_K_M ==="
OUT_GGUF=$FT/models/$RUN_NAME/$RUN_NAME-Q4_K_M.gguf
LD_LIBRARY_PATH=$FT/bin:${LD_LIBRARY_PATH:-} $FT/bin/llama-quantize \
  $W/$RUN_NAME-bf16.gguf \
  $OUT_GGUF \
  Q4_K_M 16
t1=$(date +%s)
ls -lh $OUT_GGUF
echo "export_wall_s=$((t1 - t0))" >> $FT/models/$RUN_NAME/export.txt

echo "=== 4. Smoke-check GGUF loads in llama-server ==="
PORT=$(python3 -c 'import socket; s=socket.socket(); s.bind(("127.0.0.1",0)); print(s.getsockname()[1])')
$B/bin/llama-server -m $OUT_GGUF --alias sparky-ft-smoke --host 127.0.0.1 --port $PORT \
  --ctx-size 32768 --parallel 2 --cache-type-k q8_0 --cache-type-v q8_0 --flash-attn on --n-gpu-layers 99 \
  --jinja > $W/llama-smoke.log 2>&1 &
LPID=$!
for _ in $(seq 1 120); do
  if curl -sf -o /dev/null http://127.0.0.1:$PORT/health; then break; fi
  sleep 0.5
done
curl -sf http://127.0.0.1:$PORT/v1/chat/completions \
  -H "Content-Type: application/json" \
  -d '{"model":"sparky-ft-smoke","messages":[{"role":"user","content":"Say hello in 5 words."}],"max_tokens":32,"chat_template_kwargs":{"enable_thinking":false}}' \
  | head -c 500
echo ""
kill $LPID 2>/dev/null || true
wait $LPID 2>/dev/null || true
echo "=== TRAIN & EXPORT COMPLETE: $OUT_GGUF ==="
