use crate::app::{ActiveTab, App, InputMode};
use ratatui::{
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{
        Block, Borders, Cell, Clear, List, ListItem, ListState, Padding, Paragraph, Row,
        Tabs, Wrap,
    },
    Frame,
};

fn format_bytes(bytes: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = 1024 * KB;
    const GB: u64 = 1024 * MB;
    const TB: u64 = 1024 * GB;

    if bytes >= TB {
        format!("{:.2} TB", bytes as f64 / TB as f64)
    } else if bytes >= GB {
        format!("{:.2} GB", bytes as f64 / GB as f64)
    } else if bytes >= MB {
        format!("{:.2} MB", bytes as f64 / MB as f64)
    } else if bytes >= KB {
        format!("{:.2} KB", bytes as f64 / KB as f64)
    } else {
        format!("{} B", bytes)
    }
}

fn delay_color(delay: u64) -> Color {
    if delay == 0 {
        Color::DarkGray
    } else if delay < 200 {
        Color::Green
    } else if delay < 500 {
        Color::Yellow
    } else if delay < 1000 {
        Color::Magenta
    } else {
        Color::Red
    }
}

pub fn draw(f: &mut Frame, app: &App) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(5),
            Constraint::Length(3),
        ])
        .split(f.size());

    draw_header(f, app, chunks[0]);
    draw_content(f, app, chunks[1]);
    draw_footer(f, app, chunks[2]);

    if app.show_help {
        let area = f.size();
        let popup = centered_rect(60, 50, area);
        f.render_widget(Clear, popup);
        draw_help_popup(f, app, popup);
    }

    if app.input_mode == InputMode::Filter || app.input_mode == InputMode::Search {
        let area = f.size();
        let popup = centered_rect(50, 10, area);
        f.render_widget(Clear, popup);
        draw_filter_input(f, app, popup);
    }
}

fn centered_rect(percent_x: u16, percent_y: u16, r: Rect) -> Rect {
    let popup_layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(r);

    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(popup_layout[1])[1]
}

fn draw_header(f: &mut Frame, app: &App, area: Rect) {
    let mode = app.mode();
    let runtime = app
        .version
        .as_ref()
        .map(|v| {
            if v.meta.unwrap_or(false) {
                format!("mihomo {}", v.version)
            } else {
                format!("clash {}", v.version)
            }
        })
        .unwrap_or_else(|| "controller".to_string());

    let title = if let Some(group) = app.current_group_name() {
        if let Some(node) = &app.current_node_name() {
            let resolved = app.current_resolved_node_name();
            if resolved.as_deref().is_some_and(|resolved| resolved != node) {
                format!(
                    " Clash TUI | {} | {} | {} -> {} -> {}",
                    runtime,
                    mode,
                    group,
                    node,
                    resolved.unwrap()
                )
            } else {
                format!(" Clash TUI | {} | {} | {} -> {}", runtime, mode, group, node)
            }
        } else {
            format!(" Clash TUI | {} | {} | {}", runtime, mode, group)
        }
    } else {
        format!(" Clash TUI | {} | {}", runtime, mode)
    };

    let block = Block::default()
        .title(title)
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Cyan));

    let titles = vec![
        Line::from(Span::styled(
            " Proxies ",
            Style::default().fg(if app.active_tab == ActiveTab::Proxies {
                Color::Green
            } else {
                Color::Gray
            }),
        )),
        Line::from(Span::styled(
            " Connections ",
            Style::default().fg(if app.active_tab == ActiveTab::Connections {
                Color::Green
            } else {
                Color::Gray
            }),
        )),
        Line::from(Span::styled(
            " Rules ",
            Style::default().fg(if app.active_tab == ActiveTab::Rules {
                Color::Green
            } else {
                Color::Gray
            }),
        )),
        Line::from(Span::styled(
            " Subscriptions ",
            Style::default().fg(if app.active_tab == ActiveTab::Subscriptions {
                Color::Green
            } else {
                Color::Gray
            }),
        )),
        Line::from(Span::styled(
            " Logs ",
            Style::default().fg(if app.active_tab == ActiveTab::Logs {
                Color::Green
            } else {
                Color::Gray
            }),
        )),
    ];

    let selected = match app.active_tab {
        ActiveTab::Proxies => 0,
        ActiveTab::Connections => 1,
        ActiveTab::Rules => 2,
        ActiveTab::Subscriptions => 3,
        ActiveTab::Logs => 4,
    };

    let tabs = Tabs::new(titles)
        .block(block)
        .select(selected)
        .highlight_style(Style::default().add_modifier(Modifier::BOLD));

    f.render_widget(tabs, area);
}

