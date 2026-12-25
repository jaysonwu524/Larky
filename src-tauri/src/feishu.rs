use crate::{
    lifetime::{Lifetime, Started},
    oauth,
};
use chrono::{DateTime, SecondsFormat, Utc};
use reqwest::blocking::{Client, RequestBuilder};
use serde::Serialize;
use serde_json::{json, Value};
use std::{collections::HashSet, time::Duration};
use uuid::Uuid;

pub type Result<T> = std::result::Result<T, String>;
pub(crate) const DEFERRED: &str = "设置或发送条件已变化，未提交投递。";
// Only failures before building the message request can be retried safely.
// Other delivery errors, including timeouts, remain ambiguous.
const NOT_SUBMITTED: &str = "卡片尚未提交。";
pub(crate) fn not_submitted(error: &str) -> bool {
    error == DEFERRED || error.starts_with(NOT_SUBMITTED)
}
pub struct Api {
    pub(crate) switching: Option<std::sync::Arc<std::sync::atomic::AtomicUsize>>,
    http: Client,
    api: String,
}
#[derive(Clone, Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct App {
    pub id: String,
    pub secret: String,
}
#[derive(Serialize, serde::Deserialize)]
pub struct Account {
    pub app: App,
    pub id: String,
    pub tenant: String,
    pub name: String,
    #[serde(default)]
    pub refresh_until: Option<i64>,
    #[serde(skip)]
    pub cutoff: Option<i64>,
    #[serde(skip)]
    access: String,
    #[serde(skip)]
    pub(crate) connected_tenant: Option<String>,
    refresh: Option<String>,
    #[serde(skip)]
    pub(crate) expires: Lifetime,
}
#[derive(Default, Clone, Serialize)]
pub struct Counts {
    pub dm: u32,
    pub at: u32,
    pub checked: u32,
    pub partial: bool,
    #[serde(skip)]
    pub rooms: HashSet<String>,
}
pub fn field<'a>(v: &'a Value, key: &str) -> Result<&'a str> {
    v[key]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("飞书未返回必要字段 {key}，请检查接口版本或权限。"))
}
fn refresh_time(v: &Value) -> Option<i64> {
    v["refresh_token_expires_in"]
        .as_i64()
        .and_then(|n| Utc::now().timestamp().checked_add(n))
}
fn decode(r: RequestBuilder, action: &str) -> Result<Value> {
    decode_response(r, action).map_err(|e| e.message)
}

