use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail, ensure};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use clap::{Args, Subcommand, ValueEnum};
use reqwest::blocking::{Client, RequestBuilder, Response};
use reqwest::{StatusCode, Url, redirect};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};

const SESSION: &str = "account-session";

#[derive(Clone, Copy, Debug, Deserialize, Serialize, ValueEnum, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Provider {
    Steam,
    Google,
    Twitch,
    Discord,
}

impl Provider {
    #[cfg(feature = "desktop")]
    pub(crate) fn opens_launcher(self) -> bool {
        matches!(self, Self::Discord | Self::Twitch | Self::Google)
    }

    fn endpoint(self) -> (&'static str, &'static str) {
        match self {
            Self::Steam => ("steamcommunity.com", "/openid/login"),
            Self::Google => ("accounts.google.com", "/o/oauth2/v2/auth"),
            Self::Twitch => ("id.twitch.tv", "/oauth2/authorize"),
            Self::Discord => ("discord.com", "/oauth2/authorize"),
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Account {
    provider: Provider,
    name: String,
    steam_linked: bool,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AccountStatus {
    providers: Vec<Provider>,
    verification_method: Option<VerificationMethod>,
    account: Option<Account>,
    #[serde(skip_deserializing)]
    preview: bool,
    #[serde(skip_deserializing, skip_serializing_if = "Option::is_none")]
    remembered: Option<bool>,
}

pub(crate) fn account_preview_enabled() -> bool {
    cfg!(feature = "account-preview") && option_env!("JUNIBOOT_AUTH_URL").is_none()
}

#[cfg(feature = "desktop")]
impl AccountStatus {
    pub(crate) fn opens_launcher(&self) -> bool {
        self.account
            .as_ref()
            .is_some_and(|account| account.provider.opens_launcher())
    }
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum VerificationMethod {
    Publisher,
    PublicLibrary,
}

#[derive(Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum License {
    Owned,
    NotOwned,
    SteamRequired,
    LibraryUnavailable,
}

#[derive(Deserialize)]
struct LicenseResult {
    status: License,
}

#[derive(Args)]
pub(crate) struct AccountArgs {
    #[command(subcommand)]
    action: AccountAction,
}

#[derive(Subcommand)]
enum AccountAction {
    /// Sign in using the system browser.
    Login { provider: Provider },
    /// Link Steam to the current Juniboot account.
    LinkSteam,
    /// Check the linked account's Steam purchase.
    Verify,
    /// Show which account is active.
    Status,
    /// Revoke the current Juniboot session.
    Logout,
}

pub(crate) fn data_root() -> Result<PathBuf> {
    std::env::var_os("JUNIBOOT_DATA_DIR")
        .map(PathBuf::from)
        .or_else(|| dirs::data_dir().map(|directory| directory.join("dev.juniboot.launcher")))
        .context("Could not find the Juniboot data folder")
}

struct Service {
    base: Url,
    client: Client,
}

impl Service {
    fn configured() -> Result<Self> {
        let value = option_env!("JUNIBOOT_AUTH_URL")
            .context("Configure a Juniboot account server to use sign-in and Steam checks")?;
        let mut base = Url::parse(value.trim()).context("Invalid Juniboot account server URL")?;
        let local = cfg!(debug_assertions)
            && base.scheme() == "http"
            && matches!(base.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"));
        ensure!(
            (base.scheme() == "https" || local)
                && base.has_host()
                && base.username().is_empty()
                && base.password().is_none()
                && base.query().is_none()
                && base.fragment().is_none(),
            "The Juniboot account server requires an HTTPS URL"
        );
        if !base.path().ends_with('/') {
            base.set_path(&format!("{}/", base.path()));
        }
        let client = Client::builder()
            .no_proxy()
            .redirect(redirect::Policy::none())
            .timeout(Duration::from_secs(17))
            .build()?;
        Ok(Self { base, client })
    }

    fn post(&self, path: &str, token: Option<&str>) -> Result<RequestBuilder> {
        let request = self.client.post(self.base.join(path)?);
        Ok(match token {
            Some(token) => request.bearer_auth(token),
            None => request,
        })
    }
}

fn send(request: RequestBuilder) -> Result<Response> {
    let response = request
        .send()
        .map_err(|error| error.without_url())
        .context("Could not reach the Juniboot account server")?;
    let status = response.status();
    let message = match status {
        code if code.is_success() => return Ok(response),
        StatusCode::UNAUTHORIZED => "Sign in to Juniboot again",
        StatusCode::BAD_REQUEST => "The sign-in expired or could not be verified. Start again.",
        StatusCode::TOO_MANY_REQUESTS => "Too many active sign-ins. Try again shortly.",
        StatusCode::SERVICE_UNAVAILABLE | StatusCode::BAD_GATEWAY => {
            "The account server could not complete verification. Check your connection or try again later."
        }
        _ => "The Juniboot account server returned an unexpected response",
    };
    bail!("{message}");
}

fn read_json<T: serde::de::DeserializeOwned>(response: Response) -> Result<T> {
    let mut body = Vec::new();
    response.take(16385).read_to_end(&mut body)?;
    ensure!(
        body.len() <= 16384,
        "The account server returned too much data"
    );
    serde_json::from_slice(&body).context("The account server returned an invalid response")
}

fn valid_secret(value: &str) -> bool {
    value.len() == 43
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}

fn read_saved_session(root: &Path) -> Result<Option<String>> {
    let file = match File::open(root.join(SESSION)) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error).context("Reading the Juniboot account session"),
    };
    let mut value = String::new();
    file.take(44).read_to_string(&mut value)?;
    ensure!(
        valid_secret(&value),
        "The saved account session is invalid. Sign in again."
    );
    Ok(Some(value))
}

fn save_session(root: &Path, token: &str) -> Result<()> {
    fs::create_dir_all(root)?;
    let mut file = tempfile::NamedTempFile::new_in(root)?;
    file.write_all(token.as_bytes())?;
    file.persist(root.join(SESSION))?;
    Ok(())
}

fn remove_saved_session(root: &Path) -> Result<()> {
    match fs::remove_file(root.join(SESSION)) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error).context("Removing the saved account session"),
    }
}

#[derive(Default)]
pub(crate) struct AccountSession {
    temporary: Option<String>,
}

impl AccountSession {
    fn token(&self, root: &Path) -> Result<Option<String>> {
        match &self.temporary {
            Some(token) => Ok(Some(token.clone())),
            None => read_saved_session(root),
        }
    }