fn draw_content(f: &mut Frame, app: &App, area: Rect) {
    match app.active_tab {
        ActiveTab::Proxies => draw_proxies_tab(f, app, area),
        ActiveTab::Connections => draw_connections_tab(f, app, area),
        ActiveTab::Rules => draw_rules_tab(f, app, area),
        ActiveTab::Subscriptions => draw_subscriptions_tab(f, app, area),
        ActiveTab::Logs => draw_logs_placeholder(f, app, area),
    }
}

fn draw_proxies_tab(f: &mut Frame, app: &App, area: Rect) {
    let chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(30), Constraint::Percentage(70)])
        .split(area);

    draw_group_list(f, app, chunks[0]);
    draw_node_list(f, app, chunks[1]);
}

fn draw_group_list(f: &mut Frame, app: &App, area: Rect) {
    let block = Block::default()
        .title(format!(" Groups ({}) ", app.groups.len()))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Blue));

    let items: Vec<ListItem> = app
        .groups
        .iter()
        .enumerate()
        .map(|(i, group)| {
            let style = if i == app.selected_group {
                Style::default()
                    .fg(Color::Green)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default()
            };

            let total_node_count = app
                .proxies
                .get(group)
                .and_then(|p| p.all.as_ref())
                .map(|a| a.len())
                .unwrap_or(0);
            let node_count = app.visible_node_count_for_group(group);

            let now = app
                .proxies
                .get(group)
                .and_then(|p| p.now.as_deref())
                .unwrap_or("");
            let resolved = app.resolved_group_selection(group);
            let selection = if resolved.as_deref().is_some_and(|node| node != now) {
                format!("{} -> {}", now, resolved.unwrap())
            } else {
                now.to_string()
            };

            let spans = vec![
                Span::styled(format!(" {:<20} ", group), style),
                Span::styled(
                    format!("{} / {} nodes", node_count, total_node_count),
                    Style::default().fg(Color::DarkGray),
                ),
                Span::raw("\n"),
                Span::styled(
                    format!("   └─ {}", selection),
                    Style::default().fg(Color::Yellow),
                ),
            ];

            ListItem::new(Line::from(spans))
        })
        .collect();

    let list = List::new(items).block(block);
    let mut state = ListState::default();
    state.select(Some(app.selected_group));
    f.render_stateful_widget(list, area, &mut state);
}

fn draw_node_list(f: &mut Frame, app: &App, area: Rect) {
    let group_name = app.current_group_name().unwrap_or("");
    let filter_info = if app.filter_text.is_empty() {
        String::new()
    } else {
        format!(" [filter: {}]", app.filter_text)
    };
    let hidden_info = if app.show_info_nodes {
        " [info nodes shown]"
    } else {
        " [info nodes hidden]"
    };

    let block = Block::default()
        .title(format!(" Nodes - {}{}{} ", group_name, filter_info, hidden_info))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Green));

    let nodes = app.visible_nodes();

    let header_cells: Vec<Cell> = [
        Cell::from(" # "),
        Cell::from(" STATUS "),
        Cell::from(" NODE NAME "),
        Cell::from(" DELAY "),
    ]
    .into_iter()
    .map(|c| c.style(Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)))
    .collect();

    let header = Row::new(header_cells).height(1);

    let rows: Vec<Row> = nodes
        .iter()
        .enumerate()
        .map(|(i, (idx, name, is_current))| {
            let status_style = if *is_current {
                Style::default()
                    .fg(Color::Green)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::DarkGray)
            };

            let delay = app.delay_results.get(name).copied().unwrap_or(0);
            let delay_color = delay_color(delay);
            let delay_str = if delay > 0 {
                format!("{}ms", delay)
            } else {
                "-".to_string()
            };

            let name_style = if *is_current {
                Style::default()
                    .fg(Color::Green)
                    .add_modifier(Modifier::BOLD)
            } else if app.is_info_node(name) {
                Style::default().fg(Color::DarkGray)
            } else if i == app.selected_node {
                Style::default().fg(Color::White).add_modifier(Modifier::BOLD)
            } else {
                Style::default()
            };

            Row::new(vec![
                Cell::from(format!(" {} ", idx + 1)),
                Cell::from(if *is_current { "●" } else { "○" }).style(status_style),
                Cell::from(format!(" {} ", name)).style(name_style),
                Cell::from(format!(" {} ", delay_str)).style(Style::default().fg(delay_color)),
            ])
        })
        .collect();

    let widths = [
        Constraint::Length(5),
        Constraint::Length(8),
        Constraint::Min(20),
        Constraint::Length(10),
    ];

    let table = ratatui::widgets::Table::new(rows)
        .widths(&widths)
        .header(header)
        .block(block)
        .highlight_style(Style::default().bg(Color::DarkGray))
        .highlight_symbol("▸ ");

    let mut state = ratatui::widgets::TableState::default();
    state.select(Some(app.selected_node));
    f.render_stateful_widget(table, area, &mut state);
}

