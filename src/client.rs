use serde::Deserialize;
use std::collections::HashMap;
use std::time::Duration;

const CONTROLLER_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Debug, Clone, Deserialize)]
pub struct ProxiesResponse {
    pub proxies: HashMap<String, ProxyInfo>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ProxyInfo {
    #[serde(rename = "type")]
    pub proxy_type: Option<String>,
    pub now: Option<String>,
    pub all: Option<Vec<String>>,
    pub history: Option<Vec<ProxyHistory>>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ProxyHistory {
    pub delay: u64,
    pub time: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DelayResponse {
    pub delay: Option<u64>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Config {
    #[serde(rename = "mixed-port")]
    pub mixed_port: Option<u16>,
    #[serde(rename = "socks-port")]
    pub socks_port: Option<u16>,
    #[serde(rename = "port")]
    pub port: Option<u16>,
    pub mode: Option<String>,
    pub log_level: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RulesResponse {
    pub rules: Vec<RuleInfo>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RuleInfo {
    #[serde(rename = "type")]
    pub rule_type: String,
    pub payload: String,
    pub proxy: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ConnectionInfo {
    pub id: String,
    pub metadata: ConnectionMetadata,
    pub upload: u64,
    pub download: u64,
    pub start: String,
    pub chains: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ConnectionMetadata {
    pub network: Option<String>,
    #[serde(rename = "type")]
    pub conn_type: Option<String>,
    pub source: Option<String>,
    pub destination_ip: Option<String>,
    pub destination_port: Option<u16>,
    pub host: Option<String>,
    pub dns_mode: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ConnectionsResponse {
    pub connections: Vec<ConnectionInfo>,
    pub upload_total: u64,
    pub download_total: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct VersionResponse {
    pub version: String,
    pub meta: Option<bool>,
}

pub struct MihomoClient {
    pub controller_url: String,
    pub secret: Option<String>,
    http: reqwest::Client,
}

impl MihomoClient {
    pub fn new(controller_url: &str, secret: Option<&str>) -> Self {
        Self {
            controller_url: controller_url.trim_end_matches('/').to_string(),
            secret: secret.map(|s| s.to_string()),
            http: reqwest::Client::builder()
                .timeout(CONTROLLER_TIMEOUT)
                .build()
                .unwrap_or_else(|_| reqwest::Client::new()),
        }
    }

    fn authorize(&self, req: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        if let Some(ref secret) = self.secret {
            req.header("Authorization", format!("Bearer {}", secret))
        } else {
            req
        }
    }

    pub async fn get_proxies(&self) -> Result<ProxiesResponse, reqwest::Error> {
        let req = self.authorize(self.http.get(format!("{}/proxies", self.controller_url)));
        req.send().await?.json().await
    }

    pub async fn get_version(&self) -> Result<VersionResponse, reqwest::Error> {
        let req = self.authorize(self.http.get(format!("{}/version", self.controller_url)));
        req.send().await?.json().await
    }

    pub async fn get_config(&self) -> Result<Config, reqwest::Error> {
        let req = self.authorize(self.http.get(format!("{}/configs", self.controller_url)));
        req.send().await?.json().await
    }

    pub async fn switch_proxy(&self, group: &str, name: &str) -> Result<(), reqwest::Error> {
        let encoded = urlencoding::encode(group);
        let req = self
            .http
            .put(format!("{}/proxies/{}", self.controller_url, encoded))
            .json(&serde_json::json!({"name": name}));
        let req = self.authorize(req);
        req.send().await?;
        Ok(())
    }

    pub async fn test_delay(
        &self,
        node: &str,
        url: &str,
        timeout: u64,
    ) -> Result<u64, reqwest::Error> {
        let encoded = urlencoding::encode(node);
        let req = self.http.get(format!(
            "{}/proxies/{}/delay?url={}&timeout={}",
            self.controller_url,
            encoded,
            urlencoding::encode(url),
            timeout
        ));
        let req = self.authorize(req);
        let resp: DelayResponse = req.send().await?.json().await?;
        Ok(resp.delay.unwrap_or(0))
    }

    pub async fn get_connections(&self) -> Result<ConnectionsResponse, reqwest::Error> {
        let req = self.authorize(self.http.get(format!("{}/connections", self.controller_url)));
        req.send().await?.json().await
    }

    pub async fn close_connection(&self, id: &str) -> Result<(), reqwest::Error> {
        let req = self.authorize(
            self.http
                .delete(format!("{}/connections/{}", self.controller_url, id)),
        );
        req.send().await?;
        Ok(())
    }

    pub async fn close_all_connections(&self) -> Result<(), reqwest::Error> {
        let req = self.authorize(self.http.delete(format!("{}/connections", self.controller_url)));
        req.send().await?;
        Ok(())
    }

    pub async fn set_mode(&self, mode: &str) -> Result<(), reqwest::Error> {
        let req = self
            .http
            .put(format!("{}/configs", self.controller_url))
            .json(&serde_json::json!({"mode": mode}));
        let req = self.authorize(req);
        req.send().await?;
        Ok(())
    }

    pub async fn reload_config(&self, path: &str) -> Result<(), reqwest::Error> {
        let req = self
            .http
            .put(format!("{}/configs?force=true", self.controller_url))
            .json(&serde_json::json!({"path": path}));
        let req = self.authorize(req);
        req.send().await?.error_for_status()?;
        Ok(())
    }

    pub async fn get_rules(&self) -> Result<RulesResponse, reqwest::Error> {
        let req = self.authorize(self.http.get(format!("{}/rules", self.controller_url)));
        req.send().await?.json().await
    }
}
