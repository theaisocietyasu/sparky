//! Draws the console: status bar, unit list, log pane, command line, help.

use ratatui::Frame;
use ratatui::layout::{Alignment, Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Clear, List, ListItem, ListState, Paragraph};

use crate::app::{App, UnitState};
use crate::core::types::{Focus, Group, LogLine, Mode, Probe, Status, Stream};

const ACCENT: Color = Color::Cyan;
const DIM: Color = Color::DarkGray;
/// Columns a unit's id and port share in the list.
const UNIT_WIDTH: usize = 24;

/// Renders one frame.
pub fn draw(frame: &mut Frame, app: &mut App) {
    let [bar, body, bottom] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(3),
        Constraint::Length(1),
    ])
    .areas(frame.area());
    let [side, right] =
        Layout::horizontal([Constraint::Length(34), Constraint::Min(20)]).areas(body);

    draw_status_bar(frame, app, bar);
    draw_units(frame, app, side);
    draw_logs(frame, app, right);
    draw_bottom_line(frame, app, bottom);
    if app.help {
        draw_help(frame, frame.area());
    }
}

fn probe_light(name: &str, probe: &Probe) -> Span<'static> {
    let (glyph, color) = match probe {
        Probe::Unknown => ("·", DIM),
        Probe::Up => ("●", Color::Green),
        Probe::Degraded(_) => ("◐", Color::Yellow),
        Probe::Down => ("○", Color::Red),
    };
    Span::styled(format!(" {glyph} {name}"), Style::default().fg(color))
}

fn draw_status_bar(frame: &mut Frame, app: &App, area: Rect) {
    let mode_label = match app.mode {
        Mode::Normal => " NORMAL ",
        Mode::Command => " COMMAND ",
        Mode::Search => " SEARCH ",
    };
    let mut spans = vec![
        Span::styled(
            " sparky ",
            Style::default().fg(Color::Black).bg(ACCENT).bold(),
        ),
        Span::styled(
            mode_label,
            Style::default().fg(Color::Black).bg(Color::White),
        ),
        probe_light("engine", &app.health.engine),
        probe_light("model", &app.health.model),
        probe_light("phoenix", &app.health.phoenix),
    ];
    if let Probe::Degraded(reason) = &app.health.engine {
        spans.push(Span::styled(
            format!("  {reason}"),
            Style::default().fg(Color::Yellow),
        ));
    }
    if let Some(notice) = &app.notice {
        spans.push(Span::styled(
            format!("  {notice}"),
            Style::default().fg(Color::Magenta),
        ));
    }
    frame.render_widget(Line::from(spans), area);
}

fn status_style(status: &Status) -> Style {
    match status {
        Status::Stopped => Style::default().fg(DIM),
        Status::Starting => Style::default().fg(Color::Yellow),
        Status::Running => Style::default().fg(Color::Green),
        Status::Exited(0) => Style::default().fg(Color::Blue),
        Status::Exited(_) | Status::Failed(_) => Style::default().fg(Color::Red),
    }
}

fn draw_units(frame: &mut Frame, app: &App, area: Rect) {
    let mut items: Vec<ListItem> = Vec::new();
    let mut selected_row = 0;
    for group in Group::ALL {
        let members: Vec<(usize, &UnitState)> = app
            .units
            .iter()
            .enumerate()
            .filter(|(_, state)| state.unit.group == group)
            .collect();
        if members.is_empty() {
            continue;
        }
        items.push(ListItem::new(Line::from(Span::styled(
            format!(" {}", group.title()),
            Style::default().fg(DIM).add_modifier(Modifier::BOLD),
        ))));
        for (index, state) in members {
            if index == app.selected {
                selected_row = items.len();
            }
            items.push(unit_row(state));
        }
    }
    let focused = app.focus == Focus::Units;
    let list = List::new(items)
        .block(pane(" units ", focused))
        .highlight_style(
            Style::default()
                .bg(Color::Rgb(40, 44, 52))
                .add_modifier(Modifier::BOLD),
        );
    let mut state = ListState::default().with_selected(Some(selected_row));
    frame.render_stateful_widget(list, area, &mut state);
}

