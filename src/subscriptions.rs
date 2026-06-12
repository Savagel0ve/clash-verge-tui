use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(20);

#[derive(Debug, Clone)]
pub struct Subscription {
    pub name: String,
    pub url: String,
}

pub fn config_dir() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("clash-tui")
}

pub fn subscriptions_path() -> PathBuf {
    config_dir().join("subscriptions.txt")
}

pub fn profiles_dir() -> PathBuf {
    config_dir().join("profiles")
}

pub fn load_subscriptions() -> io::Result<Vec<Subscription>> {
    let path = subscriptions_path();
    if !path.exists() {
        return Ok(Vec::new());
    }

    let content = fs::read_to_string(path)?;
    let subscriptions = content
        .lines()
        .filter_map(parse_subscription_line)
        .collect();

    Ok(subscriptions)
}

fn parse_subscription_line(line: &str) -> Option<Subscription> {
    let line = line.trim();
    if line.is_empty() || line.starts_with('#') {
        return None;
    }

    if let Some((name, url)) = line.split_once('|') {
        let name = name.trim();
        let url = url.trim();
        if !name.is_empty() && !url.is_empty() {
            return Some(Subscription {
                name: name.to_string(),
                url: url.to_string(),
            });
        }
    }

    Some(Subscription {
        name: format!("Subscription {}", short_hash(line)),
        url: line.to_string(),
    })
}

pub async fn download_subscription(
    subscription: &Subscription,
    controller_url: &str,
    secret: Option<&str>,
) -> Result<PathBuf, Box<dyn std::error::Error>> {
    fs::create_dir_all(profiles_dir())?;

    let response = reqwest::Client::builder()
        .timeout(DOWNLOAD_TIMEOUT)
        .build()?
        .get(&subscription.url)
        .header("User-Agent", "clash-tui/0.1")
        .send()
        .await?
        .error_for_status()?;
    let content = response.text().await?;
    let content = ensure_controller_settings(&content, controller_url, secret);

    let path = profile_path(subscription);
    fs::write(&path, content)?;
    Ok(path)
}

pub fn profile_path(subscription: &Subscription) -> PathBuf {
    profiles_dir().join(format!("{}.yaml", sanitize_file_name(&subscription.name)))
}

fn ensure_controller_settings(content: &str, controller_url: &str, secret: Option<&str>) -> String {
    let controller_addr = controller_url
        .trim_start_matches("http://")
        .trim_start_matches("https://")
        .trim_end_matches('/');
    let mut lines: Vec<String> = content
        .lines()
        .filter(|line| {
            let trimmed = line.trim_start();
            !trimmed.starts_with("external-controller:")
                && !trimmed.starts_with("external-ui:")
                && !trimmed.starts_with("secret:")
        })
        .map(str::to_string)
        .collect();

    lines.push(format!("external-controller: {}", controller_addr));
    if let Some(secret) = secret {
        lines.push(format!("secret: {}", quote_yaml_scalar(secret)));
    }

    let mut output = lines.join("\n");
    output.push('\n');
    output
}

fn sanitize_file_name(name: &str) -> String {
    let sanitized: String = name
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
                ch
            } else {
                '_'
            }
        })
        .collect();

    let sanitized = sanitized.trim_matches('_');
    if sanitized.is_empty() {
        format!("subscription_{}", short_hash(name))
    } else {
        sanitized.to_string()
    }
}

fn quote_yaml_scalar(value: &str) -> String {
    format!("'{}'", value.replace('\'', "''"))
}

fn short_hash(value: &str) -> String {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in value.as_bytes() {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{:08x}", hash as u32)
}

pub fn display_path(path: &Path) -> String {
    path.to_string_lossy().to_string()
}
