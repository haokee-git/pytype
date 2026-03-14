use crate::app::{App, MenuState, ResultsState, Screen, TypingState};
use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, List, ListItem, ListState, Paragraph, Sparkline},
};

pub fn render(f: &mut Frame, app: &mut App) {
    let history = &app.history;
    match &mut app.screen {
        Screen::Menu(s) => render_menu(f, s, history),
        Screen::Typing(s) => render_typing(f, s),
        Screen::Results(s) => render_results(f, s),
        Screen::_Placeholder => {}
    }
}

// ─── Menu ────────────────────────────────────────────────────────────────────

fn render_menu(
    f: &mut Frame,
    state: &mut MenuState,
    _history: &std::collections::HashSet<String>,
) {
    let area = f.area();
    let outer = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Cyan))
        .title(Line::from(vec![
            Span::styled(" ✦ ", Style::default().fg(Color::Yellow)),
            Span::styled(
                "唐诗拼音练习",
                Style::default().fg(Color::White).add_modifier(Modifier::BOLD),
            ),
            Span::styled(" ✦ ", Style::default().fg(Color::Yellow)),
        ]))
        .title_alignment(Alignment::Center);

    let inner = outer.inner(area);
    f.render_widget(outer, area);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(3), Constraint::Length(1)])
        .split(inner);

    let help = Paragraph::new(Line::from(vec![
        Span::styled(" ↑↓/jk ", Style::default().fg(Color::DarkGray)),
        Span::raw("选择  "),
        Span::styled(" Enter ", Style::default().fg(Color::DarkGray)),
        Span::raw("开始  "),
        Span::styled(" q ", Style::default().fg(Color::DarkGray)),
        Span::raw("退出"),
    ]));
    f.render_widget(help, chunks[1]);

    let list_area = chunks[0];
    let visible_height = list_area.height as usize;

    let scroll = {
        let sel = state.selected;
        let mut sc = state.scroll;
        if sel < sc { sc = sel; }
        if sel >= sc + visible_height { sc = sel + 1 - visible_height; }
        sc
    };
    state.scroll = scroll;

    let items: Vec<ListItem> = state
        .flat_list
        .iter()
        .enumerate()
        .skip(scroll)
        .take(visible_height)
        .map(|(i, (text, poem_idx))| {
            if *poem_idx == usize::MAX {
                // Category header
                ListItem::new(Line::from(vec![
                    Span::styled("▌ ", Style::default().fg(Color::Cyan)),
                    Span::styled(
                        text.as_str(),
                        Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
                    ),
                ]))
            } else {
                let completed = text.ends_with('✓');
                let is_sel = i == state.selected;
                let name_style = if completed {
                    Style::default().fg(Color::Green)
                } else if is_sel {
                    Style::default().fg(Color::White).add_modifier(Modifier::BOLD)
                } else {
                    Style::default().fg(Color::Gray)
                };
                let prefix = if is_sel {
                    Span::styled("  ▶ ", Style::default().fg(Color::Cyan))
                } else {
                    Span::raw("    ")
                };
                let display = text.trim_end_matches('✓').trim_end();
                let mut spans = vec![prefix, Span::styled(display, name_style)];
                if completed {
                    spans.push(Span::styled(
                        "  ✓",
                        Style::default().fg(Color::Green).add_modifier(Modifier::BOLD),
                    ));
                }
                ListItem::new(Line::from(spans))
            }
        })
        .collect();

    let mut list_state = ListState::default();
    if state.selected >= scroll && state.selected < scroll + visible_height {
        list_state.select(Some(state.selected - scroll));
    }
    let list = List::new(items).highlight_style(Style::default().bg(Color::DarkGray));
    f.render_stateful_widget(list, list_area, &mut list_state);
}

// ─── Typing ──────────────────────────────────────────────────────────────────

