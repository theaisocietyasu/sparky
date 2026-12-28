#!/usr/bin/env python3
"""LoRA SFT for Qwen/Qwen3.5-9B on verified Sparky teacher trajectories (bf16, completion-only loss)."""

# lora in one line: dont change the 9b weights, freeze them, and train a small add-on next to
# them.
#
# W is huge (d x d). instead of updating it, learn two thin matrices A (r x d) and B (d x r) and
# use W + scale * B*A. with r = 16 thats around 1% of the numbers.
#
# why is that enough? because we are not teaching new knowledge, only a habit: when to search, how
# to answer, when to stop.

from __future__ import annotations

import argparse
import json
import math
import random
import shutil
import time
from pathlib import Path
from typing import Any

import torch
from peft import LoraConfig, get_peft_model
from transformers import (
    AutoTokenizer,
    Qwen3_5ForConditionalGeneration,
    get_cosine_schedule_with_warmup,
)

from sft_examples import Example, encode_records, split_by_case

# which layers get an add-on. attention (what to look at) and mlp (what to do with it). qwen3.5
# mixes normal attention with linear attention layers, so both names have to be here or those
# layers get nothing.
TARGET_MODULES_REGEX = (
    r"model\.language_model\.layers\.\d+\."
    r"(self_attn\.(q_proj|k_proj|v_proj|o_proj)"
    r"|linear_attn\.(in_proj_qkv|in_proj_z|out_proj)"
    r"|mlp\.(gate_proj|up_proj|down_proj))"
)
MAX_GRAD_NORM = 1.0
LOG_EVERY_STEPS = 5
# Files next to the weights that llama.cpp needs to convert the merged model.
TOKENIZER_FILES = (
    "chat_template.jinja",
    "preprocessor_config.json",
    "video_preprocessor_config.json",
    "generation_config.json",
    "merges.txt",
    "vocab.json",
)


def main() -> None:
    args = parse_args()
    started = time.time()
    set_seeds(args.seed)

    log(f"Loading tokenizer from {args.model_dir}")
    tokenizer = AutoTokenizer.from_pretrained(args.model_dir)
    lines = Path(args.data).read_text(encoding="utf-8").splitlines()
    records = [json.loads(line) for line in lines if line.strip()]
    examples = encode_records(tokenizer, records, args.max_seq_len)
    assert examples, "No valid training examples encoded!"
    rng = random.Random(args.seed)
    train_items, val_items = split_by_case(examples, args.val_frac, rng)
    log_examples(len(records), train_items, val_items)

    log(f"Loading Qwen3_5ForConditionalGeneration in bf16 from {args.model_dir}")
    trainer = Trainer(load_model(args), train_items, val_items, args, rng)
    trainer.train()
    train_wall_secs = time.time() - trainer.started

    save_adapter(trainer.model, Path(args.adapter_out))
    save_merged(trainer.model, tokenizer, Path(args.model_dir), Path(args.merged_out))

    total_wall_secs = time.time() - started
    metrics = {
        "model_dir": args.model_dir,
        "data": args.data,
        "raw_steps": len(records),
        "encoded_steps": len(examples),
        "skipped_steps": len(records) - len(examples),
        "train_steps": len(train_items),
        "val_steps": len(val_items),
        "unique_cases": count_cases(examples),
        "epochs": args.epochs,
        "lr": args.lr,
        "lora_r": args.lora_r,
        "lora_alpha": args.lora_alpha,
        "lora_dropout": args.lora_dropout,
        "grad_accum": args.grad_accum,
        "max_seq_len": args.max_seq_len,
        "target_modules": TARGET_MODULES_REGEX,
        "total_opt_steps": trainer.step,
        "tokens_seen": trainer.tokens_seen,
        "train_wall_s": train_wall_secs,
        "total_wall_s": total_wall_secs,
        "gpu_hours": total_wall_secs / 3600.0,
        "peak_vram_gb": peak_vram_gb(),
        "history": trainer.history,
    }
    metrics_path = Path(args.metrics_out)
    metrics_path.parent.mkdir(parents=True, exist_ok=True)
    metrics_path.write_text(json.dumps(metrics, indent=2) + "\n", encoding="utf-8")
    log(f"Saved metrics to {args.metrics_out} (total_wall_s={total_wall_secs:.1f}s)")


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser()
    parser.add_argument("--model-dir", required=True)
    parser.add_argument("--data", required=True)
    parser.add_argument("--adapter-out", required=True)
    parser.add_argument("--merged-out", required=True)
    parser.add_argument("--metrics-out", required=True)
    parser.add_argument("--epochs", type=int, default=3)
    parser.add_argument("--lr", type=float, default=1.5e-4)
    parser.add_argument("--lora-r", type=int, default=16)
    parser.add_argument("--lora-alpha", type=int, default=32)
    parser.add_argument("--lora-dropout", type=float, default=0.05)
    parser.add_argument("--grad-accum", type=int, default=8)
    parser.add_argument("--max-seq-len", type=int, default=12288)
    parser.add_argument("--weight-decay", type=float, default=0.01)
    parser.add_argument("--warmup-ratio", type=float, default=0.05)
    parser.add_argument("--val-frac", type=float, default=0.05)
    parser.add_argument("--seed", type=int, default=42)
    return parser.parse_args()


