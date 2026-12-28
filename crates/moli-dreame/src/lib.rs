//! Dreame robot vacuums, through the Dreamehome cloud: what each robot does,
//! read every `poll_secs`; start, pause, stop, back to its base, ring, empty
//! its bin, suction and cleaning mode; what wears out.
//!
//! These robots have no local interface once paired with Dreamehome. The
//! cloud's live channel (MQTT) shows a certificate nobody vouches for: Moli
//! does not send it the account's token, and reads instead.
mod cloud;
mod robot;

use std::time::Duration;

use cloud::{Cloud, Failure, Session};
use moli_core::DeviceId;
use moli_runtime::{BoxFuture, CommandRequest, Driver, DriverCtx};
use robot::{Refusal, Robot, Status};
use serde::Deserialize;
use tokio::time::Instant;

/// The tokens, one JSON secret ([`Session`]).
const SESSION: &str = "session";
/// The account, given once with `moli-os secrets set`: both are forgotten
/// as soon as a session is filed.
const USERNAME: &str = "username";
const PASSWORD: &str = "password";
const REGIONS: [&str; 5] = ["eu", "us", "sg", "ru", "kr"];
const RETRY_MIN: Duration = Duration::from_secs(30);
const RETRY_MAX: Duration = Duration::from_secs(900);
/// After an order, the state is read again this much later.
const AFTER_ORDER: Duration = Duration::from_secs(4);
/// What wears out is read again this often.
const SLOW: Duration = Duration::from_secs(3600);
/// A robot silent this many readings in a row is offline: one alone is
/// common, the cloud does not wait long.
const SILENCES: u32 = 4;

/// Driver configuration (`[driver.options]` in `moli.toml`).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    /// The region of the Dreamehome account.
    #[serde(default = "default_region")]
    pub region: String,
    /// How often the robots are read (seconds).
    #[serde(default = "default_poll")]
    pub poll_secs: u64,
}

fn default_region() -> String {
    "eu".into()
}

fn default_poll() -> u64 {
    30
}

/// The Dreame driver.
#[derive(Debug)]
pub struct Dreame {
    config: Config,
}

impl Dreame {
    pub fn new(config: Config) -> anyhow::Result<Self> {
        anyhow::ensure!(
            (15..=3600).contains(&config.poll_secs) && REGIONS.contains(&config.region.as_str()),
            moli_i18n::tr!(
                "pilotes.dreame.config_invalide",
                regions = REGIONS.join(", ")
            )
        );
        Ok(Self { config })
    }
}

impl Driver for Dreame {
    fn kind(&self) -> &'static str {
        "dreame"
    }

    fn run<'a>(&'a self, ctx: &'a mut DriverCtx) -> BoxFuture<'a, anyhow::Result<()>> {
        Box::pin(run(&self.config, ctx))
    }
}

async fn run(config: &Config, ctx: &mut DriverCtx) -> anyhow::Result<()> {
    let cloud = Cloud::new(&config.region);
    let mut retry = RETRY_MIN;
    loop {
        let started = Instant::now();
        let outcome = match session(ctx, &cloud).await {
            Ok(Some(session)) => {
                let mut account = Account {
                    cloud: cloud.clone(),
                    session,
                };
                follow(config, ctx, &mut account).await
            }
            // Nothing to sign in with: only a person helps.
            Ok(None) => {
                ctx.wait_for(moli_i18n::tr!(
                    "pilotes.dreame.connecte_toi",
                    instance = ctx.instance()
                ));
                return idle(ctx).await;
            }
            Err(e) => Err(e),
        };
        match outcome {
            Ok(()) => return Ok(()),
            Err(Failure::Refused) => {
                tracing::warn!(instance = %ctx.instance(), "dreame session refused: sign in again");
                // Kept, it would be refused at every start.
                if let Err(e) = ctx.forget_secret(SESSION).await {
                    tracing::warn!(instance = %ctx.instance(), error = %e, "dreame: the refused session stays in the vault");
                }
                ctx.wait_for(moli_i18n::tr!(
                    "pilotes.dreame.refuse",
                    instance = ctx.instance()
                ));
                return idle(ctx).await;
            }
            Err(e) => {
                let why = match e {
                    Failure::Other(e) => format!("{e:#}"),
                    _ => "no answer".into(),
                };
                tracing::warn!(instance = %ctx.instance(), error = %why, "dreame unreachable");
                ctx.warn(moli_i18n::tr!("pilotes.dreame.injoignable"));
            }
        }
        if started.elapsed() >= RETRY_MAX {
            retry = RETRY_MIN;
        }
        if !wait(ctx, retry).await {
            return Ok(());
        }
        retry = (retry * 2).min(RETRY_MAX);
    }
}

/// Refuses orders for `d`; `false` when Moli stops.
async fn wait(ctx: &mut DriverCtx, d: Duration) -> bool {
    let end = Instant::now() + d;
    loop {
        tokio::select! {
            () = tokio::time::sleep_until(end) => return true,
            command = ctx.next_command() => match command {
                Some(command) => command.reply(Err(moli_i18n::tr!("pilotes.dreame.injoignable"))),
                None => return false,
            }
        }
    }
}

