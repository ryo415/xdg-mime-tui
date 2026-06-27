use ratatui::Frame;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, List, ListItem, Paragraph, Row, Table, Tabs, Wrap};

use crate::app::{App, DefaultsPane, Focus, Tab};

pub fn draw(frame: &mut Frame<'_>, app: &mut App) {
    let root = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(8),
            Constraint::Length(4),
        ])
        .split(frame.area());

    draw_tabs(frame, app, root[0]);
    match app.tab {
        Tab::Defaults => draw_defaults(frame, app, root[1]),
        Tab::Applications => draw_applications(frame, app, root[1]),
        Tab::MimeXml => draw_mime_xml(frame, app, root[1]),
    }
    draw_status(frame, app, root[2]);

    if app.mime_picker_open {
        draw_mime_picker(frame, app);
    }

    if app.focus != Focus::None {
        let cursor = if app.mime_picker_open && app.focus == Focus::MimeSearch {
            cursor_for_mime_picker(app, frame.area())
        } else {
            cursor_for_focus(app, root[1])
        };
        frame.set_cursor_position(cursor);
    }
}

fn draw_tabs(frame: &mut Frame<'_>, app: &App, area: Rect) {
    let titles = Tab::ALL
        .iter()
        .map(|tab| Line::from(tab.title()))
        .collect::<Vec<_>>();
    let selected = Tab::ALL.iter().position(|tab| *tab == app.tab).unwrap_or(0);
    let tabs = Tabs::new(titles)
        .select(selected)
        .block(Block::default().borders(Borders::ALL).title("xdg-mime-tui"))
        .style(Style::default().fg(Color::Gray))
        .highlight_style(
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        );
    frame.render_widget(tabs, area);
}

fn draw_defaults(frame: &mut Frame<'_>, app: &mut App, area: Rect) {
    let chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(40), Constraint::Percentage(60)])
        .split(area);
    let left = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Length(3),
            Constraint::Length(3),
            Constraint::Length(3),
            Constraint::Length(3),
            Constraint::Min(4),
        ])
        .split(chunks[0]);

    draw_field(
        frame,
        left[0],
        "MIME type [m]",
        &app.mime_type,
        app.focus == Focus::MimeType,
    );
    draw_field(
        frame,
        left[1],
        "File path [f, y=query]",
        &app.file_path,
        app.focus == Focus::FilePath,
    );
    draw_field(
        frame,
        left[2],
        "Manual desktop ID [a]",
        &app.manual_desktop_id,
        app.focus == Focus::ManualDesktopId,
    );
    draw_field(
        frame,
        left[3],
        "Application search [/]",
        &app.app_search,
        app.focus == Focus::AppSearch,
    );
    draw_field(
        frame,
        left[4],
        "MIME search [s]",
        &app.mime_search,
        app.focus == Focus::MimeSearch,
    );

    let help = Paragraph::new(vec![
        Line::from("Enter: set default app"),
        Line::from("s: pick existing MIME type"),
        Line::from("+: add app to MIME associations"),
        Line::from("d: query current default"),
        Line::from("r: reload desktop files"),
        Line::from("Tab: switch tab  q: quit"),
    ])
    .block(Block::default().borders(Borders::ALL).title("Keys"))
    .wrap(Wrap { trim: true });
    frame.render_widget(help, left[5]);

    draw_application_list(frame, app, chunks[1], true);
}

fn draw_applications(frame: &mut Frame<'_>, app: &mut App, area: Rect) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Min(8)])
        .split(area);
    draw_field(
        frame,
        chunks[0],
        "Application search [/]",
        &app.app_search,
        app.focus == Focus::AppSearch,
    );
    draw_application_list(frame, app, chunks[1], false);
}

fn draw_mime_xml(frame: &mut Frame<'_>, app: &App, area: Rect) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Min(6)])
        .split(area);
    draw_field(
        frame,
        chunks[0],
        "Shared MIME-info XML path [p]",
        &app.xml_path,
        app.focus == Focus::XmlPath,
    );
    let body = Paragraph::new(vec![
        Line::from("i: install with `xdg-mime install --mode user <xml>`"),
        Line::from("u: uninstall with `xdg-mime uninstall --mode user <xml>`"),
        Line::from("This screen uses existing XML files only."),
        Line::from("Icons are not installed by this app."),
    ])
    .block(Block::default().borders(Borders::ALL).title("MIME XML"))
    .wrap(Wrap { trim: true });
    frame.render_widget(body, chunks[1]);
}

