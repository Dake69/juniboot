use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, ensure};
use reqwest::Url;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use uuid::Uuid;

use super::reporting::{self, Relay};

const MAX_LOG_BYTES: u64 = 1024 * 1024;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Config {
    patreon_url: Option<String>,
    reporting: Option<reporting::Config>,
}

fn load_config(root: &Path) -> Result<Option<Config>> {
    let path = root.join("support.json");
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error).context("Opening support.json"),
    };
    let mut bytes = Vec::new();
    file.take(4097).read_to_end(&mut bytes)?;
    ensure!(bytes.len() <= 4096, "support.json exceeds 4 KiB");
    Ok(Some(
        serde_json::from_slice(&bytes).context("Reading support.json")?,
    ))
}

pub(super) fn patreon_url(root: &Path) -> Result<Option<Url>> {
    let value = load_config(root)?.and_then(|config| config.patreon_url);
    value
        .as_deref()
        .or(option_env!("JUNIBOOT_DEFAULT_PATREON_URL"))
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(parse_patreon_url)
        .transpose()
}

fn parse_patreon_url(value: &str) -> Result<Url> {
    let url = Url::parse(value).ok().filter(|url| {
        url.scheme() == "https"
            && matches!(url.host_str(), Some("patreon.com" | "www.patreon.com"))
            && url.username().is_empty()
            && url.password().is_none()
            && url.port().is_none()
            && !url.path().trim_matches('/').is_empty()
    });
    url.context("Set patreonUrl in support.json to an HTTPS Patreon page")
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(super) enum UiEvent {
    CommandFailed { command: String },
    FrontendError,
    SupportOpened,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum TicketCategory {
    Launcher,
    Game,
    Mods,
    Other,
}

#[derive(Deserialize)]
pub(super) struct Ticket {
    category: TicketCategory,
    email: String,
    message: String,
    #[serde(default)]
    forward: bool,
}

#[derive(Serialize)]
pub(super) struct TicketReceipt {
    id: Uuid,
    queued: bool,
}

pub(super) struct MockEndpoints {
    directory: PathBuf,
    write_lock: Mutex<()>,
    relay: Option<Relay>,
}

impl MockEndpoints {
    pub(super) fn new(root: &Path) -> Self {
        let mut mock = Self {
            directory: root.join("logs"),
            write_lock: Mutex::new(()),
            relay: None,
        };
        let relay = load_config(root).and_then(|data| {
            data.and_then(|config| config.reporting)
                .map(|config| Relay::start(root, config))
                .transpose()
        });
        match relay {
            Ok(relay) => mock.relay = relay,
            Err(_) => mock.record("launcher_error", json!({"source": "reporting_config"})),
        }
        mock
    }

    pub(super) fn remote_support_available(&self) -> bool {
        self.relay.is_some()
    }

    pub(super) fn record(&self, event: &'static str, details: Value) {
        if self.write_event(event, details).is_err() {
            eprintln!("[Juniboot] Could not write the local event log ({event})");
        }
    }

    fn write_event(&self, event: &'static str, details: Value) -> Result<()> {
        let id = Uuid::new_v4();
        let timestamp = now();
        let platform = match std::env::consts::OS {
            platform @ ("macos" | "linux" | "windows") => platform,
            _ => "other",
        };
        let data = json!({"id": id, "timestampMs": timestamp, "version": env!("CARGO_PKG_VERSION"), "event": event, "details": details, "platform": platform});
        self.append("mock-events.jsonl", &data)?;
        if let Some(relay) = self.relay.as_ref().filter(|relay| relay.forward_events)
            && relay.queue("events", id, timestamp, &data).is_err()
        {
            eprintln!("[Juniboot] Could not queue the event for delivery ({event})");
        }
        Ok(())
    }

    pub(super) fn ui_event(&self, input: UiEvent) -> Result<()> {
        match input {
            UiEvent::CommandFailed { command } => {
                ensure!(
                    !command.is_empty()
                        && command.len() <= 64
                        && command
                            .bytes()
                            .all(|byte| byte.is_ascii_lowercase() || byte == b'_'),
                    "Invalid launcher operation"
                );
                self.write_event("launcher_error", json!({"command": command}))
            }
            UiEvent::FrontendError => {
                self.write_event("launcher_error", json!({"source": "frontend"}))
            }
            UiEvent::SupportOpened => self.write_event("support_opened", json!({})),
        }
    }

    pub(super) fn submit(&self, input: Ticket) -> Result<TicketReceipt> {
        let message = input.message.trim();
        if message.is_empty() || message.chars().take(2001).count() > 2000 {
            self.record("support_rejected", json!({"reason": "invalid_message"}));
            anyhow::bail!("Enter a message between 1 and 2,000 characters")
        }
        let email = input.email.trim();
        if !valid_reply_email(email) {
            self.record("support_rejected", json!({"reason": "invalid_email"}));
            anyhow::bail!("Enter a valid email address for the reply")
        }
        let id = Uuid::new_v4();
        let timestamp = now();
        let data = json!({"timestampMs": timestamp, "id": id, "category": input.category, "email": email, "message": message});
        self.append("mock-support.jsonl", &data)?;
        let queued = input.forward
            && self
                .relay
                .as_ref()
                .is_some_and(|relay| relay.queue("support", id, timestamp, &data).is_ok());
        self.record(
            "support_submitted",
            json!({"ticketId": id, "category": input.category}),
        );
        Ok(TicketReceipt { id, queued })
    }

    fn append(&self, name: &str, data: &Value) -> Result<()> {
        let mut line = serde_json::to_vec(data)?;
        line.push(b'\n');
        let _lock = self
            .write_lock
            .lock()
            .map_err(|_| anyhow::anyhow!("The local log is unavailable"))?;
        fs::create_dir_all(&self.directory)?;
        let path = self.directory.join(name);
        if fs::metadata(&path).is_ok_and(|info| info.len() + line.len() as u64 > MAX_LOG_BYTES) {
            let previous = path.with_extension("jsonl.1");
            match fs::remove_file(&previous) {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => return Err(error.into()),
            }
            fs::rename(&path, previous)?;
        }
        let mut options = OpenOptions::new();
        options.create(true).append(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        options.open(path)?.write_all(&line)?;
        Ok(())
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

fn valid_reply_email(email: &str) -> bool {
    if email.len() > 254 {
        return false;
    }
    let Some((local, domain)) = email.rsplit_once('@') else {
        return false;
    };
    !local.is_empty()
        && local.len() <= 64
        && local.split('.').all(|part| !part.is_empty())
        && local
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b".!#$%&'*+-/=?^_`{|}~".contains(&byte))
        && domain.contains('.')
        && domain.split('.').all(|part| {
            !part.is_empty()
                && part.len() <= 63
                && !part.starts_with('-')
                && !part.ends_with('-')
                && part
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patreon_link_comes_from_local_configuration() -> Result<()> {
        let root = tempfile::tempdir()?;
        assert_eq!(
            patreon_url(root.path())?,
            option_env!("JUNIBOOT_DEFAULT_PATREON_URL")
                .map(parse_patreon_url)
                .transpose()?
        );
        let config = root.path().join("support.json");
        fs::write(
            &config,
            r#"{"patreonUrl":"https://www.patreon.com/c/example"}"#,
        )?;
        assert!(patreon_url(root.path())?.is_some());
        fs::write(&config, r#"{"patreonUrl":"https://example.com/creator"}"#)?;
        assert!(patreon_url(root.path()).is_err());
        assert!(parse_patreon_url("http://patreon.com/creator").is_err());
        Ok(())
    }

    #[test]
    fn support_text_is_saved_as_a_ticket_and_excluded_from_events() -> Result<()> {
        let root = tempfile::tempdir()?;
        let mock = MockEndpoints::new(root.path());
        assert!(
            mock.submit(Ticket {
                category: TicketCategory::Game,
                email: "player@example.org".into(),
                message: " ".into(),
                forward: false,
            })
            .is_err()
        );
        let receipt = mock.submit(Ticket {
            category: TicketCategory::Game,
            email: "player@example.org".into(),
            message: "A test description".into(),
            forward: false,
        })?;
        let id = receipt.id;
        assert!(!receipt.queued);
        mock.ui_event(UiEvent::CommandFailed {
            command: "play".into(),
        })?;
        let ticket: Value =
            serde_json::from_slice(&fs::read(mock.directory.join("mock-support.jsonl"))?)?;
        assert_eq!(ticket["id"], id.to_string());
        assert_eq!(ticket["email"], "player@example.org");
        assert_eq!(ticket["message"], "A test description");
        let events = fs::read_to_string(mock.directory.join("mock-events.jsonl"))?;
        assert!(events.contains("support_rejected"));
        assert!(events.contains("support_submitted"));
        assert!(events.contains("launcher_error"));
        assert!(events.contains(&id.to_string()));
        assert!(!events.contains("A test description"));
        assert!(!events.contains("player@example.org"));
        Ok(())
    }

    #[test]
    fn rejects_invalid_reply_addresses() {
        assert!(valid_reply_email("player+juniboot@example.org"));
        for invalid in [
            "player",
            "old@@example.org",
            "player@EXAMPLE",
            "p..l@example.org",
            "p@example.org\n",
        ] {
            assert!(!valid_reply_email(invalid), "accepted {invalid:?}");
        }
    }
}