    fn store(&mut self, root: &Path, token: String, remember: bool) -> Result<()> {
        ensure!(
            valid_secret(&token),
            "The account server returned an invalid session"
        );
        if remember {
            save_session(root, &token)?;
            self.temporary = None;
        } else {
            remove_saved_session(root)?;
            self.temporary = Some(token);
        }
        Ok(())
    }

    pub(crate) fn status(&self, root: &Path) -> Result<AccountStatus> {
        if option_env!("JUNIBOOT_AUTH_URL").is_none() {
            return Ok(AccountStatus {
                providers: Vec::new(),
                verification_method: None,
                account: None,
                preview: account_preview_enabled(),
                remembered: None,
            });
        }
        let service = Service::configured()?;
        let request = service.client.get(service.base.join("v1/account")?);
        let request = match self.token(root)? {
            Some(token) => request.bearer_auth(token),
            None => request,
        };
        let mut status: AccountStatus = read_json(send(request)?)?;
        status.remembered = status.account.as_ref().map(|_| self.temporary.is_none());
        Ok(status)
    }

    pub(crate) fn check_license(&self, root: &Path) -> Result<License> {
        let service = Service::configured()?;
        let token = self
            .token(root)?
            .context("Sign in to Juniboot to check your Steam library")?;
        let result: LicenseResult = read_json(send(service.post("v1/license", Some(&token))?)?)?;
        Ok(result.status)
    }