fn draw_application_list(frame: &mut Frame<'_>, app: &mut App, area: Rect, show_default: bool) {
    let items = app
        .filtered_entries
        .iter()
        .filter_map(|entry_index| app.desktop_entries.get(*entry_index))
        .map(|entry| {
            let mut line = vec![
                Span::styled(
                    entry.name.clone(),
                    Style::default().fg(if entry.no_display {
                        Color::DarkGray
                    } else {
                        Color::White
                    }),
                ),
                Span::raw("  "),
                Span::styled(entry.id.clone(), Style::default().fg(Color::Yellow)),
            ];
            if entry.no_display {
                line.push(Span::styled(
                    "  NoDisplay",
                    Style::default().fg(Color::DarkGray),
                ));
            }
            ListItem::new(Line::from(line))
        })
        .collect::<Vec<_>>();

    let title = if show_default {
        format!(
            "{} Applications for {}  current: {}",
            pane_marker(
                app.defaults_pane == DefaultsPane::Applications && app.tab == Tab::Defaults
            ),
            empty_dash(&app.mime_type),
            empty_dash(&app.current_default)
        )
    } else {
        format!("Applications ({})", app.filtered_entries.len())
    };
    let list = List::new(items)
        .block(Block::default().borders(Borders::ALL).title(title))
        .highlight_style(
            Style::default()
                .bg(Color::DarkGray)
                .add_modifier(Modifier::BOLD),
        )
        .highlight_symbol("> ");
    frame.render_stateful_widget(list, area, &mut app.app_list_state);

    if app.filtered_entries.is_empty() {
        let paragraph = Paragraph::new("No matching desktop entries")
            .style(Style::default().fg(Color::DarkGray));
        frame.render_widget(Clear, area);
        frame.render_widget(
            paragraph.block(Block::default().borders(Borders::ALL).title("Applications")),
            area,
        );
    }
}

fn draw_mime_list(frame: &mut Frame<'_>, app: &mut App, area: Rect) {
    let items = app
        .filtered_mime_associations
        .iter()
        .filter_map(|association_index| app.mime_associations.get(*association_index))
        .map(|association| {
            let default = association
                .default_apps
                .first()
                .map(String::as_str)
                .unwrap_or("-");
            ListItem::new(Line::from(vec![
                Span::styled(
                    association.mime_type.clone(),
                    Style::default().fg(Color::White),
                ),
                Span::raw("  "),
                Span::styled(default.to_string(), Style::default().fg(Color::Yellow)),
            ]))
        })
        .collect::<Vec<_>>();

    let title = format!(
        "{} Existing MIME types ({})",
        pane_marker(app.defaults_pane == DefaultsPane::MimeTypes),
        app.filtered_mime_associations.len()
    );
    let list = List::new(items)
        .block(Block::default().borders(Borders::ALL).title(title))
        .highlight_style(
            Style::default()
                .bg(Color::DarkGray)
                .add_modifier(Modifier::BOLD),
        )
        .highlight_symbol("> ");
    frame.render_stateful_widget(list, area, &mut app.mime_list_state);

    if app.filtered_mime_associations.is_empty() {
        let paragraph = Paragraph::new("No MIME types found in mimeapps.list")
            .style(Style::default().fg(Color::DarkGray));
        frame.render_widget(Clear, area);
        frame.render_widget(
            paragraph.block(
                Block::default()
                    .borders(Borders::ALL)
                    .title("Existing MIME types"),
            ),
            area,
        );
    }
}

fn draw_mime_picker(frame: &mut Frame<'_>, app: &mut App) {
    let area = centered_rect(72, 70, frame.area());
    frame.render_widget(Clear, area);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(8),
            Constraint::Length(2),
        ])
        .split(area);

    draw_field(
        frame,
        chunks[0],
        "MIME search",
        &app.mime_search,
        app.focus == Focus::MimeSearch,
    );
    draw_mime_list(frame, app, chunks[1]);

    let help = Paragraph::new("Enter: select  Up/Down: move  Esc: close")
        .style(Style::default().fg(Color::DarkGray));
    frame.render_widget(help, chunks[2]);
}

