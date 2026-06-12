use crate::client::{Config, ProxyInfo, RuleInfo, VersionResponse};
use crate::subscriptions::Subscription;
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, PartialEq)]
pub enum ActiveTab {
    Proxies,
    Connections,
    Rules,
    Subscriptions,
    Logs,
}

#[derive(Debug, Clone, PartialEq)]
pub enum InputMode {
    Normal,
    Filter,
    Search,
}

pub struct App {
    pub should_quit: bool,
    pub active_tab: ActiveTab,
    pub proxies: HashMap<String, ProxyInfo>,
    pub groups: Vec<String>,
    pub selected_group: usize,
    pub selected_node: usize,
    pub connections: Vec<crate::client::ConnectionInfo>,
    pub rules: Vec<RuleInfo>,
    pub subscriptions: Vec<Subscription>,
    pub selected_subscription: usize,
    pub active_profile_path: Option<String>,
    pub switching_subscription: bool,
    pub config: Option<Config>,
    pub version: Option<VersionResponse>,
    pub upload_total: u64,
    pub download_total: u64,
    pub filter_text: String,
    pub input_mode: InputMode,
    pub status_message: String,
    pub delay_results: HashMap<String, u64>,
    pub testing: bool,
    pub show_help: bool,
    pub show_info_nodes: bool,
    pub scroll_offset: usize,
    pub traffic_upload: u64,
    pub traffic_download: u64,
}

impl App {
    pub fn new() -> Self {
        Self {
            should_quit: false,
            active_tab: ActiveTab::Proxies,
            proxies: HashMap::new(),
            groups: Vec::new(),
            selected_group: 0,
            selected_node: 0,
            connections: Vec::new(),
            rules: Vec::new(),
            subscriptions: Vec::new(),
            selected_subscription: 0,
            active_profile_path: None,
            switching_subscription: false,
            config: None,
            version: None,
            upload_total: 0,
            download_total: 0,
            filter_text: String::new(),
            input_mode: InputMode::Normal,
            status_message: String::new(),
            delay_results: HashMap::new(),
            testing: false,
            show_help: false,
            show_info_nodes: false,
            scroll_offset: 0,
            traffic_upload: 0,
            traffic_download: 0,
        }
    }

    pub fn update_proxies(&mut self, proxies: HashMap<String, ProxyInfo>) {
        self.proxies = proxies;
        self.groups = self
            .proxies
            .iter()
            .filter(|(_, p)| p.all.is_some())
            .map(|(name, _)| name.clone())
            .collect();
        self.groups.sort();
        if self.selected_group >= self.groups.len() {
            self.selected_group = 0;
        }
        if self.selected_node >= self.visible_nodes().len() {
            self.selected_node = 0;
        }
    }

    pub fn visible_nodes(&self) -> Vec<(usize, String, bool)> {
        if let Some(group_name) = self.groups.get(self.selected_group) {
            if let Some(proxy) = self.proxies.get(group_name) {
                if let Some(ref all) = proxy.all {
                    let current = proxy.now.as_deref().unwrap_or("");
                    let resolved_current = self.resolve_proxy_leaf_name(current);
                    let filter_lower = self.filter_text.to_lowercase();
                    all.iter()
                        .enumerate()
                        .filter(|(_, name)| {
                            if !self.show_info_nodes && self.is_info_node(name) {
                                return false;
                            }

                            if filter_lower.is_empty() {
                                true
                            } else {
                                name.to_lowercase().contains(&filter_lower)
                            }
                        })
                        .map(|(i, name)| {
                            (
                                i,
                                name.clone(),
                                name == current || Some(name.as_str()) == resolved_current.as_deref(),
                            )
                        })
                        .collect()
                } else {
                    Vec::new()
                }
            } else {
                Vec::new()
            }
        } else {
            Vec::new()
        }
    }

    pub fn visible_node_count_for_group(&self, group_name: &str) -> usize {
        self.proxies
            .get(group_name)
            .and_then(|proxy| proxy.all.as_ref())
            .map(|nodes| {
                nodes
                    .iter()
                    .filter(|name| self.show_info_nodes || !self.is_info_node(name))
                    .count()
            })
            .unwrap_or(0)
    }

    pub fn current_group_name(&self) -> Option<&str> {
        self.groups.get(self.selected_group).map(|s| s.as_str())
    }

    pub fn current_node_name(&self) -> Option<String> {
        if let Some(group_name) = self.current_group_name() {
            if let Some(proxy) = self.proxies.get(group_name) {
                return proxy.now.clone();
            }
        }
        None
    }

    pub fn current_resolved_node_name(&self) -> Option<String> {
        self.current_node_name()
            .and_then(|name| self.resolve_proxy_leaf_name(&name))
    }

