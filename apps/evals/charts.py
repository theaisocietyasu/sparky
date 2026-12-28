"""Draws the eval charts in the README and on the site as SVG.

    python3 apps/evals/charts.py

Writes a light and a dark file of each chart to docs/assets/evals/, and the light trade-off chart to
apps/web/public/evals/. The values are the README's eval table. Uses only the standard library.
"""

import math
from html import escape
from pathlib import Path

# --- Chart kit --------------------------------------------------------------------------------------------------------
#
# The house style: a left-aligned title and one setup line; hairline gridlines on the value axis only; no axis lines
# but the baseline; muted tick labels with tabular figures; one accent for the series the chart is about and grey for
# the rest; at most 3 values written on the chart. The axis and the alt text carry the rest.


def esc(value):
    return escape(str(value), quote=True)


# why write svg by hand and not matplotlib? svg is just text. so no dependency, it stays sharp at
# any size, and we control every pixel so it matches the site. the downside is we have to do our
# own layout, which is what this class is.
class Canvas:
    """One SVG: a card in the theme's surface, the title and setup line, and a plot box for the chart to draw into."""

    def __init__(self, theme, title, setup, width, plot_height, *, left, right=28, head=72, foot=40):
        self.t = theme
        self.title = title
        self.width = width
        px, py = theme["pad"]
        self.left = px + left
        self.right = width - px - right
        self.top = py + head
        self.bottom = self.top + plot_height
        self.height = round(self.bottom + foot + py)
        self.parts, self.defs = [], []
        self.text(px, py + 17, title, size=theme["title_size"], color="ink", weight=theme["title_weight"],
                  font=theme["title_font"])
        self.text(px, py + 39, setup, size=12.5)

    def add(self, element):
        self.parts.append(element)

    def text(self, x, y, body, *, size=12, color="muted", weight=400, anchor="start", font=None, nums=False):
        family = f' font-family="{esc(font)}"' if font else ""
        style = ' style="font-variant-numeric:tabular-nums"' if nums else ""
        self.add(
            f'<text x="{x:.1f}" y="{y:.1f}" font-size="{size}" font-weight="{weight}" text-anchor="{anchor}" '
            f'fill="{self.t[color]}"{family}{style}>{esc(body)}</text>'
        )

    def line(self, x1, y1, x2, y2, color, *, width=1, dash=None, opacity=None, cap="butt"):
        extra = (f' stroke-dasharray="{dash}"' if dash else "") + (f' opacity="{opacity}"' if opacity else "")
        self.add(
            f'<line x1="{x1:.1f}" y1="{y1:.1f}" x2="{x2:.1f}" y2="{y2:.1f}" stroke="{color}" stroke-width="{width}" '
            f'stroke-linecap="{cap}"{extra}/>'
        )

    def path(self, d, color, *, width=2, dash=None, opacity=None):
        extra = (f' stroke-dasharray="{dash}"' if dash else "") + (f' opacity="{opacity}"' if opacity else "")
        self.add(
            f'<path d="{d}" fill="none" stroke="{color}" stroke-width="{width}" stroke-linejoin="round" '
            f'stroke-linecap="round"{extra}/>'
        )

    def dot(self, x, y, color, r=4.5, hollow=False):
        """A marker with a 2 px ring of the surface color, so it stays clear where it crosses a line."""
        if hollow:
            self.add(f'<circle cx="{x:.1f}" cy="{y:.1f}" r="{r}" fill="{self.t["surface"]}" stroke="{color}" '
                     f'stroke-width="2"/>')
        else:
            self.add(f'<circle cx="{x:.1f}" cy="{y:.1f}" r="{r}" fill="{color}" stroke="{self.t["surface"]}" '
                     f'stroke-width="2"/>')

    def bar(self, x0, mid, length, thick, color):
        """A horizontal bar from x0: square at the baseline, a 4 px rounded end."""
        r = min(4, length / 2, thick / 2)
        top, bottom, end = mid - thick / 2, mid + thick / 2, x0 + length
        self.add(
            f'<path d="M{x0:.1f},{top:.1f} H{end - r:.1f} Q{end:.1f},{top:.1f} {end:.1f},{top + r:.1f} '
            f'V{bottom - r:.1f} Q{end:.1f},{bottom:.1f} {end - r:.1f},{bottom:.1f} H{x0:.1f} Z" fill="{color}"/>'
        )

    def wash(self, d, color):
        """A fill that fades from the theme's wash opacity at the top to nothing at the baseline."""
        name = f"wash{len(self.defs)}"
        self.defs.append(
            f'<linearGradient id="{name}" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{color}" '
            f'stop-opacity="{self.t["wash"]}"/><stop offset="1" stop-color="{color}" stop-opacity="0"/></linearGradient>'
        )
        self.add(f'<path d="{d}" fill="url(#{name})"/>')

    def key(self, entries, y=None):
        """A one-line legend above the plot: [(name, color, hollow)]."""
        x, y = self.left, y or self.top - 18
        for name, color, hollow in entries:
            self.dot(x + 4, y - 4, color, r=4.5 if hollow else 5, hollow=hollow)
            self.text(x + 14, y, name, size=12)
            x += 14 + 6.8 * len(name) + 22

    def y_axis(self, ticks, fmt, y_of, label=None):
        """Horizontal hairlines with tick labels on the left. The first tick is the baseline. The axis label sits
        above the tick labels, unrotated."""
        for i, value in enumerate(ticks):
            y = y_of(value)
            self.line(self.left, y, self.right, y, self.t["baseline" if i == 0 else "grid"])
            self.text(self.left - 10, y + 4, fmt(value), size=11.5, anchor="end", nums=True)
        if label:
            self.text(self.t["pad"][0], self.top - 18, label, size=11.5)

    def x_axis(self, ticks, fmt, x_of, *, grid, label=None):
        """Tick labels under the plot, with vertical hairlines when grid is set. The axis label is right-aligned below."""
        for i, value in enumerate(ticks):
            x = x_of(value)
            if grid:
                self.line(x, self.top, x, self.bottom, self.t["baseline" if i == 0 and grid == "baseline" else "grid"])
            self.text(x, self.bottom + 20, fmt(value), size=11.5, anchor="middle", nums=True)
        if label:
            self.text(self.right, self.bottom + 38, label, size=11.5, anchor="end")

    def svg(self):
        t = self.t
        card = f'<rect width="{self.width}" height="{self.height}" rx="{t["radius"]}" fill="{t["card"]}"/>' if t["card"] else ""
        defs = f"<defs>{''.join(self.defs)}</defs>" if self.defs else ""
        return (
            f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {self.width} {self.height}" width="{self.width}" '
            f'height="{self.height}" font-family="{esc(t["font"])}" role="img" aria-label="{esc(self.title)}">'
            f"<title>{esc(self.title)}</title>{defs}{card}" + "".join(self.parts) + "</svg>\n"
        )


