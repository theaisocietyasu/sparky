"""The chart kit: one SVG card with a title, a plot box, axes and the few marks a chart is made of.

The house style: a left-aligned title and one setup line; hairline gridlines on the value axis only;
no axis lines but the baseline; muted tick labels with tabular figures; one accent for the series
the chart is about and grey for the rest; at most 3 values written on the chart. The axis and the
alt text carry the rest.
"""

# why write svg by hand and not matplotlib? svg is just text. so no dependency, it stays sharp at
# any size, and we control every pixel so it matches the site. the downside is we have to do our
# own layout, which is what this file is.

from __future__ import annotations

import math
from collections.abc import Callable
from dataclasses import dataclass
from html import escape

#: Turns a value into a pixel, or a value into its label.
Scale = Callable[[float], float]
Label = Callable[[float], str]

# Titles in the site's serif, the rest in its sans.
SANS = '"Inter Variable", Inter, ui-sans-serif, system-ui, -apple-system, "Segoe UI", sans-serif'
SERIF = (
    '"Noto Serif JP Variable", "Noto Serif JP", "Hiragino Mincho ProN", "Yu Mincho", Georgia, serif'
)
PAD_X, PAD_Y = 28, 26
CARD_RADIUS = 12
TICK_SIZE = 11.5


@dataclass(frozen=True)
class Theme:
    """The colors of one mode."""

    surface: str
    ink: str
    muted: str
    grid: str
    baseline: str
    accent: str
    grey: str


