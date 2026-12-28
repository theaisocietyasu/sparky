"""The three forms a chart can take: bars, rows of dots, and points on two axes."""

from __future__ import annotations

from dataclasses import dataclass

from canvas import Canvas, Label, Theme, linear_scale, linear_ticks, log_scale

WIDTH = 760
LABEL_WIDTH = 120


@dataclass(frozen=True)
class Range:
    """A value with the lowest and the highest run around it."""

    value: float
    low: float
    high: float

    @classmethod
    def exact(cls, value: float) -> Range:
        """A value that has no runs around it."""
        return cls(value, value, value)

    @property
    def is_spread(self) -> bool:
        return self.high > self.low


@dataclass(frozen=True)
class BarRow:
    """One bar. show_value writes the value at its end."""

    label: str
    value: float
    is_accent: bool
    show_value: bool


@dataclass(frozen=True)
class DotRow:
    """One row with a dot per series. note is written after the rightmost mark."""

    label: str
    values: list[Range]
    is_accent: bool
    note: str = ""


@dataclass(frozen=True)
class Point:
    """One labelled point. The label starts at (dx, dy) from the point, note goes under it."""

    name: str
    x: float
    y: float
    is_accent: bool
    note: str
    anchor: str
    dx: int
    dy: int


def bar_chart(
    theme: Theme,
    title: str,
    setup: str,
    rows: list[BarRow],
    *,
    to_tick: Label,
    to_value: Label,
    row_height: int,
) -> str:
    """Horizontal bars from zero, one per row."""
    height = row_height * len(rows)
    canvas = Canvas(
        theme, title, setup, WIDTH, height, left=LABEL_WIDTH, right=72, head=60, foot=30
    )
    ticks = linear_ticks(max(row.value for row in rows))
    x_of = linear_scale(0, ticks[-1], canvas.left, canvas.right)
    lines = [theme.baseline] + [theme.grid] * (len(ticks) - 1)
    canvas.x_axis(ticks, to_tick, x_of, lines=lines)
    thickness = min(22, row_height * 0.55)
    for index, row in enumerate(rows):
        middle = canvas.top + row_height * (index + 0.5)
        end = x_of(row.value)
        canvas.row_label(middle, row.label)
        canvas.bar(middle, end - canvas.left, thickness, _mark_color(theme, row.is_accent))
        if row.show_value:
            canvas.value_label(end + 8, middle, to_value(row.value))
    return canvas.to_svg()


def dot_chart(
    theme: Theme,
    title: str,
    setup: str,
    rows: list[DotRow],
    series: list[tuple[str, bool]],
    *,
    ticks: list[float],
    to_tick: Label,
    row_height: int,
) -> str:
    """One row per entity with a dot per series on a shared axis.

    series holds the name of each and if its dot is hollow, in the order of the values of a row.
    """
    height = row_height * len(rows)
    canvas = Canvas(
        theme, title, setup, WIDTH, height, left=LABEL_WIDTH, right=40, head=84, foot=30
    )
    x_of = linear_scale(ticks[0], ticks[-1], canvas.left, canvas.right)
    canvas.x_axis(ticks, to_tick, x_of, lines=[theme.grid] * len(ticks))
    canvas.legend(series)
    middles = [canvas.top + row_height * (index + 0.5) for index in range(len(rows))]
    for middle, row in zip(middles, rows, strict=True):
        color = _mark_color(theme, row.is_accent)
        canvas.row_label(middle, row.label)
        # two ranges on one line would hide each other, so the first goes a bit up and the second
        # a bit down. single dots stay on the line and get joined.
        has_ranges = any(value.is_spread for value in row.values)
        if not has_ranges:
            xs = [x_of(value.value) for value in row.values]
            canvas.line(min(xs), middle, max(xs), middle, color, width=2, opacity=0.35)
        for index, value in enumerate(row.values):
            hollow = series[index][1]
            y = middle
            if has_ranges:
                y += -4 if index == 0 else 4
            if value.is_spread:
                low, high = x_of(value.low), x_of(value.high)
                canvas.line(low, y, high, y, color, width=2, opacity=0.4, cap="round")
            canvas.dot(x_of(value.value), y, color, 5 if hollow else 5.5, hollow=hollow)
    # the notes come last, so no mark can sit on top of one.
    for middle, row in zip(middles, rows, strict=True):
        if row.note:
            end = max(value.high for value in row.values)
            canvas.value_label(x_of(end) + 12, middle, row.note)
    return canvas.to_svg()


def point_chart(
    theme: Theme,
    title: str,
    setup: str,
    points: list[Point],
    *,
    x_title: str,
    x_ticks: list[float],
    to_x_tick: Label,
    y_title: str,
    y_ticks: list[float],
    to_y_tick: Label,
    path: list[str],
) -> str:
    """Labelled points on a log x axis and a linear y axis.

    path names the points to join in order, for steps of the same model.
    """
    canvas = Canvas(theme, title, setup, WIDTH, 260, left=50, right=40, head=86, foot=40)
    x_of = log_scale(x_ticks[0], x_ticks[-1], canvas.left, canvas.right)
    y_of = linear_scale(y_ticks[0], y_ticks[-1], canvas.bottom, canvas.top)
    canvas.y_axis(y_ticks, to_y_tick, y_of, y_title)
    canvas.x_axis(x_ticks, to_x_tick, x_of, title=x_title)

    places = {point.name: (x_of(point.x), y_of(point.y)) for point in points}
    canvas.dotted_path([places[name] for name in path], theme.accent)
    # grey ones first, so the accent is on top when two points touch.
    for point in sorted(points, key=lambda point: point.is_accent):
        x, y = places[point.name]
        color = _mark_color(theme, point.is_accent)
        canvas.dot(x, y, color, 6.5 if point.is_accent else 5.5)
    for point in points:
        x, y = places[point.name][0] + point.dx, places[point.name][1] + point.dy
        weight = 600 if point.is_accent else 400
        canvas.text(x, y, point.name, size=13, color=theme.ink, weight=weight, anchor=point.anchor)
        canvas.text(x, y + 17, point.note, size=12.5, anchor=point.anchor, is_number=True)
    return canvas.to_svg()


def _mark_color(theme: Theme, is_accent: bool) -> str:
    return theme.accent if is_accent else theme.grey
