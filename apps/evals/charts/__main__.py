"""Draws the eval charts in the README and on the site as SVG.

    python3 apps/evals/charts

Writes a light and a dark file of each chart to docs/assets/evals/, and the light trade-off chart to
apps/web/public/evals/. The values are the README's eval table. Uses only the standard library.
"""

from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path

from canvas import Theme
from forms import BarRow, DotRow, Point, Range, bar_chart, dot_chart, point_chart

# The site's paper, ink and shu (light), and the app's dark surfaces and accent (dark).
THEMES = {
    "light": Theme(
        surface="#faf8f3",
        ink="#141210",
        muted="#5c564e",
        grid="#e8e3d9",
        baseline="#c2b9aa",
        accent="#781c35",
        grey="#bdb5a8",
    ),
    "dark": Theme(
        surface="#1a1a1d",
        ink="#ededf0",
        muted="#9d9da6",
        grid="#2c2c31",
        baseline="#4a4a52",
        accent="#d4567a",
        grey="#6a6a73",
    ),
}


@dataclass(frozen=True)
class Setup:
    """One row of the README's eval table: a model setup and the mean of its 3 runs."""

    name: str
    dev_percent: Range
    heldout_percent: Range
    median_secs: float
    p95_secs: float
    cost_per_1k: float


SETUPS = [
    Setup("As shipped, 9B", Range(64.3, 62.5, 67.0), Range(66.1, 63.8, 67.2), 2.7, 9.9, 2.49),
    Setup("Tuned 9B", Range(76.8, 73.2, 81.2), Range(81.0, 79.3, 82.8), 2.2, 11.2, 1.90),
    Setup("Fine-tuned 9B", Range(87.5, 86.6, 88.4), Range(87.4, 86.2, 87.9), 1.5, 10.2, 1.52),
    Setup("Voyager 27B", Range(78.3, 76.8, 79.5), Range(83.9, 82.8, 84.5), 4.3, 24.7, 2.64),
    Setup("Voyager 397B", Range(81.0, 79.5, 82.1), Range(81.0, 79.3, 82.8), 9.3, 49.2, 6.34),
]
#: The setup we run. Every chart is about this one, so it gets the accent.
CHOSEN = "Fine-tuned 9B"
#: The biggest model we compared with. Its slowest turns and its cost are written out too.
LARGEST = "Voyager 397B"


def draw_tradeoff(theme: Theme) -> str:
    # where each label goes, by hand. the points sit close together and there is no layout engine
    # here to move the text out of the way.
    places = {
        "As shipped, 9B": ("start", 12, 5),
        "Tuned 9B": ("end", -12, 5),
        "Fine-tuned 9B": ("end", -13, -4),
        "Voyager 27B": ("start", 12, 5),
        "Voyager 397B": ("end", -12, 5),
    }
    points = []
    for setup in SETUPS:
        percent = setup.heldout_percent.value
        note = f"${setup.cost_per_1k:.2f}"
        if setup.name == CHOSEN:
            note = f"{percent:.0f}% · {setup.median_secs} s · {note}"
        anchor, dx, dy = places[setup.name]
        points.append(
            Point(
                name=setup.name,
                x=setup.median_secs,
                y=percent,
                is_accent=setup.name == CHOSEN,
                note=note,
                anchor=anchor,
                dx=dx,
                dy=dy,
            )
        )
    return point_chart(
        theme,
        "Held-out pass rate vs. median latency per turn",
        "51 held-out cases, latency over all 136, mean of 3 runs. "
        "Cost per 1,000 turns: one A100 at $2.19/h; Voyager at list price.",
        points,
        x_title="median latency per turn",
        x_ticks=[1, 2, 5, 10],
        to_x_tick=_to_secs,
        y_title="held-out pass rate",
        y_ticks=[60, 70, 80, 90],
        to_y_tick=_to_percent,
        path=["As shipped, 9B", "Tuned 9B", "Fine-tuned 9B"],
    )


def draw_pass_rate(theme: Theme) -> str:
    rows = []
    for setup in SETUPS:
        dev, heldout = setup.dev_percent, setup.heldout_percent
        note = ""
        if setup.name == CHOSEN:
            note = f"{_to_percent(dev.value)} / {_to_percent(heldout.value)}"
        rows.append(DotRow(setup.name, [dev, heldout], setup.name == CHOSEN, note))
    return dot_chart(
        theme,
        "Eval checks passed",
        "Mean of 3 runs; the thin line is the lowest to highest run.",
        rows,
        [("Dev set (85 cases)", True), ("Held-out set (51 cases)", False)],
        ticks=[60, 70, 80, 90],
        to_tick=_to_percent,
        row_height=42,
    )


def draw_reply_time(theme: Theme) -> str:
    notes = {}
    for setup in SETUPS:
        if setup.name == CHOSEN:
            notes[setup.name] = f"{setup.median_secs} s / {setup.p95_secs} s"
        elif setup.name == LARGEST:
            notes[setup.name] = f"{setup.p95_secs} s"
    rows = [
        DotRow(
            setup.name,
            [Range.exact(setup.median_secs), Range.exact(setup.p95_secs)],
            setup.name == CHOSEN,
            notes.get(setup.name, ""),
        )
        for setup in SETUPS
    ]
    return dot_chart(
        theme,
        "Reply time per turn",
        "Engine time per answered turn, dev and held-out runs together.",
        rows,
        [("Median turn", False), ("Slowest 5% of turns (p95)", True)],
        ticks=[0, 10, 20, 30, 40, 50],
        to_tick=_to_secs,
        row_height=40,
    )


def draw_cost(theme: Theme) -> str:
    rows = [
        BarRow(
            setup.name,
            setup.cost_per_1k,
            is_accent=setup.name == CHOSEN,
            show_value=setup.name in (CHOSEN, LARGEST),
        )
        for setup in SETUPS
    ]
    return bar_chart(
        theme,
        "Cost per 1,000 turns",
        "Own GPU: A100 hours at the RunPod secure price. Gateway: its listed token prices.",
        rows,
        to_tick=lambda dollars: f"${dollars:.0f}",
        to_value=lambda dollars: f"${dollars:.2f}",
        row_height=38,
    )


CHARTS = {
    "eval-tradeoff": draw_tradeoff,
    "eval-pass-rate": draw_pass_rate,
    "reply-time": draw_reply_time,
    "cost": draw_cost,
}


def main() -> None:
    root = Path(__file__).resolve().parents[3]
    docs = root / "docs" / "assets" / "evals"
    docs.mkdir(parents=True, exist_ok=True)
    for name, draw in CHARTS.items():
        for mode, theme in THEMES.items():
            path = docs / f"{name}-{mode}.svg"
            path.write_text(draw(theme))
            print(path.relative_to(root))
    # The site's landing page is light only.
    path = root / "apps" / "web" / "public" / "evals" / "eval-tradeoff.svg"
    path.write_text(draw_tradeoff(THEMES["light"]))
    print(path.relative_to(root))


def _to_percent(value: float) -> str:
    return f"{value:.0f}%"


def _to_secs(value: float) -> str:
    return f"{value:g} s"


if __name__ == "__main__":
    main()