class Canvas:
    """One SVG: a card, the title and setup line, and a plot box for the chart to draw into."""

    def __init__(
        self,
        theme: Theme,
        title: str,
        setup: str,
        width: int,
        plot_height: int,
        *,
        left: int,
        right: int,
        head: int,
        foot: int,
    ):
        self.theme = theme
        self.title = title
        self.width = width
        self.left = PAD_X + left
        self.right = width - PAD_X - right
        self.top = PAD_Y + head
        self.bottom = self.top + plot_height
        self.height = round(self.bottom + foot + PAD_Y)
        self.parts: list[str] = []
        self.text(PAD_X, PAD_Y + 17, title, size=17, color=theme.ink, weight=700, font=SERIF)
        self.text(PAD_X, PAD_Y + 39, setup, size=12.5)

    # --- marks ---

    def text(
        self,
        x: float,
        y: float,
        body: str,
        *,
        size: float = 12,
        color: str = "",
        weight: int = 400,
        anchor: str = "start",
        font: str = "",
        is_number: bool = False,
    ) -> None:
        """One line of text, muted unless a color is given. Numbers get figures of one width."""
        family = f' font-family="{_escape(font)}"' if font else ""
        style = ' style="font-variant-numeric:tabular-nums"' if is_number else ""
        self.parts.append(
            f'<text x="{x:.1f}" y="{y:.1f}" font-size="{size}" font-weight="{weight}" '
            f'text-anchor="{anchor}" fill="{color or self.theme.muted}"{family}{style}>'
            f"{_escape(body)}</text>"
        )

    def line(
        self,
        x1: float,
        y1: float,
        x2: float,
        y2: float,
        color: str,
        *,
        width: float = 1,
        opacity: float | None = None,
        cap: str = "butt",
    ) -> None:
        faded = f' opacity="{opacity}"' if opacity else ""
        self.parts.append(
            f'<line x1="{x1:.1f}" y1="{y1:.1f}" x2="{x2:.1f}" y2="{y2:.1f}" stroke="{color}" '
            f'stroke-width="{width}" stroke-linecap="{cap}"{faded}/>'
        )

    def dotted_path(self, points: list[tuple[float, float]], color: str) -> None:
        """A thin dotted line through the points, in order."""
        steps = []
        for index, (x, y) in enumerate(points):
            command = "M" if index == 0 else "L"
            steps.append(f"{command}{x:.1f},{y:.1f}")
        self.parts.append(
            f'<path d="{" ".join(steps)}" fill="none" stroke="{color}" stroke-width="1.5" '
            f'stroke-linejoin="round" stroke-linecap="round" stroke-dasharray="1 5" opacity="0.7"/>'
        )

    def dot(self, x: float, y: float, color: str, radius: float, *, hollow: bool = False) -> None:
        """A marker with a 2 px ring, so it stays clear where it crosses a line."""
        fill, stroke = color, self.theme.surface
        if hollow:
            fill, stroke = stroke, fill
        self.parts.append(
            f'<circle cx="{x:.1f}" cy="{y:.1f}" r="{radius}" fill="{fill}" stroke="{stroke}" '
            f'stroke-width="2"/>'
        )

    def bar(self, middle: float, length: float, thickness: float, color: str) -> None:
        """A horizontal bar from the left edge: square there, a 4 px rounded end."""
        radius = min(4, length / 2, thickness / 2)
        top, bottom = middle - thickness / 2, middle + thickness / 2
        start, end = self.left, self.left + length
        self.parts.append(
            f'<path d="M{start:.1f},{top:.1f} H{end - radius:.1f} '
            f"Q{end:.1f},{top:.1f} {end:.1f},{top + radius:.1f} "
            f"V{bottom - radius:.1f} "
            f"Q{end:.1f},{bottom:.1f} {end - radius:.1f},{bottom:.1f} "
            f'H{start:.1f} Z" fill="{color}"/>'
        )

    # --- around the plot ---

    def legend(self, entries: list[tuple[str, bool]]) -> None:
        """A one-line legend above the plot: the name of each series and if its dot is hollow."""
        x, y = self.left, self.top - 18
        for name, hollow in entries:
            self.dot(x + 4, y - 4, self.theme.muted, 4.5 if hollow else 5, hollow=hollow)
            self.text(x + 14, y, name)
            # no way to measure text here, so 6.8 px per letter is our guess of how wide it is.
            x += 14 + 6.8 * len(name) + 22

    def row_label(self, middle: float, label: str) -> None:
        """The name of a row, left of the plot."""
        color = self.theme.ink
        self.text(self.left - 12, middle + 4.5, label, size=13, color=color, anchor="end")

    def value_label(self, x: float, middle: float, body: str) -> None:
        """A value written next to its mark. At most 3 on a chart."""
        color = self.theme.ink
        self.text(x, middle + 4.5, body, size=12.5, color=color, weight=600, is_number=True)

    def y_axis(self, ticks: list[float], to_label: Label, y_of: Scale, title: str) -> None:
        """Horizontal hairlines with tick labels on the left. The first tick is the baseline.

        The axis title sits above the tick labels, unrotated.
        """
        for index, value in enumerate(ticks):
            y = y_of(value)
            color = self.theme.baseline if index == 0 else self.theme.grid
            self.line(self.left, y, self.right, y, color)
            self.text(
                self.left - 10, y + 4, to_label(value), size=TICK_SIZE, anchor="end", is_number=True
            )
        self.text(PAD_X, self.top - 18, title, size=TICK_SIZE)

    def x_axis(
        self,
        ticks: list[float],
        to_label: Label,
        x_of: Scale,
        *,
        lines: list[str] | None = None,
        title: str = "",
    ) -> None:
        """Tick labels under the plot, over a hairline per tick when lines gives their colors."""
        for index, value in enumerate(ticks):
            x = x_of(value)
            if lines:
                self.line(x, self.top, x, self.bottom, lines[index])
            label = to_label(value)
            self.text(x, self.bottom + 20, label, size=TICK_SIZE, anchor="middle", is_number=True)
        if title:
            self.text(self.right, self.bottom + 38, title, size=TICK_SIZE, anchor="end")

    def to_svg(self) -> str:
        title = _escape(self.title)
        return (
            f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {self.width} {self.height}" '
            f'width="{self.width}" height="{self.height}" font-family="{_escape(SANS)}" '
            f'role="img" aria-label="{title}"><title>{title}</title>'
            f'<rect width="{self.width}" height="{self.height}" rx="{CARD_RADIUS}" '
            f'fill="{self.theme.surface}"/>' + "".join(self.parts) + "</svg>\n"
        )


# a scale is just a function: value in -> pixel out.
def linear_scale(low: float, high: float, start: float, stop: float) -> Scale:
    def to_pixel(value: float) -> float:
        return start + (stop - start) * (value - low) / (high - low)

    return to_pixel


# but why log? if one model costs 0.03 and another costs 3, on a normal axis the cheap ones all
# sit on top of each other at zero. on a log axis every step is "10x more", so they spread out.
def log_scale(low: float, high: float, start: float, stop: float) -> Scale:
    def to_pixel(value: float) -> float:
        return start + (stop - start) * math.log(value / low) / math.log(high / low)

    return to_pixel


# people like 0, 5, 10 and not 0, 3.7, 7.4. so try nice steps (1, 2, 2.5, 5 and their x10s) from
# small to big and take the first one that needs only a few lines.
def linear_ticks(top: float, most: int = 5) -> list[float]:
    """Ticks from 0 at a round step, ending at or above top."""
    for power in range(-3, 8):
        for step in (1, 2, 2.5, 5):
            size = step * 10**power
            if top / size <= most:
                count = math.ceil(top / size - 1e-9)
                return [index * size for index in range(count + 1)]
    raise ValueError(top)


def _escape(value: str) -> str:
    return escape(value, quote=True)
