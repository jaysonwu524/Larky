#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod assistant;
mod calendar;
mod cards;
mod review;
mod work;
const MAX: usize = 10;
fn letter(i: usize) -> char {
    (b'A' + i as u8) as char
}
mod check;
mod desktop;
mod diagnostics;
mod feishu;
mod lifetime;
use lifetime::Started;
mod monitor;
mod oauth;
mod quick;
mod vault;
use chrono::{DateTime, Utc};
use feishu::{Account, Api, App, Counts, Result};
use serde::{Deserialize, Serialize};
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};
use tauri::State;

struct Proof {
    pin: String,
    issued: Started,
    tries: u8,
}
impl Slot {
    fn waiting_for_pin(&self) -> bool {
        self.proof
            .as_ref()
            .is_some_and(|p| p.issued.elapsed() < Duration::from_secs(300))
    }
}
struct Trial {
    marker: String,
    since: DateTime<Utc>,
    result: Option<Counts>,
    uuid: String,
    group: bool,
    keyword: bool,
    external: bool,
    sent: bool,
    uncertain: bool,
}
struct Slot {
    session: String,
    calendar: bool,
    user: Account,
    trust: work::Trust,
    scopes: Option<Vec<String>>,
    confirmed: bool,
    proof: Option<Proof>,
    last_challenge: Option<Instant>,
    preflight: Option<Started>,
    verified: bool,
    trial: Option<Trial>,
    analysis: Option<assistant::Approval>,
}
#[derive(Default)]
struct Bridge {
    routes: [monitor::Route; MAX],
    work: Option<usize>,
    protected: bool,
    meeting: i64,
    extras: [work::Prefs; MAX],
    vault: vault::Vault,
    incidents: std::collections::VecDeque<diagnostics::Incident>,
    prepared: [Option<App>; 2],
    slots: [Option<Slot>; MAX],
}
#[derive(Clone, Default)]
struct Runtime {
    stop: Arc<[AtomicBool; MAX]>,
    inner: Arc<Mutex<Bridge>>,
    cancel: Arc<AtomicBool>,
    login: Arc<Mutex<()>>,
    switching: Arc<std::sync::atomic::AtomicUsize>,
}
#[derive(Serialize)]
struct View {
    trust: work::Trust,
    scopes: Option<Vec<String>>,
    refresh_until: Option<i64>,
    calendar: bool,
    name: String,
    suffix: String,
    tenant: String,
    confirmed: bool,
    verified: bool,
    renewable: bool,
    pending: bool,
    trial: Option<TrialView>,
}
#[derive(Serialize)]
struct TrialView {
    marker: String,
    since: i64,
    result: Option<Counts>,
    sent: bool,
    uncertain: bool,
    group: bool,
    keyword: bool,
    external: bool,
}
#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct Input {
    target: Option<usize>,
    days: Option<i32>,
    op: String,
    index: usize,
    app: Option<String>,
    secret: Option<String>,
    pin: Option<String>,
    group: Option<bool>,
    keyword: Option<bool>,
    external: Option<bool>,
    marker: Option<String>,
}
fn suffix(s: &str) -> String {
    s.chars()
        .skip(s.chars().count().saturating_sub(5))
        .collect()
}
impl Bridge {
    fn count(&self) -> usize {
        self.slots
            .iter()
            .rposition(Option::is_some)
            .map_or(2, |n| (n + 1).max(2))
    }
    fn snapshot(&self) -> Vec<Option<View>> {
        self.slots
            .iter()
            .take(self.count())
            .map(|s| {
                s.as_ref().map(|x| View {
                    trust: x.trust,
                    scopes: x.scopes.clone(),
                    refresh_until: x.user.refresh_until,
                    calendar: x.calendar,
                    name: x.user.name.clone(),
                    suffix: suffix(&x.user.id),
                    tenant: suffix(&x.user.tenant),
                    confirmed: x.confirmed,
                    verified: x.trusted(),
                    renewable: x.user.renewable(),
                    pending: x.waiting_for_pin(),
                    trial: x.trial.as_ref().map(|t| TrialView {
                        marker: t.marker.clone(),
                        since: t.since.timestamp_millis(),
                        result: t.result.clone(),
                        sent: t.sent,
                        uncertain: t.uncertain,
                        group: t.group,
                        keyword: t.keyword,
                        external: t.external,
                    }),
                })
            })
            .collect()
    }
    fn bind(&mut self, i: usize, user: Account) -> Result<()> {
        if self.slots[i].is_some() {
            return Err("请先断开原账号。".into());
        }
        for other in self.slots.iter().flatten() {
            if other.user.tenant == user.tenant {
                if other.user.app.id != user.app.id {
                    return Err("同一租户请使用同一个自建应用，分别授权两次。".into());
                }
                if user.id == other.user.id {
                    return Err("重复身份。请在浏览器切换到另一个飞书账号。".into());
                }
            }
        }
        self.slots[i] = Some(Slot {
            session: feishu::uuid(),
            user,
            trust: Default::default(),
            scopes: None,
            confirmed: false,
            calendar: false,
            verified: false,
            proof: None,
            last_challenge: None,
            preflight: None,
            trial: None,
            analysis: None,
        });
        Ok(())
    }
    fn run(&mut self, api: &Api, q: Input, _cancel: &AtomicBool) -> Result<()> {
        let i = q.index;
        if i >= MAX {
            return Err("无效账号。".into());
        }
        match q.op.as_str() {
            "status" => return Ok(()),
            "disconnect" => {
                if self.slots[i].is_none() {
                    return Err("账号已断开。".into());
                }
                self.detach(i);
                if self.vault.enabled {
                    self.save()?;
                }
                return Ok(());
            }
            "revoke" | "trust" => {
                let x = self.slots[i].as_mut().ok_or("请先连接账号")?;
                if q.op == "revoke" {
                    x.verified = false;
                    x.proof = None;
                    x.trust.at = 0;
                    x.preflight = None;
                } else {
                    let days = q
                        .days
                        .filter(|v| (-1..=3650).contains(v))
                        .ok_or("请选择有效周期")?;
                    if !x.trusted() {
                        x.verified = false;
                    }
                    x.trust.days = days;
                }
                self.expire();
                return Ok(());
            }
            "relay" => {
                let j = q.target.unwrap_or(if i == 0 { 1 } else { 0 });
                let Ok([from, to]) = self.slots.get_disjoint_mut([i, j]) else {
                    return Err("接收账号无效".into());
                };
                let target = to
                    .as_ref()
                    .filter(|s| s.confirmed && s.trusted())
                    .ok_or("请先在接收账号完成机器人验证。")?;
                let source = from
                    .as_mut()
                    .filter(|s| s.confirmed)
                    .ok_or("请先确认来源身份。")?;
                let t = source.trial.as_mut().ok_or("请先创建测试。")?;
                if t.sent
                    || Some(&t.marker) != q.marker.as_ref()
                    || Utc::now() - t.since >= chrono::Duration::minutes(15)
                {
                    return Err("测试已发送、变更或过期，请重新开始。".into());
                }
                let result = t
                    .result
                    .as_ref()
                    .filter(|x| !x.partial && x.dm + x.at > 0)
                    .ok_or("没有完整匹配的测试结果。")?;
                source.user.connected_tenant = Some(target.user.tenant.clone());
                let newest = api.probe_scope(
                    &mut source.user,
                    t.since,
                    &t.marker,
                    t.group,
                    t.keyword,
                    t.external,
                )?;
                if newest.partial || newest.dm != result.dm || newest.at != result.at {
                    return Err("测试结果已变化，请重新检查。".into());
                }
                let text = format!(
                    "Lark Bridge 联调 · 账号 {}\n匹配 {} 条{}测试消息。",
                    letter(i),
                    result.dm + result.at,
                    if t.group { "群内 @我" } else { "私聊" }
                );
                // A timeout cannot prove that a card was not sent. Never reuse
                // the same manual trial with another destination after submission.
                match api.send_if(&target.user, &text, &t.uuid, || target.trusted()) {
                    Ok(()) => t.sent = true,
                    Err(e) if feishu::not_submitted(&e) => return Err(e),
                    Err(e) => {
                        t.sent = true;
                        t.uncertain = true;
                        return Err(format!("测试投递未确认，请先在目标账号核对。{e}"));
                    }
                }
                return Ok(());
            }
            _ => (),
        }
        let target = q.target.unwrap_or(usize::from(i == 0));
        let tenant = self
            .slots
            .get(target)
            .and_then(Option::as_ref)
            .filter(|s| target != i && s.confirmed)
            .map(|s| s.user.tenant.clone());
        let x = self.slots[i].as_mut().ok_or("请先连接账号。")?;
        if q.op == "confirm" {
            x.confirmed = true;
            return Ok(());
        }
        if !x.confirmed {
            return Err("请核对本人身份。".into());
        }
        match q.op.as_str() {
            "audit" => {
                let fresh = api.scopes(&x.user.app, false);
                x.scopes = fresh.as_ref().ok().cloned();
                if !x.can_send() {
                    x.preflight = None;
                    x.proof = None;
                }
                fresh?;
            }
            "apply" => {
                api.scopes(&x.user.app, true)?;
                x.scopes = None;
                x.preflight = None;
                x.proof = None;
            }
            "renew" => api.renew(&mut x.user)?,
            "challenge" | "preflight" => {
                let test = q.op == "preflight";
                if test && !x.trusted() {
                    return Err("请先完成接收验证。".into());
                }
                if !test && x.trusted() {
                    return Err("此账号已验证。".into());
                }
                if x.last_challenge
                    .is_some_and(|at| at.elapsed() < Duration::from_secs(60))
                {
                    return Err("请在一分钟后重试。".into());
                }
                let pin = rand::random_range(100000..1000000).to_string();
                // Invalidate the previous code even if Feishu accepts the new card
                // but its response is lost. The cooldown outlives the challenge.
                x.proof = None;
                x.last_challenge = Some(Instant::now());
                x.preflight = None;
                x.scopes = None;
                x.scopes = Some(api.scopes(&x.user.app, false)?);
                if !x.can_send() {
                    return Err(
                        "缺少机器人发送权限 im:message:send_as_bot，请开通并发布新版本后再试。"
                            .into(),
                    );
                }
                let issued = Started::now();
                if test {
                    api.send_card(
                        &x.user,
                        cards::build(
                            "Lark Bridge · 机器人预检",
                            "blue",
                            "这是一张接收测试卡",
                            &[],
                            "无需回复 · 未附带聊天内容",
                        ),
                        &feishu::uuid(),
                        || x.trusted(),
                    )
                    .map_err(|e| {
                        format!("预检未通过，请先核对飞书是否收到卡片，再检查机器人和发布范围。{e}")
                    })?;
                    x.preflight = Some(issued);
                    return Ok(());
                }
                api.send(
                    &x.user,
                    &format!(
                        "Lark Bridge 本机验证 · {pin}\n仅用于核对当前测试账号，5 分钟内有效。"
                    ),
                    &feishu::uuid(),
                )?;
                x.proof = Some(Proof {
                    pin,
                    issued,
                    tries: 0,
                });
            }
            "verify" => {
                let p = x.proof.as_mut().ok_or("请先发送验证消息。")?;
                if p.issued.elapsed() >= Duration::from_secs(300) || p.tries >= 5 {
                    x.proof = None;
                    return Err("验证已失效，请重新发送。".into());
                }
                p.tries += 1;
                if q.pin.as_ref() != Some(&p.pin) {
                    if p.tries >= 5 {
                        x.proof = None;
                        return Err("已达到 5 次尝试上限，请重新发送。".into());
                    }
                    return Err("验证码不匹配，请核对接收账号。".into());
                }
                x.preflight = Some(p.issued);
                x.verified = true;
                x.trust.at = Utc::now().timestamp();
                x.proof = None;
            }
            "start" => {
                x.trial = Some(Trial {
                    marker: format!("LB{}", rand::random_range(10000000..100000000)),
                    since: Utc::now(),
                    result: None,
                    uuid: feishu::uuid(),
                    group: false,
                    keyword: false,
                    external: false,
                    sent: false,
                    uncertain: false,
                })
            }
            "probe" => {
                let t = x.trial.as_mut().ok_or("请先创建测试。")?;
                if t.sent || Utc::now() - t.since >= chrono::Duration::minutes(15) {
                    return Err("请生成新的测试短语。".into());
                }
                t.result = None;
                t.group = q.group.unwrap_or(false);
                t.keyword = q.keyword.unwrap_or(false);
                x.user.connected_tenant = tenant;
                t.external = t.group && q.external.unwrap_or(false);
                t.result = Some(api.probe_scope(
                    &mut x.user,
                    t.since,
                    &t.marker,
                    t.group,
                    t.keyword,
                    t.external,
                )?);
            }
            _ => return Err("不支持此操作。".into()),
        }
        Ok(())
    }
}
impl Runtime {
    // Keep browser consent and the token exchange outside the scheduler lock.
    // A slot may have been removed or rebound while the browser was open.
    fn authorize_slot(&self, api: &Api, q: Input) -> Result<Vec<Option<View>>> {
        let _login = self
            .login
            .try_lock()
            .map_err(|_| "另一个账号正在授权，请先完成或取消。")?;
        self.cancel.store(false, Ordering::Release);
        let i = q.index;
        if i >= MAX {
            return Err("无效账号。".into());
        }
        let (app, calendar, previous) = {
            let b = self.inner.lock().map_err(|_| "账号忙")?;
            if q.op == "connect" {
                if b.slots[i].is_some() {
                    return Err("请先断开原账号。".into());
                }
                let app = match (q.app, q.secret) {
                    (Some(id), Some(secret)) => App {
                        id: id.trim().into(),
                        secret: secret.trim().into(),
                    },
                    (None, None) if i < 2 => b.prepared[i].clone().ok_or("请先提供应用配置。")?,
                    _ => return Err("应用凭据不完整。".into()),
                };
                if !app.id.starts_with("cli_")
                    || app.id.len() < 8
                    || app.id.len() > 128
                    || app.secret.is_empty()
                    || app.secret.len() > 512
                {
                    return Err("请核对 App ID 和 App Secret。".into());
                }

                (app, false, None)
            } else {
                let x = b.slots[i]
                    .as_ref()
                    .filter(|x| x.confirmed)
                    .ok_or("请先确认本人。")?;
                (
                    x.user.app.clone(),
                    q.op == "calendar" || x.calendar,
                    Some(x.session.clone()),
                )
            }
        };
        let (code, verifier) = if calendar {
            oauth::with_calendar(&app.id, &self.cancel, true)?
        } else {
            oauth::authorize(&app.id, &self.cancel)?
        };
        if self.cancel.load(Ordering::Acquire) {
            return Err("已取消授权。".into());
        }
        let next = api.login(app, &code, &verifier)?;
        let mut b = self.inner.lock().map_err(|_| "账号忙")?;
        if self.cancel.load(Ordering::Acquire) {
            return Err("已取消授权。".into());
        }
        if let Some(session) = previous {
            let x = b.slots[i]
                .as_mut()
                .filter(|x| x.confirmed && x.session == session)
                .ok_or("授权期间账号已变化，请重新授权。")?;
            if next.id != x.user.id || next.tenant != x.user.tenant || !next.renewable() {
                return Err("授权身份不一致或缺少续期权限，原绑定未更改。".into());
            }
            x.session = feishu::uuid();
            x.user = next;
            x.calendar = calendar;
            x.preflight = None;
            x.proof = None;
            x.scopes = None;
            x.analysis = None;
            if b.vault.enabled {
                b.save()?
            }
        } else {
            b.bind(i, next)?;
            if i < 2 {
                b.prepared[i] = None
            }
        }
        Ok(b.snapshot())
    }
}
#[tauri::command]
async fn operate(runtime: State<'_, Runtime>, input: Input) -> Result<Vec<Option<View>>> {
    let state = runtime.inner().clone();
    let transition =
        matches!(input.op.as_str(), "disconnect" | "revoke" | "trust").then(|| state.transition());
    tauri::async_runtime::spawn_blocking(move || {
        let _transition = transition;
        let api = state.delivery_api()?;
        if matches!(input.op.as_str(), "connect" | "reauth" | "calendar") {
            let i = input.index;
            let result = state.authorize_slot(&api, input);
            if let Err(e) = &result {
                if let Ok(mut b) = state.inner.lock() {
                    b.incident(Some(i), "飞书授权", e);
                }
            }
            return result;
        }
        let mut b = state.inner.lock().map_err(|_| "操作中断，请重启。")?;
        let before = b.revisions();
        let confirm = input.op == "confirm";
        let scope_check = matches!(
            input.op.as_str(),
            "challenge" | "preflight" | "audit" | "apply"
        );
        let proof = matches!(input.op.as_str(), "verify" | "trust" | "revoke" | "confirm");
        let disconnect =
            input.op == "disconnect" && b.slots.get(input.index).is_some_and(Option::is_some);
        let i = input.index;
        let phase = match input.op.as_str() {
            "preflight" => "机器人预检",
            "challenge" | "verify" => "接收验证",
            "audit" | "apply" => "权限检查",
            "renew" => "授权续期",
            "start" | "probe" => "收发测试",
            _ => "账号操作",
        };
        let result = b.run(&api, input, &state.cancel);
        if let Err(e) = &result {
            b.incident(Some(i), phase, e);
        }
        if disconnect && i < MAX && b.slots[i].is_none() {
            // Detachment may already have succeeded even when its vault commit failed.
            let removal = assistant::remove_for(i);
            if let Err(e) = removal {
                return Err(format!("{}{}", result.err().unwrap_or_default(), e));
            }
        }
        // Remember a confirmed account automatically. The credentials stay in
        // the OS keychain, while forwarding still requires an explicit rule.
        // This removes the repeated setup step after a restart without making
        // an unverified OAuth result persistent.
        if result.is_ok()
            && confirm
            && !b.vault.enabled
            && b.vault.error.is_empty()
            && b.slots[i]
                .as_ref()
                .is_some_and(|x| x.confirmed && x.user.renewable())
        {
            b.save()?;
        } else if b.vault.enabled
            && (!disconnect
                && (before != b.revisions() || scope_check || (proof && result.is_ok())))
        {
            b.save()?;
        }
        result?;
        Ok(b.snapshot())
    })
    .await
    .map_err(|_| "本机任务中断，请重试。".to_owned())?
}
#[tauri::command]
fn cancel_login(runtime: State<'_, Runtime>) {
    runtime.cancel.store(true, Ordering::Release)
}
// Optional one-session bootstrap for a trusted local launcher. Only accept an
// anonymous pipe, never command-line secrets, on-disk configuration or a URL.
#[cfg(unix)]
fn read_pair(reader: impl std::io::Read) -> Result<[App; 2]> {
    let mut raw = Vec::new();
    std::io::Read::read_to_end(&mut reader.take(4097), &mut raw).map_err(|_| "无法读取应用配置")?;
    if raw.len() > 4096 {
        return Err("应用配置过长".into());
    }
    let pair: [App; 2] = serde_json::from_slice(&raw).map_err(|_| "应用配置格式错误")?;
    for app in &pair {
        if !app.id.starts_with("cli_")
            || !(8..=128).contains(&app.id.len())
            || !app
                .id
                .bytes()
                .all(|x| x.is_ascii_alphanumeric() || x == b'_')
            || app.secret.is_empty()
            || app.secret.len() > 512
        {
            return Err("应用配置不完整".into());
        }
    }
    Ok(pair)
}
#[tauri::command]
async fn prepared_apps(runtime: State<'_, Runtime>) -> Result<[Option<String>; 2]> {
    // Startup status reads share the same lock. Wait off the UI thread so a
    // concurrent status poll cannot turn a prepared account into a blank form.
    let state = runtime.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let b = state
            .inner
            .lock()
            .map_err(|_| "读取临时连接失败。".to_string())?;
        Ok(std::array::from_fn(|i| {
            b.prepared[i].as_ref().map(|a| suffix(&a.id))
        }))
    })
    .await
    .map_err(|_| "读取临时连接中断。".to_string())?
}
#[cfg(all(test, unix))]
#[test]
fn strict_pair_input() {
    let pair = read_pair(
        br#"[{"id":"cli_test1","secret":"mock1"},{"id":"cli_test2","secret":"mock2"}]"#.as_slice(),
    )
    .unwrap();
    assert_eq!(pair[0].id, "cli_test1");
    assert!(read_pair(b"[]".as_slice()).is_err());
    assert!(read_pair(&[b' '; 4097][..]).is_err());
}
fn main() {
    let runtime = Runtime::default();
    #[cfg(unix)]
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--pair-stdin")) {
        use std::os::unix::fs::FileTypeExt;
        if !std::fs::metadata("/dev/stdin").is_ok_and(|meta| meta.file_type().is_fifo()) {
            return;
        }
        let Ok(pair) = read_pair(std::io::stdin().lock()) else {
            return;
        };
        runtime.inner.lock().unwrap().prepared = pair.map(Some);
    }
    desktop::launch(runtime);
}