    fn verify_account_license(&self, root: &Path) -> Result<()> {
        match self.check_license(root)? {
            License::Owned => Ok(()),
            License::NotOwned => {
                bail!("Steam did not confirm Stardew Valley ownership for the linked account")
            }
            License::SteamRequired => {
                bail!("Link a Steam account to check its Stardew Valley license")
            }
            License::LibraryUnavailable => bail!(
                "Steam did not share this library. Set Game details to Public and check that Stardew Valley is visible."
            ),
        }
    }

    pub(crate) fn logout(&mut self, root: &Path) -> Result<()> {
        if let Some(token) = self.token(root)? {
            let service = Service::configured()?;
            send(service.post("v1/logout", Some(&token))?)?;
            if self.temporary.take().is_none() {
                remove_saved_session(root)?;
            }
        }
        Ok(())
    }

    pub(crate) fn sign_in(
        &mut self,
        root: &Path,
        provider: Provider,
        link: bool,
        remember: bool,
        cancelled: impl Fn() -> bool,
    ) -> Result<()> {
        #[derive(Deserialize)]
        struct Start {
            url: String,
        }
        #[derive(Deserialize)]
        struct Session {
            token: String,
        }

        let service = Service::configured()?;
        let existing = if link {
            Some(
                self.token(root)?
                    .context("Sign in to Juniboot before linking Steam")?,
            )
        } else {
            None
        };
        let mut entropy = [0; 32];
        getrandom::fill(&mut entropy)
            .map_err(|_| anyhow::anyhow!("Could not start a secure sign-in"))?;
        let verifier = URL_SAFE_NO_PAD.encode(entropy);
        let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
        let listener = TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0))
            .context("Opening the local sign-in callback")?;
        let port = listener.local_addr()?.port();
        listener.set_nonblocking(true)?;
        let start: Start = read_json(send(service.post("v1/flows", existing.as_deref())?.json(
            &json!({
                "provider": provider, "port": port, "challenge": challenge, "link": link,
            }),
        ))?)?;
        let url = Url::parse(&start.url)
            .context("The account server returned an invalid sign-in link")?;
        let (host, path) = provider.endpoint();
        ensure!(
            url.scheme() == "https"
                && url.host_str() == Some(host)
                && url.path() == path
                && url.username().is_empty()
                && url.password().is_none()
                && url.port().is_none(),
            "The account server returned an invalid sign-in link"
        );
        ensure!(!cancelled(), "Sign-in cancelled");
        open_browser(&url)?;
        let (code, mut browser) = wait_for_callback(listener, port, cancelled)?;
        let result = (|| {
            let grant: Session = read_json(send(
                service
                    .post("v1/flows/redeem", existing.as_deref())?
                    .json(&json!({
                        "code": code, "verifier": verifier,
                    })),
            )?)?;
            let remember = if link {
                self.temporary.is_none()
            } else {
                remember
            };
            self.store(root, grant.token, remember)
        })();
        browser_reply(
            &mut browser,
            if result.is_ok() {
                "Signed in to Juniboot. You can close this tab."
            } else {
                "Juniboot could not complete sign-in. Return to the app to retry."
            },
        );
        result
    }
}

pub(crate) fn open_browser(url: &Url) -> Result<()> {
    #[cfg(target_os = "macos")]
    let opener = "open";
    #[cfg(windows)]
    let opener = "explorer.exe";
    #[cfg(not(any(target_os = "macos", windows)))]
    let opener = "xdg-open";
    crate::launch::child_command(opener)
        .arg(url.as_str())
        .spawn()
        .context("Opening the browser")?;
    Ok(())
}