fn render_typing(f: &mut Frame, state: &TypingState) {
    let area = f.area();
    let (done, total) = state.progress();
    let cpm = state.current_cpm();
    let acc = state.accuracy();

    let header = Line::from(vec![
        Span::styled("* ", Style::default().fg(Color::Yellow)),
        Span::styled(
            &state.poem.title,
            Style::default().fg(Color::White).add_modifier(Modifier::BOLD),
        ),
        Span::raw(" - "),
        Span::styled(&state.poem.author, Style::default().fg(Color::Cyan)),
        Span::raw("  "),
        Span::styled(&state.poem.category, Style::default().fg(Color::DarkGray)),
        Span::raw("  "),
        Span::styled(
            format!("[{}/{}]", done, total),
            Style::default().fg(Color::DarkGray),
        ),
    ]);

    let stats = Line::from(vec![
        Span::styled(" CPM: ", Style::default().fg(Color::DarkGray)),
        Span::styled(
            format!("{:.0}", cpm),
            Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD),
        ),
        Span::raw("  "),
        Span::styled("准确率: ", Style::default().fg(Color::DarkGray)),
        Span::styled(
            format!("{:.1}%", acc),
            Style::default()
                .fg(if acc >= 95.0 { Color::Green } else { Color::Yellow }),
        ),
        Span::raw("  "),
        Span::styled("时间: ", Style::default().fg(Color::DarkGray)),
        Span::styled(state.format_elapsed(), Style::default().fg(Color::White)),
        Span::styled(
            "  ESC 退出  ← 退格",
            Style::default().fg(Color::DarkGray).add_modifier(Modifier::DIM),
        ),
    ]);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1), // header
            Constraint::Length(1), // stats
            Constraint::Length(1), // divider
            Constraint::Min(4),    // poem area
        ])
        .split(area);

    f.render_widget(Paragraph::new(header), chunks[0]);
    f.render_widget(Paragraph::new(stats), chunks[1]);
    let divider = "─".repeat(area.width as usize);
    f.render_widget(
        Paragraph::new(Span::styled(divider, Style::default().fg(Color::DarkGray))),
        chunks[2],
    );
    render_poem_lines(f, state, chunks[3]);
}

fn render_poem_lines(f: &mut Frame, state: &TypingState, area: Rect) {
    let n_lines = state.poem.lines.len();
    let max_visible = (area.height as usize).saturating_sub(1) / 3;
    let max_visible = max_visible.max(1);

    let cur = state.cursor_line;
    let start = if cur >= max_visible / 2 {
        (cur - max_visible / 2).min(n_lines.saturating_sub(max_visible))
    } else {
        0
    };
    let end = (start + max_visible).min(n_lines);

    for (display_row, li) in (start..end).enumerate() {
        let y_base = area.y + (display_row as u16) * 3;
        if y_base + 1 >= area.y + area.height {
            break;
        }

        let chars: Vec<char> = state.poem.lines[li].chars().collect();
        let pinyin_line = &state.pinyin[li];
        let is_current = li == state.cursor_line;

        let mut py_spans: Vec<Span> = Vec::new();
        let mut ch_spans: Vec<Span> = Vec::new();

        // 2-col indicator prefix — use ASCII only to guarantee column width on all terminals
        py_spans.push(if is_current {
            Span::styled("> ", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD))
        } else {
            Span::raw("  ")
        });
        ch_spans.push(Span::raw("  "));

        for (ci, (py, &ch)) in pinyin_line.iter().zip(chars.iter()).enumerate() {
            // Space separator between syllables
            if ci > 0 {
                py_spans.push(Span::raw(" "));
                ch_spans.push(Span::raw(" "));
            }

            // ── Pinyin letters ──────────────────────────────────────────────
            for (letter_pos, exp_ch) in py.chars().enumerate() {
                py_spans.push(letter_span(state, li, ci, letter_pos, exp_ch));
            }

            // ── Chinese character (centered under pinyin) ───────────────────
            // py is ASCII so py.len() == display width; min 2 to match CJK char width
            let py_w = py.len().max(2);
            let ch_w = 2usize; // CJK chars always 2 display cols
            // Pad py row so it matches py_w when pinyin is shorter than CJK width
            if py.len() < py_w {
                py_spans.push(Span::raw(" ".repeat(py_w - py.len())));
            }
            let left_pad = py_w.saturating_sub(ch_w) / 2;
            let right_pad = py_w.saturating_sub(ch_w + left_pad);

            let ch_sty = {
                let is_done_line = li < state.cursor_line;
                let is_cur_char = li == state.cursor_line && ci == state.cursor_char;
                let is_prev_char = li == state.cursor_line && ci < state.cursor_char;
                if is_done_line {
                    Style::default().fg(Color::Green).add_modifier(Modifier::DIM)
                } else if is_prev_char {
                    // Color by whether the syllable was fully correct
                    let all_ok = state.typed_letters[li][ci]
                        .iter()
                        .zip(py.chars())
                        .all(|(t, e)| t.map_or(false, |c| c == e));
                    if all_ok {
                        Style::default().fg(Color::Green)
                    } else {
                        Style::default().fg(Color::Red)
                    }
                } else if is_cur_char {
                    Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)
                } else {
                    Style::default().fg(Color::DarkGray)
                }
            };

            if left_pad > 0 {
                ch_spans.push(Span::raw(" ".repeat(left_pad)));
            }
            ch_spans.push(Span::styled(ch.to_string(), ch_sty));
            if right_pad > 0 {
                ch_spans.push(Span::raw(" ".repeat(right_pad)));
            }
        }

        let py_rect = Rect { x: area.x, y: y_base, width: area.width, height: 1 };
        let ch_rect = Rect { x: area.x, y: y_base + 1, width: area.width, height: 1 };
        f.render_widget(Paragraph::new(Line::from(py_spans)), py_rect);
        f.render_widget(Paragraph::new(Line::from(ch_spans)), ch_rect);
    }
}