/// Signed out: every order is refused until Moli restarts.
async fn idle(ctx: &mut DriverCtx) -> anyhow::Result<()> {
    while let Some(command) = ctx.next_command().await {
        command.reply(Err(moli_i18n::tr!("pilotes.dreame.pas_connecte")));
    }
    Ok(())
}

/// The session of the vault, or a new one from the account given there.
async fn session(ctx: &DriverCtx, cloud: &Cloud) -> Result<Option<Session>, Failure> {
    // An account just given wins over an older session.
    let given = ctx.secret(USERNAME).zip(ctx.secret(PASSWORD));
    let Some((username, password)) = given else {
        return Ok(ctx
            .secret(SESSION)
            .and_then(|s| serde_json::from_str(&s).ok()));
    };
    let answer = cloud.sign_in(&username, &password).await;
    if let Ok(session) = &answer {
        file(ctx, session).await?;
        tracing::info!(instance = %ctx.instance(), "dreame account connected");
    }
    // Served, or wrong: tried again at every start, it could lock the account.
    if matches!(answer, Ok(_) | Err(Failure::Refused)) {
        for name in [PASSWORD, USERNAME] {
            if let Err(e) = ctx.forget_secret(name).await {
                tracing::warn!(instance = %ctx.instance(), error = %e, name, "dreame: a secret stays in the vault");
            }
        }
    }
    answer.map(Some)
}

async fn file(ctx: &DriverCtx, session: &Session) -> Result<(), Failure> {
    let text = serde_json::to_string(session).map_err(anyhow::Error::from)?;
    ctx.store_secret(SESSION, &text)
        .await
        .map_err(|e| Failure::Other(anyhow::Error::from(e).context("session not filed")))
}

/// The cloud, with a session renewed before it expires.
struct Account {
    cloud: Cloud,
    session: Session,
}

impl Account {
    async fn renew(&mut self, ctx: &DriverCtx) -> Result<(), Failure> {
        self.session = self.cloud.renew(&self.session).await?;
        // Not filed, it still serves until Moli restarts.
        if let Err(Failure::Other(e)) = file(ctx, &self.session).await {
            tracing::warn!(instance = %ctx.instance(), error = %format!("{e:#}"), "dreame");
        }
        Ok(())
    }

    async fn devices(&mut self, ctx: &DriverCtx) -> Result<Vec<Robot>, Failure> {
        if self.session.stale() {
            self.renew(ctx).await?;
        }
        let list = match self.cloud.devices(&self.session).await {
            // Refused before its time: renewed once, then given up.
            Err(Failure::Refused) => {
                self.renew(ctx).await?;
                self.cloud.devices(&self.session).await?
            }
            other => other?,
        };
        Ok(robot::robots(&list))
    }

    async fn send(
        &mut self,
        ctx: &DriverCtx,
        robot: &Robot,
        method: &str,
        params: &serde_json::Value,
    ) -> Result<serde_json::Value, Failure> {
        if self.session.stale() {
            self.renew(ctx).await?;
        }
        let once = |session: Session, cloud: Cloud| async move {
            cloud
                .command(&session, &robot.id, &robot.broker, method, params.clone())
                .await
        };
        match once(self.session.clone(), self.cloud.clone()).await {
            // Refused at the door, so nothing reached the robot.
            Err(Failure::Refused) => {
                self.renew(ctx).await?;
                once(self.session.clone(), self.cloud.clone()).await
            }
            other => other,
        }
    }
}

/// A robot and what is known of it.
struct Followed {
    robot: Robot,
    id: DeviceId,
    status: Status,
    /// Points it was last published with.
    published: usize,
    silences: u32,
    slow: Option<Instant>,
}

/// Signed in: the robots, read every `poll_secs`, and their orders.
async fn follow(
    config: &Config,
    ctx: &mut DriverCtx,
    account: &mut Account,
) -> Result<(), Failure> {
    let mut robots: Vec<Followed> = account
        .devices(ctx)
        .await?
        .into_iter()
        .map(|robot| Followed {
            id: ctx.device_id(&robot.id),
            robot,
            status: Status::default(),
            published: 0,
            silences: 0,
            slow: None,
        })
        .collect();
    ctx.ready();
    if robots.is_empty() {
        ctx.warn(moli_i18n::tr!("pilotes.dreame.aucun_robot"));
    } else {
        ctx.clear_warning();
    }
    tracing::info!(instance = %ctx.instance(), robots = robots.len(), "dreame connected");
    let period = Duration::from_secs(config.poll_secs);
    let mut next = Instant::now();
    loop {
        tokio::select! {
            command = ctx.next_command() => {
                let Some(command) = command else { return Ok(()) };
                let Some(followed) = robots.iter_mut().find(|r| r.id == command.device.id) else {
                    command.reply(Err(moli_i18n::tr!("pilotes.dreame.robot_inconnu")));
                    continue;
                };
                obey(ctx, account, followed, command).await?;
                next = Instant::now() + AFTER_ORDER;
            }
            () = tokio::time::sleep_until(next) => {
                for followed in &mut robots {
                    read(ctx, account, followed).await?;
                }
                next = Instant::now() + period;
            }
        }
    }
}

