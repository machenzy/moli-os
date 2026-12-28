//! The Dreamehome cloud: signing in, renewing the session, and one request.
//!
//! Dreame publishes no API: these are the requests of its own application,
//! as read in homebridge-dreame-vacuum-matter (Apache-2.0) and node-dreame
//! (MIT); no code of theirs. The application's constants below are the same
//! for everyone. An account's password serves once, to get a session; the
//! session renews itself.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::Context as _;
use http::header::{ACCEPT, AUTHORIZATION, CONTENT_TYPE, HOST, USER_AGENT};
use md5::{Digest as _, Md5};
use serde::{Deserialize, Serialize};
use serde_json::{Value as Json, json};

const PORT: u16 = 13267;
const TOKEN_PATH: &str = "/dreame-auth/oauth/token";
const LIST_PATH: &str = "/dreame-user-iot/iotuserbind/device/listV2";
/// The application's own client credentials and password salt.
const CLIENT: &str = "Basic ZHJlYW1lX2FwcHYxOkFQXmR2QHpAU1FZVnhOODg=";
const SALT: &str = "RAylYC%fmSKp7%Tq";
const AGENT: &str = "Dreame_Smarthome/2.1.9 (iPhone; iOS 18.4.1; Scale/3.00)";
const TENANT: &str = "000000";
const LIMIT: Duration = Duration::from_secs(20);
const MAX_BODY: usize = 1024 * 1024;
/// A token is renewed this long before it expires.
const MARGIN: u64 = 300;
/// The robot did not answer the cloud in time: asleep, offline, or the
/// cloud itself struggling.
const SILENT: i64 = 80001;

/// Why a request failed.
#[derive(Debug)]
pub(crate) enum Failure {
    /// Dreame no longer takes the session (or the password).
    Refused,
    /// The cloud answers, the robot does not.
    Silent,
    Other(anyhow::Error),
}

impl From<anyhow::Error> for Failure {
    fn from(e: anyhow::Error) -> Self {
        Self::Other(e)
    }
}

/// The tokens, as filed in the vault (one JSON secret).
#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct Session {
    access: String,
    #[serde(default)]
    refresh: Option<String>,
    #[serde(default = "default_tenant")]
    tenant: String,
    /// When the access token expires (Unix seconds).
    expires: u64,
}

fn default_tenant() -> String {
    TENANT.into()
}

impl std::fmt::Debug for Session {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Session")
            .field("refresh", &self.refresh.is_some())
            .field("expires", &self.expires)
            .finish_non_exhaustive()
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// The password as the application sends it.
fn hashed(password: &str) -> String {
    use std::fmt::Write as _;
    Md5::digest(format!("{password}{SALT}").as_bytes())
        .iter()
        .fold(String::with_capacity(32), |mut s, b| {
            let _ = write!(s, "{b:02x}");
            s
        })
}

/// `a=1&b=2`, each value percent-encoded.
fn form(pairs: &[(&str, &str)]) -> String {
    use std::fmt::Write as _;
    let mut out = String::new();
    for (key, value) in pairs {
        if !out.is_empty() {
            out.push('&');
        }
        out.push_str(key);
        out.push('=');
        for b in value.bytes() {
            if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
                out.push(char::from(b));
            } else {
                let _ = write!(out, "%{b:02X}");
            }
        }
    }
    out
}

/// One region of the cloud.
#[derive(Clone, Debug)]
pub(crate) struct Cloud {
    host: String,
}

impl Cloud {
    pub fn new(region: &str) -> Self {
        Self {
            host: format!("{region}.iot.dreame.tech"),
        }
    }

    pub async fn sign_in(&self, username: &str, password: &str) -> Result<Session, Failure> {
        self.token(&[
            ("platform", "IOS"),
            ("scope", "all"),
            ("grant_type", "password"),
            ("type", "account"),
            ("username", username),
            ("password", &hashed(password)),
        ])
        .await
    }

