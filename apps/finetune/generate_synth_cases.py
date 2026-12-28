#!/usr/bin/env python3
"""Generate fresh synthetic student-style training cases for Sparky teacher rollouts.

Strictly authored from general ASU campus knowledge and Sparky's documented capabilities
(sparky.toml, wiring/prompt.rs, evals/suites). Never copies or paraphrases dev/held-out cases.
"""

# we want to teach a small model to behave like a big one inside sparky. for that we need a lot of
# student questions. they live in synth_cases/, one file per thing we want it to learn: read a
# page, remember, dont remember, calculate, refuse...
#
# one rule on top of all: nothing in there can be a copy of the dev or held out cases. if the model
# trains on the test, the test score means nothing.

from __future__ import annotations

import argparse
import json
from collections import Counter
from pathlib import Path

from synth_cases import calculate, clarify, conversation, pages, personal, refuse, search, voice
from synth_cases.case import Case

#: Every group of cases, in the order they are written. A new group is a new file and a name here.
GROUPS = (pages, personal, conversation, calculate, search, clarify, refuse, voice)


def main() -> None:
    args = parse_args()
    out_dir = Path(args.out)
    cases = [case for group in GROUPS for case in group.build_cases()]
    ensure_unique_ids(cases)
    out_file = out_dir / "synth_train.jsonl"
    write_jsonl(out_file, cases)
    if args.shards > 1:
        for index in range(args.shards):
            # like dealing cards: 0, 4, 8... to the first one, 1, 5, 9... to the second. so every
            # shard gets a mix and not one shard with all the slow questions.
            write_jsonl(out_dir / f"shard_{index}" / "cases.jsonl", cases[index :: args.shards])
    print_summary(cases, args.shards, out_file)


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser()
    parser.add_argument("--out", required=True, help="Output directory for synthetic JSONL files")
    parser.add_argument("--shards", type=int, default=4, help="Also write N shard subdirectories")
    return parser.parse_args()


# the id is also the fake user id, so two cases with the same id would share a memory.
def ensure_unique_ids(cases: list[Case]) -> None:
    ids = [case["id"] for case in cases]
    assert len(ids) == len(set(ids)), "Duplicate case IDs!"


def write_jsonl(path: Path, cases: list[Case]) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    lines = [json.dumps(case, ensure_ascii=False) + "\n" for case in cases]
    path.write_text("".join(lines), encoding="utf-8")


def print_summary(cases: list[Case], shards: int, out_file: Path) -> None:
    two_turn = sum(1 for case in cases if case.get("follow_up"))
    print(
        f"Wrote {len(cases)} synthetic cases ({two_turn} two-turn, {len(cases) + two_turn} "
        f"total turns, {shards} shards) to {out_file}"
    )
    counts = Counter(suite for case in cases for suite in case["suites"])
    for suite, count in sorted(counts.items()):
        print(f"  {suite:16s}: {count}")


if __name__ == "__main__":
    main()
