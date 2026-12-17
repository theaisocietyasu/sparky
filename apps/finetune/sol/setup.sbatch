#!/bin/bash
# Setup training venv, download ungated Qwen/Qwen3.5-9B weights, and build llama-quantize.
#SBATCH -J sparky-ft-setup
#SBATCH -p htc
#SBATCH -q public
#SBATCH -N 1
#SBATCH -c 16
#SBATCH --mem=64G
#SBATCH -t 01:30:00
#SBATCH -o %x-%j.out
set -euo pipefail

# SPARKY_BENCH_DIR: engine build, llama.cpp, llama-server, recorded Platform. SPARKY_FT_DIR: venv, weights, data, models.
B=${SPARKY_BENCH_DIR:?set SPARKY_BENCH_DIR}
FT=${SPARKY_FT_DIR:?set SPARKY_FT_DIR}
mkdir -p $FT/bin $FT/hf $FT/data $FT/models $FT/results

module load gcc/12.5.0 cuda-12.9.0-gcc-12.1.0 cmake 2>/dev/null || module load gcc/12.5.0 cuda-12.9.0-gcc-12.1.0

export UV_CACHE_DIR=$FT/uv-cache
export HF_HOME=$FT/hf
export HF_HUB_DISABLE_TELEMETRY=1

echo "=== 1. Creating training venv with uv ==="
if [ ! -x "$FT/venv/bin/python" ]; then
    uv venv --python $B/python/cpython-3.12-linux-x86_64-gnu/bin/python3 $FT/venv
fi

uv pip install --python $FT/venv/bin/python \
    torch \
    "transformers>=5.0.0" \
    "peft>=0.14.0" \
    "accelerate>=1.0.0" \
    safetensors \
    sentencepiece \
    protobuf \
    huggingface_hub \
    hf_transfer \
    numpy \
    pyyaml \
    jinja2 \
    httpx \
    tqdm

echo "=== Verifying transformers Qwen3_5 support ==="
$FT/venv/bin/python -c '
import torch, transformers, peft
print("torch:", torch.__version__, "cuda:", torch.version.cuda)
print("transformers:", transformers.__version__)
print("peft:", peft.__version__)
from transformers import AutoModelForCausalLM, AutoTokenizer, AutoConfig
print("Qwen3_5ForConditionalGeneration:", hasattr(transformers, "Qwen3_5ForConditionalGeneration"))
'

echo "=== 2. Downloading ungated Qwen/Qwen3.5-9B ==="
FT=$FT HF_HUB_ENABLE_HF_TRANSFER=1 $FT/venv/bin/python -c '
import os
from huggingface_hub import snapshot_download
path = snapshot_download(
    repo_id="Qwen/Qwen3.5-9B",
    local_dir=os.environ["FT"] + "/hf/Qwen3.5-9B",
    ignore_patterns=["*.pt", "*.bin", "original/*"],
)
print("Downloaded to:", path)
'

echo "=== 3. Installing gguf-py from llama.cpp into venv ==="
uv pip install --python $FT/venv/bin/python -e $B/llama.cpp/gguf-py --no-deps

echo "=== 4. Building llama-quantize ==="
if [ ! -x "$FT/bin/llama-quantize" ]; then
    W=/tmp/llama-quant-build-$SLURM_JOB_ID
    mkdir -p $W
    trap 'rm -rf $W' EXIT
    cmake -S $B/llama.cpp -B $W -DGGML_CUDA=OFF -DLLAMA_BUILD_TESTS=OFF -DLLAMA_BUILD_EXAMPLES=OFF -DLLAMA_BUILD_SERVER=OFF -DCMAKE_BUILD_TYPE=Release
    cmake --build $W --target llama-quantize -j 16
    cp $W/bin/llama-quantize $FT/bin/llama-quantize
    cp -a $W/bin/lib*.so* $FT/bin/ 2>/dev/null || true
fi
ls -la $FT/bin/
$FT/bin/llama-quantize --help | head -10 || true

echo "=== SETUP COMPLETE ==="