/// One unit in the list: its light, its id, and the port it serves on.
fn unit_row(state: &UnitState) -> ListItem<'static> {
    let port = port_label(state.unit.url.as_deref());
    let name_width = UNIT_WIDTH.saturating_sub(port.len());
    ListItem::new(Line::from(vec![
        Span::styled(
            format!("  {} ", state.status.glyph()),
            status_style(&state.status),
        ),
        Span::raw(format!(
            "{:<name_width$}",
            truncate(&state.unit.id, name_width)
        )),
        Span::styled(port, Style::default().fg(DIM)),
    ]))
}

/// The port a unit's url ends in, written :8080, or nothing when it names none.
fn port_label(url: Option<&str>) -> String {
    url.and_then(|url| url.rsplit(':').next())
        .filter(|port| port.chars().all(|character| character.is_ascii_digit()))
        .map_or_default(|port| format!(":{port}"))
}

fn draw_logs(frame: &mut Frame, app: &mut App, area: Rect) {
    let focused = app.focus == Focus::Logs;
    let rows = usize::from(area.height.saturating_sub(2)).max(1);
    app.log_rows = rows;
    let search = app.search.to_lowercase();
    let hit = app.search_hit;
    let state = app.current();
    let title = logs_title(state);
    let last_top = state.logs.len().saturating_sub(rows);
    let top = if state.follow {
        last_top
    } else {
        state.scroll.min(last_top)
    };
    let lines: Vec<Line> = state
        .logs
        .lines()
        .enumerate()
        .skip(top)
        .take(rows)
        .map(|(index, line)| log_row(line, &search, hit == Some(index)))
        .collect();
    let block = pane(&title, focused).title_bottom(
        Line::from(Span::styled(
            format!(" {} ", state.unit.hint),
            Style::default().fg(DIM),
        ))
        .right_aligned(),
    );
    let body = if state.logs.is_empty() {
        Paragraph::new(Line::from(Span::styled(
            "  nothing captured yet — press enter to start",
            Style::default().fg(DIM),
        )))
    } else {
        Paragraph::new(lines)
    };
    frame.render_widget(body.block(block), area);
}

/// The title of the log pane, such as " engine · running · 42s · 318 lines · follow ".
fn logs_title(state: &UnitState) -> String {
    let elapsed = state
        .started_at
        .filter(|_| state.status.is_active())
        .map_or_default(|started_at| format!(" · {}s", started_at.elapsed().as_secs()));
    let follow = if state.follow { " · follow" } else { "" };
    format!(
        " {} · {}{elapsed} · {} lines{follow} ",
        state.unit.id,
        state.status.label(),
        state.logs.len(),
    )
}

/// One log line: when it came in, then its text, colored by stream or by the search.
fn log_row<'a>(line: &'a LogLine, search: &str, is_hit: bool) -> Line<'a> {
    let mut style = match line.stream {
        Stream::Out => Style::default(),
        Stream::Err => Style::default().fg(Color::Gray),
        Stream::Meta => Style::default().fg(ACCENT).italic(),
    };
    if !search.is_empty() && line.text.to_lowercase().contains(search) {
        style = style.fg(Color::Yellow);
        if is_hit {
            style = style.add_modifier(Modifier::BOLD | Modifier::REVERSED);
        }
    }
    let time = line.at.format("%H:%M:%S ").to_string();
    Line::from(vec![
        Span::styled(time, Style::default().fg(DIM)),
        Span::styled(line.text.as_str(), style),
    ])
}