# a scale is just a function: value in -> pixel out.
#
# but why log? if one model costs 0.03 and another costs 3, on a normal axis the cheap ones all
# sit on top of each other at zero. on a log axis every step is "10x more", so they spread out.
def log_scale(low, high, start, stop):
    return lambda v: start + (stop - start) * math.log(v / low) / math.log(high / low)


def linear_scale(low, high, start, stop):
    return lambda v: start + (stop - start) * (v - low) / (high - low)


def decades(low, high):
    out, value = [], low
    while value <= high * 1.0001:
        out.append(value)
        value *= 10
    return out


# people like 0, 5, 10 and not 0, 3.7, 7.4. so try nice steps (1, 2, 2.5, 5 and their x10s) from
# small to big and take the first one that needs only a few lines.
def linear_ticks(top, most=5):
    """Ticks from 0 at a round step, ending at or above top."""
    for power in range(-3, 8):
        for step in (1, 2, 2.5, 5):
            size = step * 10**power
            if top / size <= most:
                count = math.ceil(top / size - 1e-9)
                return [i * size for i in range(count + 1)]
    raise ValueError(top)


# --- Chart forms ------------------------------------------------------------------------------------------------------


def hbars(theme, title, setup, rows, *, fmt, x_label=None, label_width=150, width=760, row_h=42):
    """Horizontal bars from zero, one per row: [(label, value, accent, show_value, before)].

    value: a number, or (median, min, max) of repeats, drawn as the median with a whisker from min to max.

    accent: draw in the accent color, or grey. before: an earlier value of the same row, drawn as a dashed outline
    behind the bar, or None. show_value: write the value at the bar's end (and at the outline's end if there is one).
    """
    c = Canvas(theme, title, setup, width, row_h * len(rows), left=label_width, right=72, head=60,
               foot=48 if x_label else 30)
    rows = [(label, v if isinstance(v, tuple) else (v, v, v), a, show, b) for label, v, a, show, b in rows]
    ticks = linear_ticks(max(max(v[2], b or 0) for _, v, _, _, b in rows))
    x_of = linear_scale(0, ticks[-1], c.left, c.right)
    c.x_axis(ticks, lambda v: fmt(v, tick=True), x_of, grid="baseline", label=x_label)
    thick = min(22, row_h * 0.55)
    for i, (label, (value, low, high), accent, show, before) in enumerate(rows):
        mid = c.top + row_h * (i + 0.5)
        color = theme["accent"] if accent else theme["grey"]
        c.text(c.left - 12, mid + 4.5, label, size=13, color="ink", anchor="end")
        if before:
            w = x_of(before) - c.left
            c.add(
                f'<path d="M{c.left:.1f},{mid - thick / 2 + 0.75:.1f} H{c.left + w - 4:.1f} '
                f'Q{c.left + w - 0.75:.1f},{mid - thick / 2 + 0.75:.1f} {c.left + w - 0.75:.1f},{mid - thick / 2 + 4:.1f} '
                f'V{mid + thick / 2 - 4:.1f} Q{c.left + w - 0.75:.1f},{mid + thick / 2 - 0.75:.1f} '
                f'{c.left + w - 4:.1f},{mid + thick / 2 - 0.75:.1f} H{c.left:.1f}" fill="none" '
                f'stroke="{theme["grey"]}" stroke-width="1.5" stroke-dasharray="3 3"/>'
            )
        c.bar(c.left, mid, x_of(value) - c.left, thick, color)
        if high > low:
            c.line(x_of(low), mid, x_of(high), mid, theme["ink"], width=1.5, opacity=0.55, cap="round")
        if show:
            c.text(max(x_of(value), x_of(high)) + 8, mid + 4.5, fmt(value), size=12.5, color="ink", weight=600, nums=True)
            if before:
                c.text(x_of(before) + 8, mid + 4.5, fmt(before), size=12.5, weight=400, nums=True)
    return c.svg()