fn draw_status(frame: &mut Frame<'_>, app: &App, area: Rect) {
    let selected = app
        .selected_entry()
        .map(|entry| {
            let mime_preview = if entry.mime_types.is_empty() {
                "no MIME types".to_string()
            } else {
                entry
                    .mime_types
                    .iter()
                    .take(5)
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            vec![
                entry.id.clone(),
                entry.path.display().to_string(),
                mime_preview,
            ]
        })
        .unwrap_or_else(|| vec!["-".to_string(), "-".to_string(), "-".to_string()]);

    let rows = [
        Row::new(["Status".to_string(), app.status.clone()]),
        Row::new(["Selected".to_string(), selected[0].clone()]),
        Row::new([
            "Path/MIME".to_string(),
            format!("{} | {}", selected[1], selected[2]),
        ]),
    ];
    let table = Table::new(rows, [Constraint::Length(10), Constraint::Min(10)])
        .block(Block::default().borders(Borders::ALL).title("Status"));
    frame.render_widget(table, area);
}

fn draw_field(frame: &mut Frame<'_>, area: Rect, title: &str, value: &str, focused: bool) {
    let style = if focused {
        Style::default().fg(Color::Cyan)
    } else {
        Style::default()
    };
    let field = Paragraph::new(value.to_string())
        .style(style)
        .block(Block::default().borders(Borders::ALL).title(title));
    frame.render_widget(field, area);
}

fn cursor_for_focus(app: &App, area: Rect) -> (u16, u16) {
    let (x, y, value_len) = match app.tab {
        Tab::Defaults => {
            let chunks = Layout::default()
                .direction(Direction::Horizontal)
                .constraints([Constraint::Percentage(40), Constraint::Percentage(60)])
                .split(area);
            let left = Layout::default()
                .direction(Direction::Vertical)
                .constraints([
                    Constraint::Length(3),
                    Constraint::Length(3),
                    Constraint::Length(3),
                    Constraint::Length(3),
                    Constraint::Length(3),
                    Constraint::Min(4),
                ])
                .split(chunks[0]);
            match app.focus {
                Focus::MimeType => (left[0].x, left[0].y, app.mime_type.len()),
                Focus::FilePath => (left[1].x, left[1].y, app.file_path.len()),
                Focus::ManualDesktopId => (left[2].x, left[2].y, app.manual_desktop_id.len()),
                Focus::AppSearch => (left[3].x, left[3].y, app.app_search.len()),
                Focus::MimeSearch => (left[4].x, left[4].y, app.mime_search.len()),
                _ => (area.x, area.y, 0),
            }
        }
        Tab::Applications => {
            let chunks = Layout::default()
                .direction(Direction::Vertical)
                .constraints([Constraint::Length(3), Constraint::Min(8)])
                .split(area);
            (chunks[0].x, chunks[0].y, app.app_search.len())
        }
        Tab::MimeXml => {
            let chunks = Layout::default()
                .direction(Direction::Vertical)
                .constraints([Constraint::Length(3), Constraint::Min(6)])
                .split(area);
            (chunks[0].x, chunks[0].y, app.xml_path.len())
        }
    };
    (x + value_len as u16 + 1, y + 1)
}

fn cursor_for_mime_picker(app: &App, area: Rect) -> (u16, u16) {
    let picker = centered_rect(72, 70, area);
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(8),
            Constraint::Length(2),
        ])
        .split(picker);
    (
        chunks[0].x + app.mime_search.len() as u16 + 1,
        chunks[0].y + 1,
    )
}

fn empty_dash(value: &str) -> &str {
    if value.trim().is_empty() { "-" } else { value }
}

fn pane_marker(active: bool) -> &'static str {
    if active { "*" } else { " " }
}

fn centered_rect(percent_x: u16, percent_y: u16, area: Rect) -> Rect {
    let vertical = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(area);

    let horizontal = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(vertical[1]);

    horizontal[1]
}