fn draw_bottom_line(frame: &mut Frame, app: &App, area: Rect) {
    let line = match app.mode {
        Mode::Command => Line::from(vec![
            Span::styled(":", Style::default().fg(ACCENT)),
            Span::raw(app.input.clone()),
            Span::styled("█", Style::default().fg(ACCENT)),
        ]),
        Mode::Search => Line::from(vec![
            Span::styled("/", Style::default().fg(Color::Yellow)),
            Span::raw(app.input.clone()),
            Span::styled("█", Style::default().fg(Color::Yellow)),
        ]),
        Mode::Normal => {
            let mut spans: Vec<Span> = Vec::new();
            for (key, what) in [
                ("j/k", "move"),
                ("⏎", "start/stop"),
                ("r", "restart"),
                ("l/h", "logs/units"),
                ("/", "search"),
                (":", "command"),
                ("o", "open url"),
                ("?", "help"),
                ("q", "quit"),
            ] {
                spans.extend(hint(key, what));
            }
            spans.push(Span::styled(
                format!(
                    "   engine {} · phoenix {}",
                    app.engine_url(),
                    app.phoenix_url()
                ),
                Style::default().fg(DIM),
            ));
            Line::from(spans)
        }
    };
    frame.render_widget(Paragraph::new(line), area);
}

fn hint(key: &str, what: &str) -> [Span<'static>; 2] {
    [
        Span::styled(format!(" {key}"), Style::default().fg(ACCENT).bold()),
        Span::styled(format!(" {what}"), Style::default().fg(DIM)),
    ]
}

fn draw_help(frame: &mut Frame, area: Rect) {
    let text = [
        ("j / k, ↑ / ↓", "move selection, scroll logs"),
        ("gg / G", "top / bottom (G on logs resumes following)"),
        ("ctrl-d / ctrl-u", "half page in logs"),
        ("enter / s", "start or stop the selected unit"),
        ("x / r", "stop / restart the selected unit"),
        ("h / l, tab", "focus units / logs"),
        ("/ then n / N", "search the selected unit's logs"),
        ("C", "clear the selected unit's logs"),
        ("o", "open the unit's URL in a browser"),
        (
            ":start x  :stop x  :restart x",
            "by unit id, e.g. :start engine",
        ),
        (
            ":<recipe> [args]",
            "run any just recipe as a task, e.g. :eval run",
        ),
        (":q", "quit; host processes are stopped, containers stay up"),
    ];
    let mut lines = vec![
        Line::from(Span::styled("keys", Style::default().fg(ACCENT).bold())),
        Line::default(),
    ];
    for (keys, what) in text {
        lines.push(Line::from(vec![
            Span::styled(format!("  {keys:<32}"), Style::default().fg(Color::Yellow)),
            Span::raw(what),
        ]));
    }
    lines.push(Line::default());
    lines.push(Line::from(Span::styled(
        "any key closes this",
        Style::default().fg(DIM),
    )));
    let width = 96.min(area.width.saturating_sub(4));
    let height = u16::try_from(lines.len() + 2)
        .unwrap_or(u16::MAX)
        .min(area.height.saturating_sub(2));
    let popup = Rect {
        x: area.x + (area.width.saturating_sub(width)) / 2,
        y: area.y + (area.height.saturating_sub(height)) / 2,
        width,
        height,
    };
    frame.render_widget(Clear, popup);
    frame.render_widget(
        Paragraph::new(lines)
            .block(pane(" help ", true))
            .alignment(Alignment::Left),
        popup,
    );
}

fn pane(title: &str, focused: bool) -> Block<'static> {
    let border = if focused {
        Style::default().fg(ACCENT)
    } else {
        Style::default().fg(DIM)
    };
    Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(border)
        .title(Span::styled(
            title.to_owned(),
            Style::default().fg(Color::White).bold(),
        ))
}

fn truncate(text: &str, width: usize) -> String {
    if text.chars().count() <= width {
        return text.to_owned();
    }
    let mut cut: String = text.chars().take(width.saturating_sub(1)).collect();
    cut.push('…');
    cut
}