def dot_rows(theme, title, setup, rows, series, *, scale, ticks, fmt, x_label=None, reference=None, labels=(),
             key_color="accent", label_width=150, width=760, row_h=40):
    """One row per entity with a dot per series on a shared value axis, joined by a thin line.

    rows: [(label, accent, [value or (value, low, high) per series])]. series: [(name, hollow)], shown in a key.
    scale: "log" or "linear" over (ticks[0], ticks[-1]). reference: (value, name), a dashed line across the plot.
    labels: [(row, text)], at most 3 values, each written after the row's rightmost mark. key_color: the theme color of the key's
    markers, "accent" when every row is the accent, "ink" when the accent marks one row.
    """
    c = Canvas(theme, title, setup, width, row_h * len(rows), left=label_width, right=40, head=84,
               foot=48 if x_label else 30)
    make = log_scale if scale == "log" else linear_scale
    x_of = make(ticks[0], ticks[-1], c.left, c.right)
    c.x_axis(ticks, fmt, x_of, grid=True, label=x_label)
    c.key([(name, theme[key_color], hollow) for name, hollow in series])
    if reference:
        value, name = reference
        x = x_of(value)
        c.line(x, c.top - 6, x, c.bottom, theme["muted"], width=1.5, dash="5 4")
        c.text(x - 8, c.top + 8, name, size=12, anchor="end", color="muted")
    offsets = [0] * len(series) if len(series) == 1 else [(-4 if i == 0 else 4) for i in range(len(series))]
    for i, (label, accent, values) in enumerate(rows):
        mid = c.top + row_h * (i + 0.5)
        color = theme["accent"] if accent else theme["grey"]
        c.text(c.left - 12, mid + 4.5, label, size=13, color="ink", anchor="end")
        points = [v if isinstance(v, tuple) else (v, v, v) for v in values]
        if len(points) > 1 and not any(low != high for _, low, high in points):
            xs = [x_of(v) for v, _, _ in points]
            c.line(min(xs), mid, max(xs), mid, color, width=2, opacity=0.35)
        for j, (value, low, high) in enumerate(points):
            y = mid + (offsets[j] if any(lo != hi for _, lo, hi in points) else 0)
            if high > low:
                c.line(x_of(low), y, x_of(high), y, color, width=2, opacity=0.4, cap="round")
            c.dot(x_of(value), y, color, r=5 if series[j][1] else 5.5, hollow=series[j][1])
    for i, body in labels:
        end = max(v[2] if isinstance(v, tuple) else v for v in rows[i][2])
        mid = c.top + row_h * (i + 0.5)
        c.text(x_of(end) + 12, mid + 4.5, body, size=12.5, color="ink", weight=600, nums=True)
    return c.svg()