/// Style a single pinyin letter based on typed state.
///
/// - typed & correct  → green
/// - typed & wrong    → red (shows what was actually typed)
/// - cursor position  → reversed (block cursor) — terminal cursor is also placed here
/// - future           → dim gray
fn letter_span(
    state: &TypingState,
    li: usize,
    ci: usize,
    letter_pos: usize,
    exp_ch: char,
) -> Span<'static> {
    match state.typed_letters[li][ci][letter_pos] {
        Some(typed_ch) => {
            if typed_ch == exp_ch {
                Span::styled(
                    typed_ch.to_string(),
                    Style::default().fg(Color::Green),
                )
            } else {
                // Show the correct expected char in red so user knows what to fix
                Span::styled(
                    exp_ch.to_string(),
                    Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
                )
            }
        }
        None => {
            let is_cursor = li == state.cursor_line
                && ci == state.cursor_char
                && letter_pos == state.cursor_letter;
            if is_cursor {
                // Block-cursor style: yellow background
                Span::styled(
                    exp_ch.to_string(),
                    Style::default().fg(Color::Black).bg(Color::Yellow),
                )
            } else {
                Span::styled(
                    exp_ch.to_string(),
                    Style::default().fg(Color::DarkGray),
                )
            }
        }
    }
}

// ─── Results ─────────────────────────────────────────────────────────────────

fn render_results(f: &mut Frame, state: &ResultsState) {
    let area = f.area();
    let outer = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Green))
        .title(Line::from(vec![
            Span::styled(
                " ✦ 完成！",
                Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                &state.title,
                Style::default().fg(Color::White).add_modifier(Modifier::BOLD),
            ),
            Span::raw(" · "),
            Span::styled(&state.author, Style::default().fg(Color::Cyan)),
            Span::styled(" ✦ ", Style::default().fg(Color::Yellow)),
        ]))
        .title_alignment(Alignment::Center);

    let inner = outer.inner(area);
    f.render_widget(outer, area);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(7), Constraint::Min(5), Constraint::Length(1)])
        .split(inner);

    let acc = state.accuracy();
    let acc_color = if acc >= 98.0 { Color::Green } else if acc >= 90.0 { Color::Yellow } else { Color::Red };
    let cpm_color = if state.cpm >= 100.0 { Color::Green } else if state.cpm >= 60.0 { Color::Yellow } else { Color::White };

    let stats = vec![
        Line::from(vec![
            Span::styled("  字/分钟 (CPM)    ", Style::default().fg(Color::DarkGray)),
            Span::styled(format!("{:.1}", state.cpm), Style::default().fg(cpm_color).add_modifier(Modifier::BOLD)),
        ]),
        Line::from(vec![
            Span::styled("  准确率           ", Style::default().fg(Color::DarkGray)),
            Span::styled(format!("{:.1}%", acc), Style::default().fg(acc_color).add_modifier(Modifier::BOLD)),
        ]),
        Line::from(vec![
            Span::styled("  用时             ", Style::default().fg(Color::DarkGray)),
            Span::styled(state.format_duration(), Style::default().fg(Color::White).add_modifier(Modifier::BOLD)),
        ]),
        Line::from(vec![
            Span::styled("  字数             ", Style::default().fg(Color::DarkGray)),
            Span::styled(format!("{}", state.char_count), Style::default().fg(Color::White)),
        ]),
        Line::from(vec![
            Span::styled("  错误次数         ", Style::default().fg(Color::DarkGray)),
            Span::styled(
                format!("{}", state.error_count),
                Style::default().fg(if state.error_count == 0 { Color::Green } else { Color::Yellow }),
            ),
        ]),
    ];
    f.render_widget(Paragraph::new(stats), chunks[0]);

    if !state.speed_samples.is_empty() {
        let block = Block::default()
            .borders(Borders::TOP)
            .border_style(Style::default().fg(Color::DarkGray))
            .title(Span::styled(" 速度曲线 (CPM) ", Style::default().fg(Color::DarkGray)));
        let spark_area = block.inner(chunks[1]);
        f.render_widget(block, chunks[1]);
        let sparkline = Sparkline::default()
            .data(&state.speed_samples)
            .style(Style::default().fg(Color::Cyan));
        f.render_widget(sparkline, spark_area);
    }

    f.render_widget(
        Paragraph::new(Line::from(Span::styled(
            " Enter/ESC 返回菜单",
            Style::default().fg(Color::DarkGray),
        ))),
        chunks[2],
    );
}
