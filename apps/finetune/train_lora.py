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
from transformers import AutoTokenizer, Qwen3_5ForConditionalGeneration, get_cosine_schedule_with_warmup


# which layers get an add-on. attention (what to look at) and mlp (what to do with it). qwen3.5
# mixes normal attention with linear attention layers, so both names have to be here or those
# layers get nothing.
TARGET_MODULES_REGEX = (
    r"model\.language_model\.layers\.\d+\."
    r"(self_attn\.(q_proj|k_proj|v_proj|o_proj)"
    r"|linear_attn\.(in_proj_qkv|in_proj_z|out_proj)"
    r"|mlp\.(gate_proj|up_proj|down_proj))"
)


# this is the most important bit in the file. every example has two parts:
#
# [ prompt: system, tools, history ] [ what the assistant said ]
# labels:  -100 -100 -100 -100 ...     real tokens
#
# -100 means "no loss here". but why? because the prompt is thousands of tokens we wrote
# ourselves. without the mask the model would spend its training learning to write our system
# prompt instead of learning to answer.
def encode_example(
    tok: Any,
    rec: dict[str, Any],
    max_seq_len: int,
) -> dict[str, Any] | None:
    msgs = rec["messages"]
    tools = rec.get("tools")
    enable_thinking = bool(rec.get("enable_thinking", False))
    asst = rec["assistant"]

    asst_msg: dict[str, Any] = {
        "role": "assistant",
        "content": asst.get("content") or "",
    }
    if enable_thinking and asst.get("reasoning_content"):
        asst_msg["reasoning_content"] = asst["reasoning_content"]
    if asst.get("tool_calls"):
        asst_msg["tool_calls"] = asst["tool_calls"]

    prompt_text = tok.apply_chat_template(
        msgs,
        tools=tools,
        tokenize=False,
        add_generation_prompt=True,
        enable_thinking=enable_thinking,
    )
    full_text = tok.apply_chat_template(
        msgs + [asst_msg],
        tools=tools,
        tokenize=False,
        add_generation_prompt=False,
        enable_thinking=enable_thinking,
    )
    # we find the assistant part by cutting the prompt off the full text. that only works if the
    # full text really starts with the prompt. if the template changed something in between, the
    # cut is in the wrong place, so skip it.
    if not full_text.startswith(prompt_text):
        return None

    completion_text = full_text[len(prompt_text) :]
    if not completion_text.strip():
        return None

    prompt_ids = tok(prompt_text, add_special_tokens=False).input_ids
    completion_ids = tok(completion_text, add_special_tokens=False).input_ids
    if not completion_ids:
        return None

    total_len = len(prompt_ids) + len(completion_ids)
    # skip and not cut. the answer is at the end, so cutting would remove exactly the part we want
    # to learn.
    if total_len > max_seq_len:
        return None

    input_ids = prompt_ids + completion_ids
    labels = [-100] * len(prompt_ids) + completion_ids
    return {
        "case_id": rec["case_id"],
        "step_type": rec.get("step_type", "agent"),
        "input_ids": input_ids,
        "labels": labels,
        "n_prompt": len(prompt_ids),
        "n_comp": len(completion_ids),
    }


@torch.no_grad()
def evaluate_loss(model: Any, val_items: list[dict[str, Any]], device: torch.device) -> float:
    model.eval()
    total_loss = 0.0
    total_tokens = 0
    for item in val_items:
        input_ids = torch.tensor([item["input_ids"]], dtype=torch.long, device=device)
        labels = torch.tensor([item["labels"]], dtype=torch.long, device=device)
        with torch.amp.autocast("cuda", dtype=torch.bfloat16):
            out = model(input_ids=input_ids, labels=labels)
        # Out.loss is mean over non-(-100) shifted tokens
        n_tok = max(1, item["n_comp"])
        # loss comes back as an average per token. so multiply by the token count, add it all up,
        # divide at the end. otherwise a 3 token "OK" counts as much as a 300 token answer.
        total_loss += float(out.loss.detach().cpu()) * n_tok
        total_tokens += n_tok
    model.train()
    return total_loss / max(1, total_tokens)