def scatter(theme, title, setup, points, *, x_ticks, x_fmt, x_label, y_ticks, y_fmt, y_label, path=(), width=760):
    """Labelled points on a log x axis and a linear y axis.

    points: {name: (x, y, accent, (anchor, dx, dy), value_text or None)}. path: names joined in order by a thin
    dashed line, for steps of the same model.
    """
    c = Canvas(theme, title, setup, width, 260, left=50, right=40, head=86)
    x_of = log_scale(x_ticks[0], x_ticks[-1], c.left, c.right)
    y_of = linear_scale(y_ticks[0], y_ticks[-1], c.bottom, c.top)
    c.y_axis(y_ticks, y_fmt, y_of, y_label)
    c.x_axis(x_ticks, x_fmt, x_of, grid=False, label=x_label)
    if path:
        d = " ".join(f"{'M' if i == 0 else 'L'}{x_of(points[n][0]):.1f},{y_of(points[n][1]):.1f}" for i, n in enumerate(path))
        c.path(d, theme["accent"], width=1.5, dash="1 5", opacity=0.7)
    for name, (x, y, accent, _, _) in sorted(points.items(), key=lambda kv: kv[1][2]):
        c.dot(x_of(x), y_of(y), theme["accent"] if accent else theme["grey"], r=6.5 if accent else 5.5)
    for name, (x, y, accent, (anchor, dx, dy), value) in points.items():
        c.text(x_of(x) + dx, y_of(y) + dy, name, size=13, color="ink", weight=600 if accent else 400, anchor=anchor)
        if value:
            c.text(x_of(x) + dx, y_of(y) + dy + 17, value, size=12.5, anchor=anchor, nums=True)
    return c.svg()


# --- Sparky's eval charts ---------------------------------------------------------------------------------------------

# The site's paper, ink and shu (light), and the app's dark surfaces and accent (dark). Titles in the site's serif.
SANS = '"Inter Variable", Inter, ui-sans-serif, system-ui, -apple-system, "Segoe UI", sans-serif'
SERIF = '"Noto Serif JP Variable", "Noto Serif JP", "Hiragino Mincho ProN", "Yu Mincho", Georgia, serif'
THEMES = {
    "light": {
        "font": SANS, "title_font": SERIF, "title_size": 17, "title_weight": 700,
        "pad": (28, 26), "card": "#faf8f3", "radius": 12, "surface": "#faf8f3",
        "ink": "#141210", "muted": "#5c564e", "grid": "#e8e3d9", "baseline": "#c2b9aa",
        "accent": "#781c35", "grey": "#bdb5a8", "wash": 0.14,
    },
    "dark": {
        "font": SANS, "title_font": SERIF, "title_size": 17, "title_weight": 700,
        "pad": (28, 26), "card": "#1a1a1d", "radius": 12, "surface": "#1a1a1d",
        "ink": "#ededf0", "muted": "#9d9da6", "grid": "#2c2c31", "baseline": "#4a4a52",
        "accent": "#d4567a", "grey": "#6a6a73", "wash": 0.22,
    },
}

# The README's eval table: mean of 3 runs, (mean, lowest run, highest run) for pass rates in %.
SETUPS = ["As shipped, 9B", "Tuned 9B", "Fine-tuned 9B", "Voyager 27B", "Voyager 397B"]
CHOSEN = "Fine-tuned 9B"
DEV = [(64.3, 62.5, 67.0), (76.8, 73.2, 81.2), (87.5, 86.6, 88.4), (78.3, 76.8, 79.5), (81.0, 79.5, 82.1)]
HELDOUT = [(66.1, 63.8, 67.2), (81.0, 79.3, 82.8), (87.4, 86.2, 87.9), (83.9, 82.8, 84.5), (81.0, 79.3, 82.8)]
MEDIAN_S = [2.7, 2.2, 1.5, 4.3, 9.3]
P95_S = [9.9, 11.2, 10.2, 24.7, 49.2]
COST_PER_1K = [2.49, 1.90, 1.52, 2.64, 6.34]