    pub async fn renew(&self, session: &Session) -> Result<Session, Failure> {
        let Some(refresh) = session.refresh.as_deref() else {
            return Err(Failure::Refused);
        };
        let mut next = self
            .token(&[
                ("platform", "IOS"),
                ("scope", "all"),
                ("grant_type", "refresh_token"),
                ("refresh_token", refresh),
            ])
            .await?;
        if next.refresh.is_none() {
            next.refresh.clone_from(&session.refresh);
        }
        Ok(next)
    }

    async fn token(&self, pairs: &[(&str, &str)]) -> Result<Session, Failure> {
        let (status, body) = self
            .send(
                TOKEN_PATH,
                "application/x-www-form-urlencoded",
                form(pairs),
                None,
            )
            .await?;
        session_from(status, &body, now())
    }

    /// The devices of the account.
    pub async fn devices(&self, session: &Session) -> Result<Json, Failure> {
        self.ask(session, LIST_PATH, &json!({})).await
    }

    /// One method sent to a robot through the cloud; its `result`.
    pub async fn command(
        &self,
        session: &Session,
        robot: &str,
        broker: &str,
        method: &str,
        params: Json,
    ) -> Result<Json, Failure> {
        let mut id = [0u8; 2];
        ring::rand::SecureRandom::fill(&ring::rand::SystemRandom::new(), &mut id)
            .map_err(|_| anyhow::anyhow!("no randomness"))?;
        let id = u16::from_be_bytes(id);
        let body = json!({
            "did": robot,
            "id": id,
            "data": {"did": robot, "id": id, "method": method, "params": params},
        });
        let answer = self.ask(session, &command_path(broker), &body).await?;
        match answer.get("result") {
            Some(result) if !result.is_null() => Ok(result.clone()),
            _ => Err(Failure::Other(anyhow::anyhow!("Dreame: no result"))),
        }
    }

    async fn ask(&self, session: &Session, path: &str, body: &Json) -> Result<Json, Failure> {
        let (status, answer) = self
            .send(path, "application/json", body.to_string(), Some(session))
            .await?;
        data_from(status, &answer)
    }

    async fn send(
        &self,
        path: &str,
        content: &str,
        body: String,
        session: Option<&Session>,
    ) -> Result<(u16, moli_net::Body), Failure> {
        let mut builder = http::Request::builder()
            .method(http::Method::POST)
            .uri(path)
            .header(HOST, format!("{}:{PORT}", self.host))
            .header(USER_AGENT, AGENT)
            .header(ACCEPT, "*/*")
            .header(AUTHORIZATION, CLIENT)
            .header(CONTENT_TYPE, content)
            .header("Tenant-Id", session.map_or(TENANT, |s| s.tenant.as_str()));
        if let Some(session) = session {
            builder = builder.header("Dreame-Auth", &session.access);
        }
        let request = builder
            .body(http_body_util::Full::new(moli_net::Body::from(body)))
            // The error could quote a header: never the token in a log.
            .map_err(|_| anyhow::anyhow!("invalid request"))
            .context("Dreamehome")?;
        let (status, answer) = moli_net::web(&self.host, PORT, true, request, LIMIT, MAX_BODY)
            .await
            .map_err(|_| anyhow::anyhow!("{} unreachable", self.host))?;
        Ok((status.as_u16(), answer))
    }
}

/// Orders go through the server the robot is bound to: `10000` in
/// `10000.mt.eu.iot.dreame.tech:19973`.
fn command_path(broker: &str) -> String {
    let server = broker.split('.').next().unwrap_or("");
    let plain = !server.is_empty()
        && server.len() <= 32
        && server
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-');
    if plain {
        format!("/dreame-iot-com-{server}/device/sendCommand")
    } else {
        "/dreame-iot-com/device/sendCommand".into()
    }
}