def set_seeds(seed: int) -> None:
    random.seed(seed)
    torch.manual_seed(seed)
    torch.cuda.manual_seed_all(seed)
    torch.backends.cuda.matmul.allow_tf32 = True


def load_model(args: argparse.Namespace) -> Any:
    """The base model with frozen weights and the LoRA layers on it, on the GPU."""
    model = Qwen3_5ForConditionalGeneration.from_pretrained(
        args.model_dir,
        dtype=torch.bfloat16,
        attn_implementation="sdpa",
        use_kernels=False,
    )
    model.config.use_cache = False
    # memory vs time. normally we keep every layers output for the backward pass. here we throw
    # them away and compute them again when needed. slower, but 12k token examples fit.
    model.gradient_checkpointing_enable(gradient_checkpointing_kwargs={"use_reentrant": False})
    lora = LoraConfig(
        r=args.lora_r,
        lora_alpha=args.lora_alpha,
        lora_dropout=args.lora_dropout,
        bias="none",
        target_modules=TARGET_MODULES_REGEX,
        task_type="CAUSAL_LM",
    )
    model = get_peft_model(model, lora)
    model.print_trainable_parameters()
    model.to(torch.device("cuda"))
    model.train()
    return model


class Trainer:
    """The training loop: one example at a time, one optimizer step per group of examples."""

    def __init__(
        self,
        model: Any,
        train_items: list[Example],
        val_items: list[Example],
        args: argparse.Namespace,
        rng: random.Random,
    ):
        self.model = model
        self.train_items = train_items
        self.val_items = val_items
        self.epochs = args.epochs
        self.group_size = args.grad_accum
        self.rng = rng
        self.params = [param for param in model.parameters() if param.requires_grad]
        self.optimizer = torch.optim.AdamW(
            self.params, lr=args.lr, weight_decay=args.weight_decay, fused=True
        )
        self.total_steps = math.ceil(len(train_items) / args.grad_accum) * args.epochs
        warmup_steps = max(1, int(self.total_steps * args.warmup_ratio))
        # start slow, because the first steps are the noisiest, then go up to the full lr, then
        # glide down to almost zero so it settles instead of bouncing around at the end.
        self.scheduler = get_cosine_schedule_with_warmup(
            self.optimizer, warmup_steps, self.total_steps
        )
        self.step = 0
        self.tokens_seen = 0
        self.history: list[dict[str, Any]] = []
        self.started = time.time()

    def train(self) -> None:
        if self.val_items:
            val_loss = self.validate()
            log(f"[epoch 0.00] init val_loss={val_loss:.4f}")
            self.history.append({"epoch": 0.0, "val_loss": val_loss})
        # the clock starts here, the first validation is not training.
        self.started = time.time()
        for epoch in range(1, self.epochs + 1):
            train_loss = self.train_epoch(epoch)
            entry = {
                "epoch": epoch,
                "opt_step": self.step,
                "train_loss": train_loss,
                "elapsed_s": time.time() - self.started,
            }
            losses = f"train_loss={train_loss:.4f}"
            if self.val_items:
                entry["val_loss"] = self.validate()
                losses += f" val_loss={entry['val_loss']:.4f}"
            log(f"=== Epoch {epoch} done: {losses} elapsed={entry['elapsed_s']:.1f}s ===")
            self.history.append(entry)

    def train_epoch(self, epoch: int) -> float:
        """One pass over the training examples in a new order. Returns the mean loss."""
        items = list(self.train_items)
        self.rng.shuffle(items)
        losses: list[float] = []
        self.optimizer.zero_grad(set_to_none=True)
        # we go one example at a time, no padding needed. but one example is a noisy teacher. so
        # add up the gradients of 8 and take one step = batch size 8, memory of batch size 1.
        for start in range(0, len(items), self.group_size):
            group = items[start : start + self.group_size]
            for item in group:
                loss = compute_loss(self.model, item)
                losses.append(float(loss.detach().cpu()))
                self.tokens_seen += len(item["input_ids"])
                # the last group can be smaller, like 3 left over. then divide by 3 and not 8, or
                # that step would be too weak.
                divisor = len(group) if item is group[-1] else self.group_size
                (loss / divisor).backward()
            grad_norm = self.take_step()
            if self.step == 1 or self.step % LOG_EVERY_STEPS == 0 or self.step == self.total_steps:
                self.log_step(epoch, losses, grad_norm)
        return sum(losses) / max(1, len(losses))

    def take_step(self) -> float:
        """Moves the LoRA weights once. Returns how big the gradient was before clipping."""
        grad_norm = float(torch.nn.utils.clip_grad_norm_(self.params, MAX_GRAD_NORM))
        self.optimizer.step()
        self.scheduler.step()
        self.optimizer.zero_grad(set_to_none=True)
        self.step += 1
        return grad_norm

    @torch.no_grad()
    def validate(self) -> float:
        """The mean loss per token on the examples that are not trained on."""
        self.model.eval()
        total_loss = 0.0
        total_tokens = 0
        for item in self.val_items:
            # loss comes back as an average per token. so multiply by the token count, add it all
            # up, divide at the end. otherwise a 3 token "OK" counts as much as a 300 token
            # answer.
            loss = compute_loss(self.model, item)
            total_loss += float(loss.detach().cpu()) * item["completion_tokens"]
            total_tokens += item["completion_tokens"]
        self.model.train()
        return total_loss / total_tokens

    def log_step(self, epoch: int, losses: list[float], grad_norm: float) -> None:
        elapsed_secs = max(1e-6, time.time() - self.started)
        log(
            f"[ep {epoch}/{self.epochs} step {self.step}/{self.total_steps}] "
            f"train_loss={sum(losses) / len(losses):.4f} last={losses[-1]:.4f} "
            f"gnorm={grad_norm:.2f} lr={self.scheduler.get_last_lr()[0]:.2e} "
            f"tok/s={self.tokens_seen / elapsed_secs:.0f} mem={peak_vram_gb():.1f}GB"
        )