def tradeoff(theme):
    place = {
        "As shipped, 9B": ("start", 12, 5),
        "Tuned 9B": ("end", -12, 5),
        "Fine-tuned 9B": ("end", -13, -4),
        "Voyager 27B": ("start", 12, 5),
        "Voyager 397B": ("end", -12, 5),
    }
    return scatter(
        theme,
        "Held-out pass rate vs. median latency per turn",
        "51 held-out cases, latency over all 136, mean of 3 runs. Cost per 1,000 turns: one A100 at $2.19/h; Voyager at list price.",
        {
            name: (MEDIAN_S[i], HELDOUT[i][0], name == CHOSEN, place[name],
                   f"{HELDOUT[i][0]:.0f}% · {MEDIAN_S[i]} s · ${COST_PER_1K[i]:.2f}" if name == CHOSEN else f"${COST_PER_1K[i]:.2f}")
            for i, name in enumerate(SETUPS)
        },
        x_ticks=[1, 2, 5, 10],
        x_fmt=lambda v: f"{v:g} s",
        x_label="median latency per turn",
        y_ticks=[60, 70, 80, 90],
        y_fmt=lambda v: f"{v:.0f}%",
        y_label="held-out pass rate",
        path=["As shipped, 9B", "Tuned 9B", "Fine-tuned 9B"],
    )


def pass_rate(theme):
    chosen = SETUPS.index(CHOSEN)
    return dot_rows(
        theme,
        "Eval checks passed",
        "Mean of 3 runs; the thin line is the lowest to highest run.",
        [(name, name == CHOSEN, [DEV[i], HELDOUT[i]]) for i, name in enumerate(SETUPS)],
        [("Dev set (85 cases)", True), ("Held-out set (51 cases)", False)],
        scale="linear",
        ticks=[60, 70, 80, 90],
        fmt=lambda v: f"{v:.0f}%",
        labels=[(chosen, f"{DEV[chosen][0]:.0f}% / {HELDOUT[chosen][0]:.0f}%")],
        key_color="muted",
        label_width=120,
        row_h=42,
    )


def reply_time(theme):
    chosen = SETUPS.index(CHOSEN)
    return dot_rows(
        theme,
        "Reply time per turn",
        "Engine time per answered turn, dev and held-out runs together.",
        [(name, name == CHOSEN, [MEDIAN_S[i], P95_S[i]]) for i, name in enumerate(SETUPS)],
        [("Median turn", False), ("Slowest 5% of turns (p95)", True)],
        scale="linear",
        ticks=[0, 10, 20, 30, 40, 50],
        fmt=lambda v: f"{v:g} s",
        labels=[(chosen, f"{MEDIAN_S[chosen]} s / {P95_S[chosen]} s"), (len(SETUPS) - 1, f"{P95_S[-1]} s")],
        key_color="muted",
        label_width=120,
    )


def cost(theme):
    shown = {CHOSEN, "Voyager 397B"}
    return hbars(
        theme,
        "Cost per 1,000 turns",
        "Own GPU: A100 hours at the RunPod secure price. Gateway: its listed token prices.",
        [(name, COST_PER_1K[i], name == CHOSEN, name in shown, None) for i, name in enumerate(SETUPS)],
        fmt=lambda v, tick=False: f"${v:.0f}" if tick else f"${v:.2f}",
        label_width=120,
        row_h=38,
    )


CHARTS = {
    "eval-tradeoff": tradeoff,
    "eval-pass-rate": pass_rate,
    "reply-time": reply_time,
    "cost": cost,
}


def main():
    root = Path(__file__).resolve().parents[2]
    docs = root / "docs" / "assets" / "evals"
    docs.mkdir(parents=True, exist_ok=True)
    for name, draw in CHARTS.items():
        for mode, theme in THEMES.items():
            (docs / f"{name}-{mode}.svg").write_text(draw(theme))
            print(f"docs/assets/evals/{name}-{mode}.svg")
    # The site's landing page is light only.
    (root / "apps" / "web" / "public" / "evals" / "eval-tradeoff.svg").write_text(tradeoff(THEMES["light"]))
    print("apps/web/public/evals/eval-tradeoff.svg")


if __name__ == "__main__":
    main()