/// The token endpoint's answer: a session, or why not.
fn session_from(status: u16, body: &[u8], now: u64) -> Result<Session, Failure> {
    // Too many requests, a timeout or the server down pass: tried again.
    if matches!(status, 408 | 429) || status >= 500 {
        return Err(Failure::Other(anyhow::anyhow!("sign-in: HTTP {status}")));
    }
    let json: Json = serde_json::from_slice(body).unwrap_or(Json::Null);
    let text = |k: &str| {
        json[k]
            .as_str()
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
    };
    if (400..500).contains(&status) || json["error"].is_string() {
        return Err(Failure::Refused);
    }
    let Some(access) = text("access_token") else {
        return Err(Failure::Other(anyhow::anyhow!(
            "sign-in: no token in the answer"
        )));
    };
    Ok(Session {
        access,
        refresh: text("refresh_token"),
        tenant: text("tenant_id").unwrap_or_else(default_tenant),
        expires: now
            + json["expires_in"]
                .as_u64()
                .unwrap_or(7200)
                .clamp(600, 30 * 86_400),
    })
}

impl Session {
    pub fn stale(&self) -> bool {
        now() + MARGIN >= self.expires
    }
}

/// The `data` of an answer `{code: 0, data}`.
fn data_from(status: u16, body: &[u8]) -> Result<Json, Failure> {
    if matches!(status, 401 | 403) {
        return Err(Failure::Refused);
    }
    if !(200..300).contains(&status) {
        return Err(Failure::Other(anyhow::anyhow!("Dreame: HTTP {status}")));
    }
    let mut json: Json = serde_json::from_slice(body)
        .map_err(|_| Failure::Other(anyhow::anyhow!("Dreame: not JSON")))?;
    match json["code"].as_i64() {
        Some(0) => Ok(json["data"].take()),
        Some(SILENT) => Err(Failure::Silent),
        Some(code) => Err(Failure::Other(anyhow::anyhow!("Dreame: code {code}"))),
        None => Err(Failure::Other(anyhow::anyhow!("Dreame: no code"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_password_leaves_salted_and_hashed() {
        // md5("secretRAylYC%fmSKp7%Tq")
        assert_eq!(hashed("secret"), "ab51518dc498dcac64b000f288be8ea6");
        assert_eq!(
            form(&[("username", "user@example.com"), ("a", "é b")]),
            "username=user%40example.com&a=%C3%A9%20b"
        );
    }

    #[test]
    fn a_sign_in_gives_a_session_or_says_why() {
        let ok =
            br#"{"access_token":"a","refresh_token":"r","expires_in":7199,"tenant_id":"000002"}"#;
        let s = session_from(200, ok, 1000).unwrap();
        assert_eq!((s.expires, s.tenant.as_str()), (8199, "000002"));
        assert_eq!(
            format!("{s:?}"),
            "Session { refresh: true, expires: 8199, .. }"
        );
        for (status, body) in [
            (400, &br#"{"error":"invalid_grant"}"#[..]),
            (401, b""),
            (200, br#"{"error":"invalid_user"}"#),
        ] {
            assert!(matches!(
                session_from(status, body, 0),
                Err(Failure::Refused)
            ));
        }
        // A busy or broken server never costs the session.
        for status in [408, 429, 500, 503] {
            assert!(matches!(
                session_from(status, b"", 0),
                Err(Failure::Other(_))
            ));
        }
    }

    #[test]
    fn answers_tell_a_silent_robot_from_a_refused_session() {
        assert_eq!(
            data_from(200, br#"{"code":0,"data":{"result":[]}}"#).unwrap(),
            json!({"result": []})
        );
        assert!(matches!(
            data_from(200, br#"{"code":80001,"msg":"timeout"}"#),
            Err(Failure::Silent)
        ));
        assert!(matches!(data_from(401, b""), Err(Failure::Refused)));
        assert!(matches!(
            data_from(200, br#"{"code":7}"#),
            Err(Failure::Other(_))
        ));
        assert!(matches!(data_from(504, b"<html>"), Err(Failure::Other(_))));
    }

    #[test]
    fn the_command_path_only_takes_a_plain_server_name() {
        assert_eq!(
            command_path("10000.mt.eu.iot.dreame.tech:19973"),
            "/dreame-iot-com-10000/device/sendCommand"
        );
        for broker in ["", "a/../b.x", "é.x"] {
            assert_eq!(command_path(broker), "/dreame-iot-com/device/sendCommand");
        }
    }
}