def main() -> None:
    p = argparse.ArgumentParser()
    p.add_argument("--model-dir", required=True)
    p.add_argument("--data", required=True)
    p.add_argument("--adapter-out", required=True)
    p.add_argument("--merged-out", required=True)
    p.add_argument("--metrics-out", required=True)
    p.add_argument("--epochs", type=int, default=3)
    p.add_argument("--lr", type=float, default=1.5e-4)
    p.add_argument("--lora-r", type=int, default=16)
    p.add_argument("--lora-alpha", type=int, default=32)
    p.add_argument("--lora-dropout", type=float, default=0.05)
    p.add_argument("--grad-accum", type=int, default=8)
    p.add_argument("--max-seq-len", type=int, default=12288)
    p.add_argument("--weight-decay", type=float, default=0.01)
    p.add_argument("--warmup-ratio", type=float, default=0.05)
    p.add_argument("--val-frac", type=float, default=0.05)
    p.add_argument("--seed", type=int, default=42)
    args = p.parse_args()

    t_start = time.time()
    random.seed(args.seed)
    torch.manual_seed(args.seed)
    torch.cuda.manual_seed_all(args.seed)
    torch.backends.cuda.matmul.allow_tf32 = True

    print(f"Loading tokenizer from {args.model_dir}", flush=True)
    tok = AutoTokenizer.from_pretrained(args.model_dir)

    raw_records = [
        json.loads(line)
        for line in Path(args.data).read_text(encoding="utf-8").splitlines()
        if line.strip()
    ]
    encoded: list[dict[str, Any]] = []
    skipped_mismatch = 0
    for rec in raw_records:
        item = encode_example(tok, rec, args.max_seq_len)
        if item is None:
            skipped_mismatch += 1
        else:
            encoded.append(item)

    assert encoded, "No valid training examples encoded!"

    # step 1 and step 2 of a case share almost the whole prompt. if one is in train and the other
    # in val, val is not unseen anymore and the loss looks better than it is.
    # Split by case_id so all steps of a case stay in either train or val
    all_cids = sorted({x["case_id"] for x in encoded})
    rng = random.Random(args.seed)
    rng.shuffle(all_cids)
    n_val_cids = max(1, int(round(len(all_cids) * args.val_frac))) if len(all_cids) >= 20 else 0
    val_cids = set(all_cids[:n_val_cids])
    train_items = [x for x in encoded if x["case_id"] not in val_cids]
    val_items = [x for x in encoded if x["case_id"] in val_cids]

    avg_len = sum(len(x["input_ids"]) for x in train_items) / len(train_items)
    max_len = max(len(x["input_ids"]) for x in train_items)
    avg_comp = sum(x["n_comp"] for x in train_items) / len(train_items)
    print(
        f"Encoded {len(encoded)}/{len(raw_records)} steps (skipped={skipped_mismatch}) | "
        f"train={len(train_items)} ({len(all_cids) - len(val_cids)} cases) "
        f"val={len(val_items)} ({len(val_cids)} cases) | "
        f"avg_len={avg_len:.0f} max_len={max_len} avg_comp={avg_comp:.0f}",
        flush=True,
    )

    print(f"Loading Qwen3_5ForConditionalGeneration in bf16 from {args.model_dir}", flush=True)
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

    lora_cfg = LoraConfig(
        r=args.lora_r,
        lora_alpha=args.lora_alpha,
        lora_dropout=args.lora_dropout,
        bias="none",
        target_modules=TARGET_MODULES_REGEX,
        task_type="CAUSAL_LM",
    )
    model = get_peft_model(model, lora_cfg)
    model.print_trainable_parameters()

    device = torch.device("cuda")
    model.to(device)
    model.train()

    trainable_params = [p for p in model.parameters() if p.requires_grad]
    optimizer = torch.optim.AdamW(
        trainable_params,
        lr=args.lr,
        weight_decay=args.weight_decay,
        fused=True,
    )

    steps_per_epoch = math.ceil(len(train_items) / args.grad_accum)
    total_opt_steps = steps_per_epoch * args.epochs
    warmup_steps = max(1, int(total_opt_steps * args.warmup_ratio))
    # start slow, because the first steps are the noisiest, then go up to the full lr, then glide
    # down to almost zero so it settles instead of bouncing around at the end.
    scheduler = get_cosine_schedule_with_warmup(optimizer, warmup_steps, total_opt_steps)

    history: list[dict[str, Any]] = []
    if val_items:
        val0 = evaluate_loss(model, val_items, device)
        print(f"[epoch 0.00] init val_loss={val0:.4f}", flush=True)
        history.append({"epoch": 0.0, "val_loss": val0})

    opt_step = 0
    best_val = float("inf")
    t_train0 = time.time()
    tokens_seen = 0

    for epoch in range(1, args.epochs + 1):
        ep_items = list(train_items)
        rng.shuffle(ep_items)
        ep_loss_sum = 0.0
        ep_count = 0
        optimizer.zero_grad(set_to_none=True)

        for idx, item in enumerate(ep_items, 1):
            input_ids = torch.tensor([item["input_ids"]], dtype=torch.long, device=device)
            labels = torch.tensor([item["labels"]], dtype=torch.long, device=device)
            tokens_seen += len(item["input_ids"])

            with torch.amp.autocast("cuda", dtype=torch.bfloat16):
                out = model(input_ids=input_ids, labels=labels)
                loss = out.loss

            raw_loss = float(loss.detach().cpu())
            ep_loss_sum += raw_loss
            ep_count += 1

            # Scale for gradient accumulation
            is_last_micro = idx == len(ep_items)
            # we go one example at a time, no padding needed. but one example is a noisy teacher.
            # so add up the gradients of 8 and take one step = batch size 8, memory of batch size 1.
            # the last group can be smaller, like 3 left over. then divide by 3 and not 8, or that
            # step would be too weak.
            accum_denom = (
                len(ep_items) % args.grad_accum
                if is_last_micro and (len(ep_items) % args.grad_accum != 0)
                else args.grad_accum
            )
            (loss / accum_denom).backward()

            if idx % args.grad_accum == 0 or is_last_micro:
                grad_norm = float(torch.nn.utils.clip_grad_norm_(trainable_params, 1.0))
                optimizer.step()
                scheduler.step()
                optimizer.zero_grad(set_to_none=True)
                opt_step += 1

                if opt_step == 1 or opt_step % 5 == 0 or opt_step == total_opt_steps:
                    elapsed = time.time() - t_train0
                    tps = tokens_seen / max(1e-6, elapsed)
                    lr_now = scheduler.get_last_lr()[0]
                    print(
                        f"[ep {epoch}/{args.epochs} step {opt_step}/{total_opt_steps}] "
                        f"train_loss={ep_loss_sum/ep_count:.4f} last={raw_loss:.4f} "
                        f"gnorm={grad_norm:.2f} lr={lr_now:.2e} tok/s={tps:.0f} "
                        f"mem={torch.cuda.max_memory_allocated()/1e9:.1f}GB",
                        flush=True,
                    )

        train_loss = ep_loss_sum / max(1, ep_count)
        rec_ep: dict[str, Any] = {
            "epoch": epoch,
            "opt_step": opt_step,
            "train_loss": train_loss,
            "elapsed_s": time.time() - t_train0,
        }
        if val_items:
            val_loss = evaluate_loss(model, val_items, device)
            rec_ep["val_loss"] = val_loss
            if val_loss < best_val:
                best_val = val_loss
            print(
                f"=== Epoch {epoch} done: train_loss={train_loss:.4f} val_loss={val_loss:.4f} "
                f"elapsed={rec_ep['elapsed_s']:.1f}s ===",
                flush=True,
            )
        else:
            print(
                f"=== Epoch {epoch} done: train_loss={train_loss:.4f} elapsed={rec_ep['elapsed_s']:.1f}s ===",
                flush=True,
            )
        history.append(rec_ep)

    train_wall_s = time.time() - t_train0

    # Save LoRA adapter
    adapter_dir = Path(args.adapter_out)
    adapter_dir.mkdir(parents=True, exist_ok=True)
    model.save_pretrained(adapter_dir)
    print(f"Saved LoRA adapter to {adapter_dir}", flush=True)

    # Merge LoRA into bf16 base weights and save for GGUF conversion
    print("Merging LoRA weights into base model...", flush=True)
    model.eval()
    # training is done, so do the math once: W = W + B*A. now its a normal model again, llama.cpp
    # doesnt need to know about lora and there is no extra work at runtime.
    merged = model.merge_and_unload()
    merged_dir = Path(args.merged_out)
    merged_dir.mkdir(parents=True, exist_ok=True)
    merged.save_pretrained(merged_dir, safe_serialization=True, max_shard_size="5GB")
    tok.save_pretrained(merged_dir)

    # Copy any auxiliary HF files (chat_template.jinja, preprocessor_config, etc.) needed by llama.cpp
    src_dir = Path(args.model_dir)
    for fname in (
        "chat_template.jinja",
        "preprocessor_config.json",
        "video_preprocessor_config.json",
        "generation_config.json",
        "merges.txt",
        "vocab.json",
    ):
        src_f = src_dir / fname
        dst_f = merged_dir / fname
        if src_f.exists() and not dst_f.exists():
            shutil.copy2(src_f, dst_f)

    total_wall_s = time.time() - t_start
    metrics = {
        "model_dir": args.model_dir,
        "data": args.data,
        "raw_steps": len(raw_records),
        "encoded_steps": len(encoded),
        "skipped_steps": skipped_mismatch,
        "train_steps": len(train_items),
        "val_steps": len(val_items),
        "unique_cases": len(all_cids),
        "epochs": args.epochs,
        "lr": args.lr,
        "lora_r": args.lora_r,
        "lora_alpha": args.lora_alpha,
        "lora_dropout": args.lora_dropout,
        "grad_accum": args.grad_accum,
        "max_seq_len": args.max_seq_len,
        "target_modules": TARGET_MODULES_REGEX,
        "total_opt_steps": opt_step,
        "tokens_seen": tokens_seen,
        "train_wall_s": train_wall_s,
        "total_wall_s": total_wall_s,
        "gpu_hours": total_wall_s / 3600.0,
        "peak_vram_gb": torch.cuda.max_memory_allocated() / 1e9,
        "history": history,
    }
    Path(args.metrics_out).parent.mkdir(parents=True, exist_ok=True)
    Path(args.metrics_out).write_text(json.dumps(metrics, indent=2) + "\n", encoding="utf-8")
    print(f"Saved metrics to {args.metrics_out} (total_wall_s={total_wall_s:.1f}s)", flush=True)


if __name__ == "__main__":
    main()