pub(crate) struct ApiError {
    pub message: String,
    pub query_only: bool,
    transient: bool,
}
impl ApiError {
    fn temporary(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            query_only: false,
            transient: true,
        }
    }
}
impl From<String> for ApiError {
    fn from(message: String) -> Self {
        Self {
            message,
            query_only: false,
            transient: false,
        }
    }
}
fn decode_response(r: RequestBuilder, action: &str) -> std::result::Result<Value, ApiError> {
    let res = r.send().map_err(|_| {
        ApiError::temporary(format!("{action}：网络请求失败或超时，请先核对实际结果。"))
    })?;
    let status = res.status();
    if status.is_server_error() {
        return Err(ApiError::temporary(format!(
            "{action}：网络服务暂时异常（HTTP {}），请稍后核对。",
            status.as_u16()
        )));
    }
    if status.as_u16() == 429 {
        return Err(ApiError::temporary("飞书限制了请求频率，请稍后再试。"));
    }
    let obj: Value = res
        .json()
        .map_err(|_| format!("{action}：无效响应（HTTP {}）。", status.as_u16()))?;
    if !status.is_success()
        || obj.get("error").is_some_and(|e| !e.is_null())
        || obj["code"].as_i64().is_some_and(|c| c != 0)
    {
        let code = obj["code"].as_i64().unwrap_or(status.as_u16() as i64);
        // An explicit rejection takes precedence over a temporary OAuth hint.
        if (status.is_success() || status.as_u16() == 400)
            && obj["code"].as_i64().unwrap_or(0) == 0
            && matches!(
                obj["error"].as_str(),
                Some("temporarily_unavailable" | "server_error")
            )
        {
            return Err(ApiError::temporary(format!(
                "{action}：飞书服务暂时不可用，请稍后重试。"
            )));
        }
        let hint = match code {
            99991672 | 99991679 | 99991663 => "检查应用发布范围、权限及用户授权。",
            20037 | 20064 => "续期凭据已失效，请在账号连接中重新授权此身份。",
            20049 => "飞书未通过本次登录的安全校验（PKCE）。请关闭旧授权页，从桌面应用重新发起。若仍失败，请反馈版本号和错误码，勿发送授权链接或密钥。",
            20003 | 20004 | 20065 => "本次授权码已失效，请从桌面应用重新授权，不要刷新回调页。",
            20071 => "本次回调地址与授权时不一致，请核对配置清单中的回调地址。",
            20010 => "请切换到所选应用对应的飞书企业身份。",
            9499 => "请留意后续检查结果，若持续失败请核对飞书接口日志。",
            230020 => "飞书限制了请求频率，请稍后再试。",
            230001 => "检查搜索过滤条件和接口可用性。",
            _ => "请核对应用配置及授权范围。",
        };
        return Err(ApiError {
            message: format!("{action}失败（{code}）。{hint}"),
            transient: code == 230020,
            query_only: (status.is_success() || status.as_u16() == 400)
                && matches!(code, 9499 | 230001),
        });
    }
    Ok(obj)
}
impl Api {
    pub fn new() -> Result<Self> {
        let http = Client::builder()
            .https_only(true)
            .retry(reqwest::retry::never())
            .timeout(Duration::from_secs(12))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|_| "无法建立 HTTPS 客户端。")?;
        Ok(Self {
            http,
            switching: None,
            api: "https://open.feishu.cn/open-apis".into(),
        })
    }
    fn exchange(&self, app: &App, fields: &[(&str, &str)]) -> std::result::Result<Value, ApiError> {
        let mut form = std::collections::BTreeMap::from([
            ("client_id", app.id.as_str()),
            ("client_secret", app.secret.as_str()),
        ]);
        form.extend(fields.iter().copied());
        // Feishu's v1 authorize documentation pairs S256 with the v2 JSON
        // endpoint. Never retry a single-use grant against another endpoint.
        let endpoint = format!("{}/authen/v2/oauth/token", self.api);
        decode_response(self.http.post(endpoint).json(&form), "用户授权")
    }
    pub fn login(&self, app: App, code: &str, verifier: &str) -> Result<Account> {
        let started = Started::now();
        let v = self
            .exchange(
                &app,
                &[
                    ("grant_type", "authorization_code"),
                    ("redirect_uri", oauth::REDIRECT),
                    ("code", code),
                    ("code_verifier", verifier),
                ],
            )
            .map_err(|e| e.message)?;
        let access = field(&v, "access_token")?.to_owned();
        let info = self.identity(&access)?;
        let data = &info["data"];
        Ok(Account {
            app,
            id: field(data, "open_id")?.to_string(),
            tenant: field(data, "tenant_key")?.to_string(),
            name: field(data, "name")?.to_string(),
            access,
            refresh: field(&v, "refresh_token").ok().map(String::from),
            expires: deadline(&v, started)?,
            refresh_until: refresh_time(&v),
            cutoff: None,
            connected_tenant: None,
        })
    }
    fn identity(&self, access: &str) -> Result<Value> {
        decode(
            self.http
                .get(format!("{}/authen/v1/user_info", self.api))
                .bearer_auth(access),
            "核对身份",
        )
    }
    pub fn renew(&self, account: &mut Account) -> Result<()> {
        let token = account
            .refresh
            .as_deref()
            .ok_or("没有可用的刷新凭据，请重新连接并核对 offline_access。")?;
        let started = Started::now();
        let outcome = self.exchange(
            &account.app,
            &[("grant_type", "refresh_token"), ("refresh_token", token)],
        );
        let v = match outcome {
            Ok(v) => v,
            Err(e) => {
                if !e.transient {
                    account.refresh = None;
                }
                return Err(e.message);
            }
        };
        account.refresh_until = refresh_time(&v);
        account.refresh = field(&v, "refresh_token").ok().map(String::from);
        if account.refresh.is_none() {
            return Err("续期未返回新凭据，请重新授权并确认 offline_access。".into());
        }
        let access = field(&v, "access_token")?;
        let info = self.identity(access)?;
        if field(&info["data"], "open_id")? != account.id
            || field(&info["data"], "tenant_key")? != account.tenant
        {
            account.refresh = None;
            return Err("续期后身份不一致，请重新连接。".into());
        }
        account.expires = deadline(&v, started)?;
        account.access = access.into();
        Ok(())
    }
    pub fn scopes(&self, app: &App, apply: bool) -> Result<Vec<String>> {
        let token = decode(
            self.http
                .post(format!("{}/auth/v3/tenant_access_token/internal", self.api))
                .json(&json!({"app_id":app.id,"app_secret":app.secret})),
            "获取应用授权",
        )?;
        let path = format!("{}/application/v6/scopes", self.api);
        let req = if apply {
            self.http.post(format!("{path}/apply"))
        } else {
            self.http.get(path)
        };
        let obj = decode(
            req.bearer_auth(field(&token, "tenant_access_token")?),
            "应用权限",
        )?;
        if apply {
            return Ok(vec![]);
        }
        Ok(obj["data"]["scopes"]
            .as_array()
            .ok_or("权限清单缺失")?
            .iter()
            .filter(|s| s["grant_status"] == 1)
            .filter_map(|s| s["scope_name"].as_str().map(str::to_string))
            .collect())
    }
    pub fn send_if(
        &self,
        to: &Account,
        text: &str,
        uuid: &str,
        allowed: impl Fn() -> bool,
    ) -> Result<()> {
        self.send_card(to, crate::cards::message(text), uuid, allowed)
    }
    pub fn send_card(
        &self,
        to: &Account,
        card: Value,
        uuid: &str,
        allowed: impl Fn() -> bool,
    ) -> Result<()> {
        let pending = || {
            self.switching
                .as_ref()
                .is_some_and(|v| v.load(std::sync::atomic::Ordering::Acquire) > 0)
        };
        let blocked = || {
            pending() || !allowed() || to.cutoff.is_some_and(|end| Utc::now().timestamp() >= end)
        };
        if blocked() {
            return Err(DEFERRED.into());
        }
        let token = decode(
            self.http
                .post(format!("{}/auth/v3/tenant_access_token/internal", self.api))
                .json(&json!({"app_id":to.app.id,"app_secret":to.app.secret})),
            "获取目标机器人凭据",
        )
        .map_err(|e| format!("{NOT_SUBMITTED}{e}"))?;
        let access =
            field(&token, "tenant_access_token").map_err(|e| format!("{NOT_SUBMITTED}{e}"))?;
        let body = json!({"receive_id":to.id,"msg_type":"interactive","content":card.to_string(),"uuid":uuid});
        if blocked() {
            return Err(DEFERRED.into());
        }
        let response = decode(
            self.http
                .post(format!(
                    "{}/im/v1/messages?receive_id_type=open_id",
                    self.api
                ))
                .bearer_auth(access)
                .json(&body),
            "机器人投递",
        )?;
        field(&response["data"], "message_id")?;
        Ok(())
    }
    pub(crate) fn primary(&self, a: &Account) -> Result<String> {
        let obj = decode(
            self.http
                .post(format!("{}/calendar/v4/calendars/primary", self.api))
                .query(&[("user_id_type", "open_id")])
                .bearer_auth(&a.access)
                .json(&json!({})),
            "读取主日历",
        )?;
        let rows = obj["data"]["calendars"]
            .as_array()
            .ok_or("主日历信息缺失。")?;
        let row = rows
            .iter()
            .find(|v| {
                v["user_id"] == a.id
                    && v["calendar"]["type"] == "primary"
                    && v["calendar"]["is_deleted"] != true
                    && v["calendar"]["is_third_party"] != true
            })
            .ok_or("未找到当前身份的飞书主日历。")?;
        let id = field(&row["calendar"], "calendar_id")?;
        if id.len() > 256
            || !id
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"_.@-".contains(&c))
            || !id.contains('@')
        {
            return Err("主日历标识异常。".into());
        }
        Ok(id.to_owned())
    }
    pub(crate) fn instances(&self, a: &Account, id: &str, lo: i64, hi: i64) -> Result<Vec<Value>> {
        let data = decode(
            self.http
                .get(format!(
                    "{}/calendar/v4/calendars/{id}/events/instance_view",
                    self.api
                ))
                .bearer_auth(&a.access)
                .query(&[("start_time", lo.to_string()), ("end_time", hi.to_string())]),
            "读取日程",
        )?;
        if data["data"]["has_more"] == true {
            return Err("日程列表不完整，请稍后复核。".into());
        }
        data["data"]["items"]
            .as_array()
            .cloned()
            .ok_or_else(|| "日程列表缺失。".into())
    }
    #[cfg(test)]
    pub fn probe(
        &self,
        account: &mut Account,
        since: DateTime<Utc>,
        marker: &str,
        group: bool,
        keyword: bool,
    ) -> Result<Counts> {
        self.probe_scope(account, since, marker, group, keyword, false)
    }

    pub fn probe_scope(
        &self,
        account: &mut Account,
        since: DateTime<Utc>,
        marker: &str,
        group: bool,
        keyword: bool,
        allow_external_group: bool,
    ) -> Result<Counts> {
        if account.needs_refresh() {
            self.renew(account)?
        }
        let end = Utc::now();
        if end.timestamp() <= since.timestamp() {
            return Err("请等待测试消息产生后再检查。".into());
        }
        let mut counts = Counts::default();
        let mut seen = HashSet::new();
        let mut page = String::new();
        for _ in 0..4 {
            let data = self.search_page(
                account,
                (since, end),
                group,
                keyword.then_some(marker),
                &page,
            )?;
            if data["notice"].as_str().is_some_and(|s| !s.is_empty()) {
                counts.partial = true
            }
            let items = data["items"]
                .as_array()
                .ok_or("搜索响应中没有候选列表，无法判断覆盖范围。")?;
            for item in items {
                let meta = &item["meta_data"];
                let id = field(meta, "message_id")?;
                if !valid_id(id) {
                    return Err("搜索结果中的消息标识无效。".into());
                }
                if meta["is_p2p_chat"].as_bool() != Some(!group) {
                    counts.partial = true;
                    continue;
                }
                if meta["from_id"] == account.id || !seen.insert(id.to_owned()) {
                    continue;
                }
                if counts.checked >= 20 {
                    counts.partial = true;
                    return Ok(counts);
                }
                let msg = self.detail(account, id)?;
                counts.checked += 1;
                if eligible_with_scope(
                    &msg,
                    account,
                    group,
                    marker,
                    since.timestamp_millis(),
                    end.timestamp_millis(),
                    allow_external_group,
                ) {
                    if group {
                        if let Ok(room) = field(&msg, "chat_id") {
                            counts.rooms.insert(room.to_owned());
                        }
                        counts.at += 1
                    } else {
                        counts.dm += 1
                    }
                }
            }
            match data["has_more"].as_bool() {
                Some(false) => return Ok(counts),
                Some(true) => page = field(&data, "page_token")?.to_owned(),
                None => return Err("缺少分页信息，未判定搜索完成。".into()),
            }
        }
        counts.partial = true;
        Ok(counts)
    }
    pub(crate) fn search_page(
        &self,
        account: &Account,
        range: (DateTime<Utc>, DateTime<Utc>),
        group: bool,
        keyword: Option<&str>,
        page: &str,
    ) -> Result<Value> {
        self.search_filtered(account, range, group, keyword, page, true)
            .map_err(|e| e.message)
    }
    pub(crate) fn search_filtered(
        &self,
        account: &Account,
        range: (DateTime<Utc>, DateTime<Utc>),
        group: bool,
        keyword: Option<&str>,
        page: &str,
        mentions_only: bool,
    ) -> std::result::Result<Value, ApiError> {
        let (since, end) = range;
        let mut filter = json!({"chat_type":if group{"group"}else{"p2p"},"from_types":["user"],"time_range":{"start_time":since.to_rfc3339_opts(SecondsFormat::Secs,true),"end_time":end.to_rfc3339_opts(SecondsFormat::Secs,true)}});
        if group && mentions_only {
            filter["is_at_me"] = json!(true)
        }
        let mut body = json!({"filter":filter});
        if let Some(marker) = keyword {
            body["query"] = json!(marker)
        }
        let mut req = self
            .http
            .post(format!("{}/im/v1/messages/search", self.api))
            .query(&[("page_size", "30"), ("user_id_type", "open_id")]);
        if !page.is_empty() {
            req = req.query(&[("page_token", &page)])
        }
        let response = decode_response(req.bearer_auth(&account.access).json(&body), "消息搜索")?;
        let data = &response["data"];

        Ok(data.clone())
    }
    pub(crate) fn history(
        &self,
        account: &Account,
        room: &str,
        start: i64,
        end: i64,
    ) -> Result<Value> {
        let data = decode(
            self.http
                .get(format!("{}/im/v1/messages", self.api))
                .bearer_auth(&account.access)
                .query(&[
                    ("container_id_type", "chat"),
                    ("container_id", room),
                    ("start_time", &(start / 1000).to_string()),
                    ("end_time", &((end + 999) / 1000).to_string()),
                    ("sort_type", "ByCreateTimeDesc"),
                    ("page_size", "50"),
                    ("user_id_type", "open_id"),
                ]),
            "近期私聊复核",
        )?;
        Ok(data["data"].clone())
    }
    pub(crate) fn detail(&self, account: &Account, id: &str) -> Result<Value> {
        if !valid_id(id) {
            return Err("无效消息标识。".into());
        }
        let details = decode(
            self.http
                .get(format!("{}/im/v1/messages/{id}", self.api))
                .query(&[("user_id_type", "open_id")])
                .bearer_auth(&account.access),
            "读取消息详情",
        )?;
        let msg = details["data"]["items"]
            .as_array()
            .and_then(|items| items.iter().find(|m| m["message_id"] == id))
            .ok_or("未取得对应消息，无法确认详情。")?;
        Ok(msg.clone())
    }
}
// Only a missing or unusable individual item is isolated. Transport,
// quota, identity and permission errors still use the route backoff.
pub(crate) fn isolated_detail_error(e: &str) -> bool {
    e == "未取得对应消息，无法确认详情。"
}
pub(crate) fn valid_id(id: &str) -> bool {
    id.starts_with("om_")
        && id.len() <= 180
        && id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
}
fn deadline(v: &Value, started: Started) -> Result<Lifetime> {
    let secs = v["expires_in"]
        .as_u64()
        .filter(|x| *x > 0 && *x <= 31_536_000)
        .ok_or("用户令牌有效期异常。")?;
    Ok(Lifetime::new(
        started,
        Duration::from_secs(secs.saturating_sub(60)),
    ))
}
#[cfg(test)]
fn eligible(m: &Value, a: &Account, group: bool, marker: &str, lo: i64, hi: i64) -> bool {
    eligible_with_scope(m, a, group, marker, lo, hi, false)
}
fn eligible_with_scope(
    m: &Value,
    a: &Account,
    group: bool,
    marker: &str,
    lo: i64,
    hi: i64,
    allow_external_group: bool,
) -> bool {
    if !inbound_with_scope(
        m,
        a,
        group,
        lo,
        hi,
        a.connected_tenant.as_deref(),
        allow_external_group && group,
    ) || m["msg_type"] != "text"
    {
        return false;
    }
    text(m).is_some_and(|t| t.split_whitespace().any(|word| word == marker))
}
#[cfg(test)]
pub(crate) fn inbound_with_tenant(
    m: &Value,
    a: &Account,
    group: bool,
    lo: i64,
    hi: i64,
    connected_tenant: Option<&str>,
) -> bool {
    inbound_with_scope(m, a, group, lo, hi, connected_tenant, false)
}

