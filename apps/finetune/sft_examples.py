"""Turns SFT steps into token ids with labels, and splits them into train and validation."""

from __future__ import annotations

import random
from typing import Any

Example = dict[str, Any]

#: The label the loss skips.
IGNORED = -100
#: With fewer cases than this, all of them are trained on and nothing is held back.
MIN_CASES_TO_SPLIT = 20


def encode_records(tokenizer: Any, records: list[dict[str, Any]], max_tokens: int) -> list[Example]:
    """Every record that can be trained on. The others are left out."""
    examples = [encode_record(tokenizer, record, max_tokens) for record in records]
    return [example for example in examples if example is not None]


# this is the most important bit in the file. every example has two parts:
#
# [ prompt: system, tools, history ] [ what the assistant said ]
# labels:  -100 -100 -100 -100 ...     real tokens
#
# -100 means "no loss here". but why? because the prompt is thousands of tokens we wrote
# ourselves. without the mask the model would spend its training learning to write our system
# prompt instead of learning to answer.
def encode_record(tokenizer: Any, record: dict[str, Any], max_tokens: int) -> Example | None:
    texts = split_text(tokenizer, record)
    if texts is None:
        return None
    prompt, completion = texts
    prompt_ids = tokenizer(prompt, add_special_tokens=False).input_ids
    completion_ids = tokenizer(completion, add_special_tokens=False).input_ids
    # too long: skip and not cut. the answer is at the end, so cutting would remove exactly the
    # part we want to learn.
    if not completion_ids or len(prompt_ids) + len(completion_ids) > max_tokens:
        return None
    return {
        "case_id": record["case_id"],
        "input_ids": prompt_ids + completion_ids,
        "labels": [IGNORED] * len(prompt_ids) + completion_ids,
        "completion_tokens": len(completion_ids),
    }


def split_text(tokenizer: Any, record: dict[str, Any]) -> tuple[str, str] | None:
    """The prompt and the assistant's part, as the chat template writes them."""
    enable_thinking = bool(record.get("enable_thinking", False))
    options = {
        "tools": record.get("tools"),
        "tokenize": False,
        "enable_thinking": enable_thinking,
    }
    messages = record["messages"]
    answer = build_answer(record["assistant"], enable_thinking=enable_thinking)
    prompt = tokenizer.apply_chat_template(messages, add_generation_prompt=True, **options)
    full = tokenizer.apply_chat_template(
        [*messages, answer], add_generation_prompt=False, **options
    )
    # we find the assistant part by cutting the prompt off the full text. that only works if the
    # full text really starts with the prompt. if the template changed something in between, the
    # cut is in the wrong place, so skip it.
    if not full.startswith(prompt):
        return None
    completion = full.removeprefix(prompt)
    return (prompt, completion) if completion.strip() else None


def build_answer(assistant: dict[str, Any], *, enable_thinking: bool) -> dict[str, Any]:
    """The assistant message to learn, without the fields that are empty."""
    message = {"role": "assistant", "content": assistant.get("content") or ""}
    if enable_thinking and assistant.get("reasoning_content"):
        message["reasoning_content"] = assistant["reasoning_content"]
    if assistant.get("tool_calls"):
        message["tool_calls"] = assistant["tool_calls"]
    return message


# step 1 and step 2 of a case share almost the whole prompt. if one is in train and the other in
# val, val is not unseen anymore and the loss looks better than it is. so split by case.
def split_by_case(
    examples: list[Example], val_fraction: float, rng: random.Random
) -> tuple[list[Example], list[Example]]:
    """Training and validation examples. All steps of one case land on the same side."""
    case_ids = sorted({example["case_id"] for example in examples})
    rng.shuffle(case_ids)
    val_count = 0
    if len(case_ids) >= MIN_CASES_TO_SPLIT:
        val_count = max(1, round(len(case_ids) * val_fraction))
    val_ids = set(case_ids[:val_count])
    train = [example for example in examples if example["case_id"] not in val_ids]
    val = [example for example in examples if example["case_id"] in val_ids]
    return train, val