    pub fn resolved_group_selection(&self, group_name: &str) -> Option<String> {
        self.proxies
            .get(group_name)
            .and_then(|proxy| proxy.now.as_deref())
            .and_then(|name| self.resolve_proxy_leaf_name(name))
    }

    fn resolve_proxy_leaf_name(&self, name: &str) -> Option<String> {
        let mut current = name;
        let mut seen = HashSet::new();

        loop {
            if !seen.insert(current.to_string()) {
                return Some(current.to_string());
            }

            let Some(proxy) = self.proxies.get(current) else {
                return Some(current.to_string());
            };

            let Some(next) = proxy.now.as_deref() else {
                if self.is_info_node(current) {
                    return None;
                }
                return Some(current.to_string());
            };

            if next == current {
                return Some(current.to_string());
            }

            current = next;
        }
    }

    pub fn is_info_node(&self, name: &str) -> bool {
        let lower = name.to_lowercase();
        let patterns = [
            "剩余",
            "流量",
            "套餐",
            "到期",
            "过期",
            "官网",
            "导航",
            "订阅",
            "更新",
            "expire",
            "traffic",
            "remaining",
            "reset",
            "官网导航",
            "buzz.",
            "colacloud",
            "cloudnet",
        ];

        patterns.iter().any(|pattern| lower.contains(pattern))
    }

    pub fn toggle_info_nodes(&mut self) {
        self.show_info_nodes = !self.show_info_nodes;
        if self.selected_node >= self.visible_nodes().len() {
            self.selected_node = 0;
        }
    }

    pub fn selected_connection_id(&self) -> Option<&str> {
        self.connections
            .get(self.scroll_offset)
            .map(|conn| conn.id.as_str())
    }

    pub fn select_next_node(&mut self) {
        let nodes = self.visible_nodes();
        if !nodes.is_empty() {
            self.selected_node = (self.selected_node + 1) % nodes.len();
        }
    }

    pub fn select_prev_node(&mut self) {
        let nodes = self.visible_nodes();
        if !nodes.is_empty() {
            if self.selected_node == 0 {
                self.selected_node = nodes.len() - 1;
            } else {
                self.selected_node -= 1;
            }
        }
    }

    pub fn select_next_group(&mut self) {
        if !self.groups.is_empty() {
            self.selected_group = (self.selected_group + 1) % self.groups.len();
            self.selected_node = 0;
            self.filter_text.clear();
        }
    }

    pub fn select_prev_group(&mut self) {
        if !self.groups.is_empty() {
            if self.selected_group == 0 {
                self.selected_group = self.groups.len() - 1;
            } else {
                self.selected_group -= 1;
            }
            self.selected_node = 0;
            self.filter_text.clear();
        }
    }

    pub fn next_tab(&mut self) {
        self.active_tab = match self.active_tab {
            ActiveTab::Proxies => ActiveTab::Connections,
            ActiveTab::Connections => ActiveTab::Rules,
            ActiveTab::Rules => ActiveTab::Subscriptions,
            ActiveTab::Subscriptions => ActiveTab::Logs,
            ActiveTab::Logs => ActiveTab::Proxies,
        };
        self.scroll_offset = 0;
    }

    pub fn prev_tab(&mut self) {
        self.active_tab = match self.active_tab {
            ActiveTab::Proxies => ActiveTab::Logs,
            ActiveTab::Connections => ActiveTab::Proxies,
            ActiveTab::Rules => ActiveTab::Connections,
            ActiveTab::Subscriptions => ActiveTab::Rules,
            ActiveTab::Logs => ActiveTab::Subscriptions,
        };
        self.scroll_offset = 0;
    }

    pub fn select_next_subscription(&mut self) {
        if !self.subscriptions.is_empty() {
            self.selected_subscription =
                (self.selected_subscription + 1) % self.subscriptions.len();
        }
    }

    pub fn select_prev_subscription(&mut self) {
        if !self.subscriptions.is_empty() {
            if self.selected_subscription == 0 {
                self.selected_subscription = self.subscriptions.len() - 1;
            } else {
                self.selected_subscription -= 1;
            }
        }
    }

    pub fn selected_subscription(&self) -> Option<&Subscription> {
        self.subscriptions.get(self.selected_subscription)
    }

    pub fn mode(&self) -> String {
        self.config
            .as_ref()
            .map(Self::get_mode_from_config)
            .unwrap_or_else(|| "unknown".to_string())
    }

    pub fn get_mode_from_config(config: &Config) -> String {
        config.mode.clone().unwrap_or_else(|| "rule".to_string())
    }
}
