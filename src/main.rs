mod app;
mod client;
mod subscriptions;
mod ui;

use app::{ActiveTab, App, InputMode};
use client::MihomoClient;
use crossterm::{
    event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEventKind},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{backend::CrosstermBackend, Terminal};
use std::io;
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

const DEFAULT_CONTROLLER: &str = "http://127.0.0.1:9090";
const DEFAULT_TEST_URL: &str = "https://www.gstatic.com/generate_204";
const DEFAULT_TIMEOUT_MS: u64 = 5000;

enum BackgroundEvent {
    SubscriptionSwitched {
        name: String,
        path: String,
    },
    SubscriptionFailed {
        name: String,
        error: String,
    },
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let controller_url = std::env::var("MIHOMO_CONTROLLER")
        .unwrap_or_else(|_| DEFAULT_CONTROLLER.to_string());
    let secret = std::env::var("MIHOMO_SECRET").ok();
    let test_url = std::env::var("MIHOMO_TEST_URL")
        .unwrap_or_else(|_| DEFAULT_TEST_URL.to_string());
    let timeout_ms: u64 = std::env::var("MIHOMO_TIMEOUT_MS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(DEFAULT_TIMEOUT_MS);

    let client = MihomoClient::new(&controller_url, secret.as_deref());

    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let mut app = App::new();
    app.status_message = format!("Connected to {}", controller_url);
    app.subscriptions = subscriptions::load_subscriptions().unwrap_or_default();

    if let Ok(version) = client.get_version().await {
        app.version = Some(version);
    }
    if let Ok(config) = client.get_config().await {
        app.config = Some(config);
    }
    if let Ok(rules) = client.get_rules().await {
        app.rules = rules.rules;
    }

    let mut last_refresh = Instant::now() - Duration::from_secs(10);
    let mut last_traffic = Instant::now() - Duration::from_secs(5);
    let refresh_interval = Duration::from_secs(3);
    let traffic_interval = Duration::from_secs(2);
    let (bg_tx, mut bg_rx) = mpsc::unbounded_channel();

    loop {
        while let Ok(event) = bg_rx.try_recv() {
            match event {
                BackgroundEvent::SubscriptionSwitched { name, path } => {
                    app.switching_subscription = false;
                    app.active_profile_path = Some(path);
                    app.rules.clear();
                    app.delay_results.clear();
                    app.status_message = format!("Switched subscription: {}", name);
                    last_refresh = Instant::now() - refresh_interval;
                    last_traffic = Instant::now() - traffic_interval;
                }
                BackgroundEvent::SubscriptionFailed { name, error } => {
                    app.switching_subscription = false;
                    app.status_message = format!("Switch {} failed: {}", name, error);
                }
            }
        }

        terminal.draw(|f| ui::draw(f, &app))?;

        let poll_timeout = Duration::from_millis(100);
        if event::poll(poll_timeout)? {
            if let Event::Key(key) = event::read()? {
                if key.kind == KeyEventKind::Press {
                    match app.input_mode {
                        InputMode::Normal => match key.code {
                            KeyCode::Char('q') | KeyCode::Char('Q') => {
                                app.should_quit = true;
                            }
                            KeyCode::Char('?') => {
                                app.show_help = !app.show_help;
                            }
                            KeyCode::Esc => {
                                app.show_help = false;
                            }
                            KeyCode::Tab => {
                                if app.show_help {
                                    app.show_help = false;
                                } else {
                                    app.next_tab();
                                }
                            }
                            KeyCode::BackTab => {
                                app.prev_tab();
                            }
                            KeyCode::Up | KeyCode::Char('k') => {
                                if !app.show_help {
                                    match app.active_tab {
                                        ActiveTab::Proxies => {
                                            app.select_prev_node();
                                        }
                                        ActiveTab::Connections => {
                                            if app.scroll_offset > 0 {
                                                app.scroll_offset -= 1;
                                            }
                                        }
                                        ActiveTab::Rules => {
                                            if app.scroll_offset > 0 {
                                                app.scroll_offset -= 1;
                                            }
                                        }
                                        ActiveTab::Subscriptions => {
                                            app.select_prev_subscription();
                                        }
                                        _ => {}
                                    }
                                }
                            }
                            KeyCode::Down | KeyCode::Char('j') => {
                                if !app.show_help {
                                    match app.active_tab {
                                        ActiveTab::Proxies => {
                                            app.select_next_node();
                                        }
                                        ActiveTab::Connections => {
                                            if app.scroll_offset < app.connections.len().saturating_sub(1)
                                            {
                                                app.scroll_offset += 1;
                                            }
                                        }
                                        ActiveTab::Rules => {
                                            if app.scroll_offset < app.rules.len().saturating_sub(1) {
                                                app.scroll_offset += 1;
                                            }
                                        }
                                        ActiveTab::Subscriptions => {
                                            app.select_next_subscription();
                                        }
                                        _ => {}
                                    }
                                }
                            }
                            KeyCode::PageUp => {
                                if !app.show_help {
                                    app.scroll_offset = app.scroll_offset.saturating_sub(10);
                                }
                            }
                            KeyCode::PageDown => {
                                if !app.show_help {
                                    let max_offset = match app.active_tab {
                                        ActiveTab::Connections => {
                                            app.connections.len().saturating_sub(1)
                                        }
                                        ActiveTab::Rules => app.rules.len().saturating_sub(1),
                                        _ => app.scroll_offset,
                                    };
                                    app.scroll_offset = (app.scroll_offset + 10).min(max_offset);
                                }
                            }
                            KeyCode::Left | KeyCode::Char('h') if !app.show_help => {
                                if app.active_tab == ActiveTab::Proxies {
                                    app.select_prev_group();
                                }
                            }
                            KeyCode::Right | KeyCode::Char('l') if !app.show_help => {
                                if app.active_tab == ActiveTab::Proxies {
                                    app.select_next_group();
                                }
                            }
                            KeyCode::Enter => {
                                if !app.show_help {
                                    match app.active_tab {
                                        ActiveTab::Proxies => {
                                            let nodes = app.visible_nodes();
                                            if let Some((_, name, _)) = nodes.get(app.selected_node) {
                                                let group =
                                                    app.current_group_name().unwrap_or("").to_string();
                                                let node_name = name.clone();
                                                match client.switch_proxy(&group, &node_name).await {
                                                    Ok(()) => {
                                                        app.status_message =
                                                            format!("Switched to {}", node_name);
                                                        last_refresh =
                                                            Instant::now() - refresh_interval;
                                                    }
                                                    Err(e) => {
                                                        app.status_message =
                                                            format!("Switch failed: {}", e);
                                                    }
                                                }
                                            }
                                        }
                                        ActiveTab::Subscriptions => {
                                            if app.switching_subscription {
                                                app.status_message =
                                                    "Subscription switch already running".to_string();
                                            } else if let Some(subscription) =
                                                app.selected_subscription().cloned()
                                            {
                                                app.switching_subscription = true;
                                                app.status_message = format!(
                                                    "Switching {} in background...",
                                                    subscription.name
                                                );

                                                let tx = bg_tx.clone();
                                                let controller_url = client.controller_url.clone();
                                                let secret = client.secret.clone();
                                                tokio::spawn(async move {
                                                    let name = subscription.name.clone();
                                                    let result = async {
                                                        let path =
                                                            subscriptions::download_subscription(
                                                                &subscription,
                                                                &controller_url,
                                                                secret.as_deref(),
                                                            )
                                                            .await?;
                                                        let path_str =
                                                            subscriptions::display_path(&path);
                                                        let reload_client = MihomoClient::new(
                                                            &controller_url,
                                                            secret.as_deref(),
                                                        );
                                                        reload_client
                                                            .reload_config(&path_str)
                                                            .await?;
                                                        Ok::<String, Box<dyn std::error::Error>>(
                                                            path_str,
                                                        )
                                                    }
                                                    .await;

                                                    let event = match result {
                                                        Ok(path) => BackgroundEvent::SubscriptionSwitched {
                                                            name,
                                                            path,
                                                        },
                                                        Err(error) => {
                                                            BackgroundEvent::SubscriptionFailed {
                                                                name,
                                                                error: error.to_string(),
                                                            }
                                                        }
                                                    };

                                                    let _ = tx.send(event);
                                                });
                                            }
                                        }
                                        _ => {}
                                    }
                                }
                            }
                            KeyCode::Char('t') if !app.show_help => {
                                if !app.testing && app.active_tab == ActiveTab::Proxies {
                                    app.testing = true;
                                    app.status_message = "Testing all nodes...".to_string();
                                    let nodes = app.visible_nodes();
                                    let client_clone = MihomoClient::new(
                                        &client.controller_url,
                                        client.secret.as_deref(),
                                    );
                                    let test_url_clone = test_url.clone();

                                    let test_results: Vec<(String, u64)> =
                                        futures::future::join_all(
                                            nodes.iter().map(|(_, name, _)| {
                                                let client_ref = &client_clone;
                                                let url = &test_url_clone;
                                                let node_name = name.clone();
                                                async move {
                                                    let delay = client_ref
                                                        .test_delay(
                                                            &node_name,
                                                            url,
                                                            timeout_ms,
                                                        )
                                                        .await
                                                        .unwrap_or(0);
                                                    (node_name, delay)
                                                }
                                            }),
                                        )
                                        .await;

                                    for (name, delay) in test_results {
                                        if delay > 0 {
                                            app.delay_results.insert(name, delay);
                                        }
                                    }

                                    app.testing = false;
                                    app.status_message =
                                        format!("Tested {} nodes", app.delay_results.len());
                                }
                            }
                            KeyCode::Char('T') if !app.show_help => {
                                if !app.testing && app.active_tab == ActiveTab::Proxies {
                                    let nodes = app.visible_nodes();
                                    if let Some((_, name, _)) = nodes.get(app.selected_node) {
                                        app.testing = true;
                                        app.status_message =
                                            format!("Testing {}...", name);
                                        let node_name = name.clone();
                                        let delay = client
                                            .test_delay(
                                                &node_name,
                                                &test_url,
                                                timeout_ms,
                                            )
                                            .await
                                            .unwrap_or(0);
                                        app.delay_results.insert(node_name.clone(), delay);
                                        app.testing = false;
                                        app.status_message =
                                            format!("{}: {}ms", node_name, delay);
                                    }
                                }
                            }
                            KeyCode::Char('f') if !app.show_help => {
                                if app.active_tab == ActiveTab::Proxies {
                                    app.input_mode = InputMode::Filter;
                                    app.filter_text.clear();
                                }
                            }
                            KeyCode::Char('i') if !app.show_help => {
                                if app.active_tab == ActiveTab::Proxies {
                                    app.toggle_info_nodes();
                                    app.status_message = if app.show_info_nodes {
                                        "Showing subscription info nodes".to_string()
                                    } else {
                                        "Hiding subscription info nodes".to_string()
                                    };
                                }
                            }
                            KeyCode::Char('r') if !app.show_help => {
                                if app.active_tab == ActiveTab::Subscriptions {
                                    match subscriptions::load_subscriptions() {
                                        Ok(subscriptions) => {
                                            app.subscriptions = subscriptions;
                                            if app.selected_subscription >= app.subscriptions.len() {
                                                app.selected_subscription = 0;
                                            }
                                            app.status_message =
                                                "Reloaded subscription list".to_string();
                                        }
                                        Err(e) => {
                                            app.status_message =
                                                format!("Load subscriptions failed: {}", e);
                                        }
                                    }
                                } else {
                                    app.status_message = "Refreshing...".to_string();
                                    last_refresh = Instant::now() - refresh_interval;
                                }
                            }
                            KeyCode::Char('d') if !app.show_help => {
                                if app.active_tab == ActiveTab::Connections {
                                    if let Some(id) = app.selected_connection_id() {
                                        let id = id.to_string();
                                        app.status_message = "Closing connection...".to_string();
                                        match client.close_connection(&id).await {
                                            Ok(()) => {
                                                app.status_message = "Connection closed".to_string();
                                                last_traffic =
                                                    Instant::now() - traffic_interval;
                                            }
                                            Err(e) => {
                                                app.status_message =
                                                    format!("Close failed: {}", e);
                                            }
                                        }
                                    }
                                }
                            }
                            KeyCode::Char('D') if !app.show_help => {
                                if app.active_tab == ActiveTab::Connections {
                                    app.status_message = "Closing all connections...".to_string();
                                    match client.close_all_connections().await {
                                        Ok(()) => {
                                            app.status_message =
                                                "All connections closed".to_string();
                                            last_traffic =
                                                Instant::now() - traffic_interval;
                                        }
                                        Err(e) => {
                                            app.status_message =
                                                format!("Close all failed: {}", e);
                                        }
                                    }
                                }
                            }
                            KeyCode::Char('1') if !app.show_help => {
                                match client.set_mode("rule").await {
                                    Ok(()) => {
                                        app.status_message = "Mode: Rule".to_string();
                                        if let Ok(config) = client.get_config().await {
                                            app.config = Some(config);
                                        }
                                    }
                                    Err(e) => {
                                        app.status_message = format!("Mode switch failed: {}", e);
                                    }
                                }
                            }
                            KeyCode::Char('2') if !app.show_help => {
                                match client.set_mode("global").await {
                                    Ok(()) => {
                                        app.status_message = "Mode: Global".to_string();
                                        if let Ok(config) = client.get_config().await {
                                            app.config = Some(config);
                                        }
                                    }
                                    Err(e) => {
                                        app.status_message = format!("Mode switch failed: {}", e);
                                    }
                                }
                            }
                            KeyCode::Char('3') if !app.show_help => {
                                match client.set_mode("direct").await {
                                    Ok(()) => {
                                        app.status_message = "Mode: Direct".to_string();
                                        if let Ok(config) = client.get_config().await {
                                            app.config = Some(config);
                                        }
                                    }
                                    Err(e) => {
                                        app.status_message = format!("Mode switch failed: {}", e);
                                    }
                                }
                            }
                            KeyCode::Char('c')
                                if key
                                    .modifiers
                                    .contains(crossterm::event::KeyModifiers::CONTROL) =>
                            {
                                app.should_quit = true;
                            }
                            _ => {}
                        },
                        InputMode::Filter => match key.code {
                            KeyCode::Enter => {
                                app.input_mode = InputMode::Normal;
                                app.selected_node = 0;
                                app.status_message =
                                    format!("Filter: {}", app.filter_text);
                            }
                            KeyCode::Esc => {
                                app.input_mode = InputMode::Normal;
                                app.filter_text.clear();
                            }
                            KeyCode::Backspace => {
                                app.filter_text.pop();
                            }
                            KeyCode::Char(c) => {
                                app.filter_text.push(c);
                                app.selected_node = 0;
                            }
                            _ => {}
                        },
                        _ => {}
                    }
                }
            }
        }

        if !app.testing && last_refresh.elapsed() >= refresh_interval {
            match client.get_proxies().await {
                Ok(data) => {
                    app.update_proxies(data.proxies);
                    if let Ok(config) = client.get_config().await {
                        app.config = Some(config);
                    }
                    if app.rules.is_empty() {
                        if let Ok(rules) = client.get_rules().await {
                            app.rules = rules.rules;
                        }
                    }
                    app.status_message = "Refreshed".to_string();
                }
                Err(e) => {
                    app.status_message = format!("Refresh failed: {}", e);
                }
            }
            last_refresh = Instant::now();
        }

        if last_traffic.elapsed() >= traffic_interval {
            match client.get_connections().await {
                Ok(data) => {
                    app.connections = data.connections;
                    app.upload_total = data.upload_total;
                    app.download_total = data.download_total;
                }
                Err(_) => {}
            }
            last_traffic = Instant::now();
        }

        if app.should_quit {
            break;
        }
    }

    disable_raw_mode()?;
    execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        DisableMouseCapture
    )?;
    terminal.show_cursor()?;

    Ok(())
}