fn draw_connections_tab(f: &mut Frame, app: &App, area: Rect) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Min(3)])
        .split(area);

    let traffic_info = format!(
        " Upload: {} | Download: {} | Active: {} ",
        format_bytes(app.upload_total),
        format_bytes(app.download_total),
        app.connections.len()
    );

    let traffic_block = Paragraph::new(traffic_info)
        .style(Style::default().fg(Color::Cyan))
        .alignment(Alignment::Center);
    f.render_widget(traffic_block, chunks[0]);

    let header_cells: Vec<Cell> = [
        Cell::from(" ID "),
        Cell::from(" HOST "),
        Cell::from(" NETWORK "),
        Cell::from(" CHAIN "),
        Cell::from(" UPLOAD "),
        Cell::from(" DOWNLOAD "),
    ]
    .into_iter()
    .map(|c| c.style(Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)))
    .collect();

    let header = Row::new(header_cells).height(1);

    let rows: Vec<Row> = app
        .connections
        .iter()
        .map(|conn| {
            let host = conn
                .metadata
                .host
                .as_deref()
                .or_else(|| conn.metadata.destination_ip.as_deref())
                .unwrap_or("?")
                .to_string();

            let network = conn
                .metadata
                .network
                .as_deref()
                .unwrap_or("?")
                .to_string();

            let chain = conn.chains.join(" → ");

            Row::new(vec![
                Cell::from(format!(" {} ", &conn.id)),
                Cell::from(format!(" {} ", host)),
                Cell::from(format!(" {} ", network)),
                Cell::from(format!(" {} ", chain)),
                Cell::from(format!(" {} ", format_bytes(conn.upload))),
                Cell::from(format!(" {} ", format_bytes(conn.download))),
            ])
        })
        .collect();

    let widths = [
        Constraint::Length(10),
        Constraint::Percentage(22),
        Constraint::Length(12),
        Constraint::Percentage(24),
        Constraint::Length(12),
        Constraint::Length(12),
    ];

    let table = ratatui::widgets::Table::new(rows)
        .widths(&widths)
        .header(header)
        .block(
            Block::default()
                .title(format!(" Connections ({}) ", app.connections.len()))
                .borders(Borders::ALL)
                .border_style(Style::default().fg(Color::Magenta)),
        )
        .highlight_style(Style::default().bg(Color::DarkGray));

    let mut state = ratatui::widgets::TableState::default();
    state.select(Some(app.scroll_offset));
    f.render_stateful_widget(table, chunks[1], &mut state);
}

fn draw_rules_tab(f: &mut Frame, app: &App, area: Rect) {
    let header_cells: Vec<Cell> = [
        Cell::from(" # "),
        Cell::from(" TYPE "),
        Cell::from(" PAYLOAD "),
        Cell::from(" PROXY "),
    ]
    .into_iter()
    .map(|c| c.style(Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)))
    .collect();

    let header = Row::new(header_cells).height(1);

    let rows: Vec<Row> = app
        .rules
        .iter()
        .enumerate()
        .map(|(i, rule)| {
            Row::new(vec![
                Cell::from(format!(" {} ", i + 1)),
                Cell::from(format!(" {} ", rule.rule_type)),
                Cell::from(format!(" {} ", rule.payload)),
                Cell::from(format!(" {} ", rule.proxy)),
            ])
        })
        .collect();

    let widths = [
        Constraint::Length(6),
        Constraint::Length(16),
        Constraint::Percentage(55),
        Constraint::Percentage(25),
    ];

    let table = ratatui::widgets::Table::new(rows)
        .widths(&widths)
        .header(header)
        .block(
            Block::default()
                .title(format!(" Rules ({}) ", app.rules.len()))
                .borders(Borders::ALL)
                .border_style(Style::default().fg(Color::Yellow)),
        )
        .highlight_style(Style::default().bg(Color::DarkGray));

    let mut state = ratatui::widgets::TableState::default();
    if !app.rules.is_empty() {
        state.select(Some(app.scroll_offset.min(app.rules.len() - 1)));
    }
    f.render_stateful_widget(table, area, &mut state);
}