/// Reads one robot and publishes it. A silent robot is no error.
async fn read(
    ctx: &DriverCtx,
    account: &mut Account,
    followed: &mut Followed,
) -> Result<(), Failure> {
    let slow = followed.slow.is_none_or(|at| at.elapsed() >= SLOW);
    let mut lots: Vec<Vec<robot::Property>> = vec![robot::LIVE.to_vec()];
    if slow {
        lots.push(robot::slow().collect());
    }
    for (i, lot) in lots.into_iter().enumerate() {
        let params = robot::asked(&followed.robot.id, lot.into_iter());
        match account
            .send(ctx, &followed.robot, "get_properties", &params)
            .await
        {
            Ok(result) => {
                let before = followed.status.raw();
                followed.status.update(robot::given(&result));
                if followed.status.raw() != before {
                    tracing::debug!(instance = %ctx.instance(), state_task_mode_error = ?followed.status.raw(), "dreame");
                }
                followed.silences = 0;
                if i == 1 {
                    followed.slow = Some(Instant::now());
                }
            }
            Err(Failure::Silent) => {
                followed.silences = followed.silences.saturating_add(1);
                break;
            }
            Err(e) => return Err(e),
        }
    }
    let device = robot::device(ctx.instance(), &followed.robot, &followed.status);
    if followed.published != device.points.len() {
        followed.published = device.points.len();
        ctx.upsert_device(device);
    }
    if followed.silences == 0 {
        for (key, value) in followed.status.points(&followed.robot.model) {
            ctx.set_state(&followed.id, key, value);
        }
        ctx.set_availability(&followed.id, true);
    } else if followed.silences >= SILENCES {
        ctx.set_availability(&followed.id, false);
    }
    Ok(())
}

/// Sends one order. Never sent twice: the robot may have heard it even when
/// the cloud says nothing.
async fn obey(
    ctx: &DriverCtx,
    account: &mut Account,
    followed: &mut Followed,
    command: CommandRequest,
) -> Result<(), Failure> {
    let robot = &followed.robot;
    // The mode shares its number with the station's settings: read just
    // before, so that a change made in the application is not undone.
    if &*command.key == "clean_mode" {
        let params = robot::asked(&robot.id, robot::LIVE.into_iter());
        match account.send(ctx, robot, "get_properties", &params).await {
            Ok(result) => followed.status.update(robot::given(&result)),
            Err(e) => return refuse(command, e),
        }
    }
    let orders = match robot::orders(robot, &followed.status, &command.key, &command.value) {
        Ok(orders) => orders,
        Err(why) => {
            command.reply(Err(match why {
                Refusal::Unknown => moli_i18n::tr!("pilotes.dreame.ordre_inconnu"),
                Refusal::Busy => moli_i18n::tr!("pilotes.dreame.occupe"),
                Refusal::NotRead => moli_i18n::tr!("pilotes.dreame.pas_lu"),
            }));
            return Ok(());
        }
    };
    for order in orders {
        if command.abandoned() {
            return Ok(());
        }
        match account.send(ctx, robot, order.method, &order.params).await {
            Ok(result) => {
                if let Err(code) = robot::taken(&result) {
                    command
                        .reply_refused(moli_i18n::tr!("pilotes.dreame.ordre_refuse", code = code));
                    return Ok(());
                }
            }
            Err(Failure::Refused) => return refuse(command, Failure::Refused),
            Err(Failure::Silent) => {
                command.reply_outcome_unknown();
                return Ok(());
            }
            Err(e) => {
                command.reply_outcome_unknown();
                return Err(e);
            }
        }
    }
    command.reply(Ok(()));
    Ok(())
}

/// Nothing was sent: says why, and passes on what ends the session.
fn refuse(command: CommandRequest, why: Failure) -> Result<(), Failure> {
    match why {
        Failure::Silent => {
            command.reply(Err(moli_i18n::tr!("pilotes.dreame.silencieux")));
            Ok(())
        }
        Failure::Refused => {
            command.reply(Err(moli_i18n::tr!("pilotes.dreame.pas_connecte")));
            Err(Failure::Refused)
        }
        Failure::Other(e) => {
            command.reply(Err(moli_i18n::tr!("pilotes.dreame.injoignable")));
            Err(Failure::Other(e))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_known_regions_and_sane_periods() {
        let config = |region: &str, poll_secs| Config {
            region: region.into(),
            poll_secs,
        };
        assert!(Dreame::new(config("eu", 30)).is_ok());
        for bad in [config("eu", 5), config("evil.example.com/", 30)] {
            assert!(Dreame::new(bad).is_err());
        }
    }
}