fn callback_request(stream: &mut TcpStream, port: u16) -> Option<Url> {
    stream.set_read_timeout(Some(Duration::from_secs(1))).ok()?;
    stream
        .set_write_timeout(Some(Duration::from_secs(1)))
        .ok()?;
    let mut request = BufReader::new(stream.take(8192));
    let mut line = String::new();
    request.read_line(&mut line).ok()?;
    let target = line.strip_prefix("GET ")?.split_whitespace().next()?;
    let target = target.strip_prefix("/juniboot/callback?")?;
    let expected = format!("127.0.0.1:{port}");
    loop {
        let mut header = String::new();
        request.read_line(&mut header).ok()?;
        if header.trim().is_empty() {
            return None;
        }
        if let Some((name, value)) = header.split_once(':')
            && name.eq_ignore_ascii_case("host")
            && value.trim() == expected
        {
            return Url::parse(&format!("http://{expected}/juniboot/callback?{target}")).ok();
        }
    }
}

fn wait_for_callback(
    listener: TcpListener,
    port: u16,
    cancelled: impl Fn() -> bool,
) -> Result<(String, TcpStream)> {
    let deadline = Instant::now() + Duration::from_secs(180);
    while Instant::now() < deadline {
        ensure!(!cancelled(), "Sign-in cancelled");
        match listener.accept() {
            Ok((mut stream, _)) => {
                if let Some(url) = callback_request(&mut stream, port) {
                    for (key, value) in url.query_pairs() {
                        if key == "code" && valid_secret(&value) {
                            return Ok((value.into_owned(), stream));
                        }
                        if key == "error" && matches!(value.as_ref(), "cancelled" | "provider") {
                            browser_reply(
                                &mut stream,
                                "Juniboot sign-in did not finish. You can close this tab.",
                            );
                            bail!("Sign-in was cancelled or the provider could not verify it");
                        }
                    }
                }
                browser_reply(&mut stream, "Start sign-in from Juniboot first.");
            }
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(100))
            }
            Err(error) => return Err(error).context("Waiting for the local sign-in callback"),
        }
    }
    bail!("Sign-in timed out. Start again from Juniboot.");
}

fn browser_reply(stream: &mut TcpStream, message: &str) {
    let _ = write!(
        stream,
        "HTTP/1.1 200 OK\r\nContent-Type: text/plain; charset=utf-8\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{}",
        message.len(),
        message
    );
}

pub(crate) fn run(args: AccountArgs) -> Result<i32> {
    let root = data_root()?;
    let mut session = AccountSession::default();
    match args.action {
        AccountAction::Login { provider } => {
            session.sign_in(&root, provider, false, true, || false)?
        }
        AccountAction::LinkSteam => {
            session.sign_in(&root, Provider::Steam, true, true, || false)?
        }
        AccountAction::Verify => session.verify_account_license(&root)?,
        AccountAction::Status => {
            println!("{}", serde_json::to_string_pretty(&session.status(&root)?)?)
        }
        AccountAction::Logout => session.logout(&root)?,
    }
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remember_controls_whether_a_new_launcher_can_read_the_session() -> Result<()> {
        let root = tempfile::tempdir()?;
        let mut session = AccountSession::default();
        let saved = "A".repeat(43);
        session.store(root.path(), saved.clone(), true)?;
        assert_eq!(AccountSession::default().token(root.path())?, Some(saved));

        let temporary = "B".repeat(43);
        session.store(root.path(), temporary.clone(), false)?;
        assert_eq!(session.token(root.path())?, Some(temporary));
        assert_eq!(AccountSession::default().token(root.path())?, None);
        assert!(!root.path().join(SESSION).exists());
        Ok(())
    }

    #[cfg(feature = "desktop")]
    #[test]
    fn only_a_social_account_opens_the_launcher() {
        let mut status = AccountStatus {
            providers: vec![
                Provider::Steam,
                Provider::Discord,
                Provider::Twitch,
                Provider::Google,
            ],
            verification_method: None,
            account: None,
            preview: false,
            remembered: None,
        };
        assert!(!status.opens_launcher());

        for (provider, allowed) in [
            (Provider::Steam, false),
            (Provider::Discord, true),
            (Provider::Twitch, true),
            (Provider::Google, true),
        ] {
            status.account = Some(Account {
                provider,
                name: "Test Farmer".into(),
                steam_linked: provider == Provider::Steam,
            });
            assert_eq!(status.opens_launcher(), allowed, "{provider:?}");
        }
    }
}