fn draw_subscriptions_tab(f: &mut Frame, app: &App, area: Rect) {
    let switching = if app.switching_subscription {
        " | switching..."
    } else {
        ""
    };
    let block = Block::default()
        .title(format!(
            " Subscriptions ({}){} | {} ",
            app.subscriptions.len(),
            switching,
            crate::subscriptions::display_path(&crate::subscriptions::subscriptions_path())
        ))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Cyan));

    let items: Vec<ListItem> = app
        .subscriptions
        .iter()
        .enumerate()
        .map(|(i, subscription)| {
            let style = if i == app.selected_subscription {
                Style::default()
                    .fg(Color::Green)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default()
            };

            let cached = crate::subscriptions::profile_path(subscription);
            let cached_status = if cached.exists() { "cached" } else { "not cached" };
            let spans = vec![
                Span::styled(format!(" {}", subscription.name), style),
                Span::styled(
                    format!("  {}", cached_status),
                    Style::default().fg(Color::DarkGray),
                ),
                Span::raw("\n"),
                Span::styled(
                    format!("   {}", redact_subscription_url(&subscription.url)),
                    Style::default().fg(Color::DarkGray),
                ),
            ];

            ListItem::new(Line::from(spans))
        })
        .collect();

    let empty = if app.subscriptions.is_empty() {
        vec![ListItem::new(Line::from(vec![
            Span::raw(" Add subscriptions to "),
            Span::styled(
                crate::subscriptions::display_path(&crate::subscriptions::subscriptions_path()),
                Style::default().fg(Color::Yellow),
            ),
        ]))]
    } else {
        items
    };

    let list = List::new(empty).block(block);
    let mut state = ListState::default();
    if !app.subscriptions.is_empty() {
        state.select(Some(app.selected_subscription));
    }
    f.render_stateful_widget(list, area, &mut state);
}

fn redact_subscription_url(url: &str) -> String {
    if let Some((prefix, _)) = url.split_once("token=") {
        format!("{}token=***", prefix)
    } else {
        url.to_string()
    }
}

fn draw_logs_placeholder(f: &mut Frame, _app: &App, area: Rect) {
    let block = Block::default()
        .title(" Logs ")
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Red));

    let text = vec![
        Line::from("Logs will be available in a future update."),
        Line::from(""),
        Line::from("For now, check mihomo logs directly."),
    ];

    let paragraph = Paragraph::new(text)
        .block(block)
        .wrap(Wrap { trim: true });

    f.render_widget(paragraph, area);
}

fn draw_footer(f: &mut Frame, app: &App, area: Rect) {
    let text = match app.input_mode {
        InputMode::Normal => {
            if app.testing {
                " Testing nodes... Please wait | q: Quit | h: Help ".to_string()
            } else if app.switching_subscription {
                format!(
                    " {} | subscription switch running in background | q: Quit ",
                    app.status_message
                )
            } else {
                format!(
                    " {} | Tab: Tabs | j/k: Select | Enter: Apply | r: Refresh | t/T: Test | i: Info nodes | ?: Help | q: Quit ",
                    app.status_message
                )
            }
        }
        InputMode::Filter | InputMode::Search => {
            " Type to filter | Enter: Confirm | Esc: Cancel ".to_string()
        }
    };

    let footer = Paragraph::new(text)
        .style(Style::default().fg(Color::White))
        .alignment(Alignment::Center);

    f.render_widget(footer, area);
}

fn draw_help_popup(f: &mut Frame, _app: &App, area: Rect) {
    let block = Block::default()
        .title(" Help ")
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Cyan))
        .padding(Padding::new(1, 1, 1, 1));

    let help_text = vec![
        Line::from(Span::styled(
            "Navigation",
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from("  Tab / Shift-Tab    Switch between tabs"),
        Line::from("  h/l or ←/→        Switch between groups"),
        Line::from("  ↑ / ↓             Navigate nodes/connections"),
        Line::from("  Page Up/Down       Scroll through list"),
        Line::from(""),
        Line::from(Span::styled(
            "Actions",
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from("  Enter              Switch to selected node"),
        Line::from("  Enter              Apply selected subscription"),
        Line::from("  t                  Test delay for all nodes"),
        Line::from("  T                  Test delay for selected node"),
        Line::from("  f                  Filter nodes by name"),
        Line::from("  i                  Toggle subscription info nodes"),
        Line::from("  r                  Refresh proxy list"),
        Line::from("  d                  Disconnect selected connection"),
        Line::from("  D                  Disconnect all connections"),
        Line::from(""),
        Line::from(Span::styled(
            "Mode",
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from("  1/2/3              Switch mode (Rule/Global/Direct)"),
        Line::from(""),
        Line::from(Span::styled(
            "General",
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from("  ?                  Toggle this help"),
        Line::from("  Esc                Cancel / Close"),
        Line::from("  q / Ctrl-C         Quit"),
    ];

    let paragraph = Paragraph::new(help_text).block(block).wrap(Wrap { trim: true });

    f.render_widget(paragraph, area);
}

fn draw_filter_input(f: &mut Frame, app: &App, area: Rect) {
    let block = Block::default()
        .title(" Filter ")
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Cyan));

    let input = Paragraph::new(format!("> {}", app.filter_text))
        .block(block)
        .style(Style::default().fg(Color::White));

    f.render_widget(input, area);
}