def compute_loss(model: Any, item: Example) -> torch.Tensor:
    """The mean loss over the assistant tokens of one example."""
    device = torch.device("cuda")
    input_ids = torch.tensor([item["input_ids"]], dtype=torch.long, device=device)
    labels = torch.tensor([item["labels"]], dtype=torch.long, device=device)
    with torch.amp.autocast("cuda", dtype=torch.bfloat16):
        return model(input_ids=input_ids, labels=labels).loss


def save_adapter(model: Any, adapter_dir: Path) -> None:
    adapter_dir.mkdir(parents=True, exist_ok=True)
    model.save_pretrained(adapter_dir)
    log(f"Saved LoRA adapter to {adapter_dir}")


def save_merged(model: Any, tokenizer: Any, model_dir: Path, merged_dir: Path) -> None:
    """Writes the merged model with everything llama.cpp needs to convert it to GGUF."""
    log("Merging LoRA weights into base model...")
    model.eval()
    # training is done, so do the math once: W = W + B*A. now its a normal model again, llama.cpp
    # doesnt need to know about lora and there is no extra work at runtime.
    merged = model.merge_and_unload()
    merged_dir.mkdir(parents=True, exist_ok=True)
    merged.save_pretrained(merged_dir, safe_serialization=True, max_shard_size="5GB")
    tokenizer.save_pretrained(merged_dir)
    for name in TOKENIZER_FILES:
        source, target = model_dir / name, merged_dir / name
        if source.exists() and not target.exists():
            shutil.copy2(source, target)


def log_examples(records: int, train_items: list[Example], val_items: list[Example]) -> None:
    lengths = [len(item["input_ids"]) for item in train_items]
    completion_tokens = sum(item["completion_tokens"] for item in train_items)
    encoded = len(train_items) + len(val_items)
    log(
        f"Encoded {encoded}/{records} steps (skipped={records - encoded}) | "
        f"train={len(train_items)} ({count_cases(train_items)} cases) "
        f"val={len(val_items)} ({count_cases(val_items)} cases) | "
        f"avg_len={sum(lengths) / len(lengths):.0f} max_len={max(lengths)} "
        f"avg_comp={completion_tokens / len(train_items):.0f}"
    )


def count_cases(items: list[Example]) -> int:
    return len({item["case_id"] for item in items})


def peak_vram_gb() -> float:
    return torch.cuda.max_memory_allocated() / 1e9


# flush, because on the cluster stdout goes to a file and we want to see it while it trains.
def log(message: str) -> None:
    print(message, flush=True)


if __name__ == "__main__":
    main()