/// Applies the inbound safety checks and optionally permits messages from an
/// externally owned group. The default path remains strict for legacy rules.
pub(crate) fn inbound_with_scope(
    m: &Value,
    a: &Account,
    group: bool,
    lo: i64,
    hi: i64,
    connected_tenant: Option<&str>,
    allow_external_group: bool,
) -> bool {
    inbound_filtered(
        m,
        a,
        group,
        lo,
        hi,
        connected_tenant,
        allow_external_group,
        true,
    )
}
pub(crate) fn mentions_me(m: &Value, a: &Account) -> bool {
    m["mentions"].as_array().is_some_and(|list| {
        list.iter()
            .any(|x| x["id_type"] == "open_id" && x["id"] == a.id)
    })
}
pub(crate) fn inbound_filtered(
    m: &Value,
    a: &Account,
    group: bool,
    lo: i64,
    hi: i64,
    connected_tenant: Option<&str>,
    allow_external_group: bool,
    mentions_only: bool,
) -> bool {
    let s = &m["sender"];
    let time = m["create_time"]
        .as_str()
        .and_then(|t| t.parse::<i64>().ok());
    if m["deleted"] != false
        || [
            "is_recalled",
            "is_restricted",
            "is_confidential",
            "is_secret",
            "is_encrypted",
            "is_burned",
        ]
        .iter()
        .any(|key| m[*key] == true)
        || m["can_forward"] == false
        || m["thread_id"].as_str().is_some_and(|s| !s.is_empty())
        || s["sender_type"] != "user"
        || s["id_type"] != "open_id"
        || (if group {
            !allow_external_group && (m["is_external"] == true || s["tenant_key"] != a.tenant)
        } else {
            let connected = connected_tenant.is_some_and(|tenant| s["tenant_key"] == tenant);
            s["tenant_key"] != a.tenant && !connected || m["is_external"] == true && !connected
        })
        || !s["id"].as_str().is_some_and(|x| !x.is_empty() && x != a.id)
        || !time.is_some_and(|t| (lo..hi).contains(&t))
    {
        return false;
    }
    !group || !mentions_only || mentions_me(m, a)
}
pub(crate) fn text(m: &Value) -> Option<String> {
    let content: Value = serde_json::from_str(m["body"]["content"].as_str()?).ok()?;
    Some(content["text"].as_str()?.to_owned())
}
impl Account {
    pub fn needs_refresh(&self) -> bool {
        self.expires.expired()
    }
    pub fn generation(&self) -> Option<String> {
        self.refresh.clone()
    }
    pub fn renewable(&self) -> bool {
        self.refresh.is_some()
    }
}
pub fn uuid() -> String {
    Uuid::new_v4().to_string()
}

#[cfg(test)]
mod tests;
