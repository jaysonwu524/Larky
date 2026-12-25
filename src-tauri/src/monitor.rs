//! The scheduler owns one cursor per direction. Only IDs survive a scan in memory.
use super::*;
use feishu::{field, valid_id};
use regex::Regex;
use serde_json::Value;
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    sync::LazyLock,
};
use unicode_segmentation::UnicodeSegmentation;

#[derive(Default, Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    #[default]
    Count,
    Preview,
    Digest,
    Summary,
}

#[derive(Debug, Deserialize, Serialize, Clone, Copy, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    /// Absolute deadline for a one-day run, preserved across pause and restart.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<i64>,
    #[serde(default)]
    pub target: Option<usize>,
    #[serde(default)]
    pub also: u16,
    pub enabled: bool,
    pub dm: bool,
    pub group: bool,
    /// Allow an explicitly confirmed group to include external tenants and members.
    #[serde(default)]
    pub external: bool,
    pub mode: Mode,
    #[serde(default = "standard_interval")]
    pub interval: u16,
    #[serde(default)]
    pub quiet: Option<[u16; 2]>,
    #[serde(default = "all_days")]
    pub days: u8,
    #[serde(default)]
    pub verify: bool,
    #[serde(default)]
    pub separate: bool,
    #[serde(default)]
    pub calendar: Option<calendar::Plan>,
}
#[derive(Default, Serialize, Clone)]
pub struct Stats {
    pub uncovered: Option<[i64; 2]>,
    pub scan: Option<Scan>,
    pub calendar_sent: usize,
    pub calendar_error: String,
    pub calendar_checked: Option<i64>,
    pub recovered: usize,
    pub limited: bool,
    pub pending: usize,
    pub expired: usize,
    pub incomplete: usize,
    pub checked: Option<i64>,
    pub last_success: Option<i64>,
    pub last_issue: Option<i64>,
    pub delivered: Option<i64>,
    pub sent: usize,
    pub messages: usize,
    pub filtered: usize,
    pub errors: usize,
    pub message: String,
    pub warning: bool,
    pub gap: bool,
}
fn all_days() -> u8 {
    127
}
fn standard_interval() -> u16 {
    30
}
impl Default for Rule {
    fn default() -> Self {
        Self {
            until: None,
            target: None,
            also: 0,
            enabled: false,
            dm: false,
            group: false,
            external: false,
            mode: Mode::Count,
            interval: standard_interval(),
            quiet: None,
            days: 127,
            verify: false,
            separate: false,
            calendar: None,
        }
    }
}
impl Rule {
    pub fn valid(self) -> bool {
        self.calendar.is_none_or(|c| c.valid())
            && matches!(self.interval, 15 | 30 | 60 | 120)
            && (1..=127).contains(&self.days)
            && (!self.verify || self.dm)
            && (!self.external || self.group)
            && self
                .quiet
                .is_none_or(|[a, b]| a < 1440 && b < 1440 && a != b)
    }
    fn muted_local(self, day: u8, minute: u16) -> bool {
        let Some([a, b]) = self.quiet else {
            return false;
        };
        let start_day = if a > b && minute < b {
            (day + 6) % 7
        } else {
            day
        };
        let in_window = if a < b {
            minute >= a && minute < b
        } else {
            minute >= a || minute < b
        };
        in_window && (self.days & (1 << start_day)) != 0
    }
    pub fn expired(self, ms: i64) -> bool {
        self.until
            .is_some_and(|end| ms >= end || end.saturating_sub(ms) > 86_400_000)
    }
    pub fn muted(self, ms: i64) -> bool {
        // Historical candidates are compared to their own timestamps by the
        // scanner. The sender also checks the current time before submission.
        if self.expired(ms) {
            return true;
        }
        use chrono::{Datelike, Timelike};
        if self.quiet.is_none() {
            return false;
        }
        let Some(t) = DateTime::from_timestamp_millis(ms) else {
            return true;
        };
        let t = t.with_timezone(&chrono::Local);
        self.muted_local(
            t.weekday().num_days_from_monday() as u8,
            (t.hour() * 60 + t.minute()) as u16,
        )
    }
}
#[derive(Clone, Serialize)]
pub struct Event {
    pub delivery: String,
    pub calendar: usize,
    pub uncovered: Option<[i64; 2]>,
    pub scan: Option<Scan>,
    pub incomplete: usize,
    pub target: Option<usize>,
    pub at: i64,
    pub message: String,
    pub warning: bool,
    pub messages: usize,
    pub sent: usize,
    pub filtered: usize,
    pub recovered: usize,
}
#[derive(Default, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Filter {
    #[default]
    Mention,
    All,
    Off,
    Keywords(Vec<String>),
}
impl Filter {
    pub fn valid(&self) -> bool {
        match self {
            Self::Keywords(words) => {
                (1..=6).contains(&words.len())
                    && words.iter().all(|s| {
                        !s.trim().is_empty()
                            && s.chars().count() <= 20
                            && !s.chars().any(char::is_control)
                    })
            }
            _ => true,
        }
    }
    pub fn broad(&self) -> bool {
        matches!(self, Self::Keywords(_) | Self::All)
    }
    fn accepts(&self, m: &Value, a: &Account) -> bool {
        match self {
            Self::Off => false,
            Self::Mention => feishu::mentions_me(m, a),
            Self::All => true,
            Self::Keywords(words) => {
                m["msg_type"] == "text"
                    && feishu::text(m).is_some_and(|s| {
                        let lower = s.to_lowercase();
                        words.iter().any(|w| lower.contains(&w.to_lowercase()))
                    })
            }
        }
    }
}
// Only aggregate counts reach the UI. Search cursors are local to a route and query.
#[derive(Default, Clone, Serialize)]
pub struct Scan {
    pages: usize,
    continued: usize,
    queued: usize,
    history: usize,
    repeated: usize,
    remaining: usize,
    paging: bool,
    overflow: bool,
    history_limited: bool,
    interrupted: bool,
}
impl Scan {
    pub(crate) fn has_recovery(&self) -> bool {
        self.paging || self.continued > 0 || self.history > 0 || self.remaining > 0
    }
    pub(crate) fn diagnostic(&self) -> String {
        format!(
            "页 {} 续查 {} 候选 {} 历史新增 {} 重复 {} 剩余 {} 分页 {} 溢出 {} 复核受限 {} 中断 {}",
            self.pages,
            self.continued,
            self.queued,
            self.history,
            self.repeated,
            self.remaining,
            self.paging,
            self.overflow,
            self.history_limited,
            self.interrupted
        )
    }
}
struct Resume {
    range: (DateTime<Utc>, DateTime<Utc>),
    page: String,
    mentions_only: bool,
}
// At most one numeric bucket per second and destination. This is independent
// of the 100 most recent detail rows and never goes to the credential store.
#[derive(Default, Serialize, Clone)]
pub struct Totals {
    pub checks: usize,
    pub messages: usize,
    pub cards: usize,
    pub calendar: usize,
    pub recovered: usize,
    pub warnings: usize,
    pub gaps: usize,
    // Export-only counters. Never keep individual message or room identifiers here.
    #[serde(skip)]
    pub filtered: usize,
    #[serde(skip)]
    pub repeated: usize,
    #[serde(skip)]
    pub history_limited: usize,
    #[serde(skip)]
    pub uncovered_ms: i64,
}
impl Totals {
    pub(crate) fn add(&mut self, other: &Self) {
        self.checks += other.checks;
        self.messages += other.messages;
        self.cards += other.cards;
        self.calendar += other.calendar;
        self.recovered += other.recovered;
        self.warnings += other.warnings;
        self.gaps += other.gaps;
        self.filtered += other.filtered;
        self.repeated += other.repeated;
        self.history_limited += other.history_limited;
        self.uncovered_ms += other.uncovered_ms;
    }
}

#[derive(Serialize)]
pub struct Summary {
    pub target: Option<usize>,
    pub first: i64,
    pub last: i64,
    #[serde(flatten)]
    pub counts: Totals,
}
#[derive(Default)]
pub struct Route {
    excerpt_after: i64,
    outcomes: Vec<&'static str>,
    resume: [Option<Resume>; 2],
    pub focus: work::Focus,
    pub(crate) destination: Option<usize>,
    pub(crate) agenda: calendar::Agenda,
    pub alias: String,
    pub paused: bool,
    pub log: std::collections::VecDeque<Event>,
    day: BTreeMap<(i64, Option<usize>), Totals>,
    pub(crate) preview: Option<review::Preview>,
    pub(crate) recent: HashMap<String, i64>,
    pub rule: Rule,
    pub groups: BTreeMap<String, bool>,
    pub filters: BTreeMap<String, Filter>,
    pub stats: Stats,
    pub(crate) start: i64,
    cursor: i64,
    due: i64,
    pub(crate) seen: HashMap<String, i64>,
    pending: std::collections::VecDeque<Pending>,
    pub(crate) failures: u32,
}
// Only identifiers are retained. Re-read current details under the same route
// before delivery, even when search has stopped returning this candidate.
#[derive(Clone)]
struct Pending {
    id: String,
    room: String,
    group: bool,
    discovered: i64,
    failed: bool,
}
struct Item {
    media: Option<&'static str>,
    id: String,
    at: i64,
    snippet: Option<String>,
    recovered: bool,
}
static HIDE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
    r"(?i)https?://\S+|www\.\S+|[a-z0-9_.+-]+@[a-z0-9.-]+|[a-z0-9-]+\.[a-z]{2,}\S*|@\S+|[a-z0-9_+/=-]{20,}|(?:\d[ .()-]*){6,}|(?:验证码|动态码|校验码|密码|密钥|口令|password|token|secret|otp|pin)\s*[:：是为]?\s*\S+"
).unwrap()
});

pub(crate) fn redact(text: &str) -> String {
    static IDS: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)(?:ou|oc|om|cli|sk)[_-][a-z0-9_-]+|(?:api[ _-]?key|authorization|bearer)\s*[:：=]?\s*(?:(?:bearer|basic)\s+)?[^\s]+").unwrap()
    });
    HIDE.replace_all(&IDS.replace_all(text, "[已隐藏]"), "[已隐藏]")
        .into_owned()
}
fn media_type(m: &Value) -> Option<&'static str> {
    match m["msg_type"].as_str()? {
        "image" => Some("图片"),
        "file" => Some("文件"),
        "audio" => Some("语音"),
        "media" => Some("视频"),
        _ => None,
    }
}
// Feishu post nodes can carry links, mentions, image keys or arbitrary
// metadata. Read only visible title and plain text runs from one locale.
fn post_text(m: &Value) -> Option<String> {
    let content: Value = serde_json::from_str(m["body"]["content"].as_str()?).ok()?;
    let post = if content["content"].is_array() {
        &content
    } else {
        ["zh_cn", "en_us", "ja_jp"]
            .iter()
            .find_map(|lang| content.get(*lang).filter(|p| p["content"].is_array()))?
    };
    let mut text = post["title"].as_str().unwrap_or("").to_owned();
    for line in post["content"].as_array()? {
        text.push(' ');
        for node in line.as_array()? {
            if node["tag"] == "text" {
                text.push_str(node["text"].as_str().unwrap_or(""));
            } else {
                text.push(' ');
            }
        }
    }
    Some(text)
}
fn excerpt(m: &Value, mode: Mode) -> Option<String> {
    if mode == Mode::Preview && m["msg_type"] == "post" {
        return clean_text(&post_text(m)?, 80);
    }
    if mode == Mode::Count || m["msg_type"] != "text" {
        return None;
    }
    let text = feishu::text(m)?;
    let max = match mode {
        Mode::Digest => 48,
        Mode::Summary => 480,
        _ => 80,
    };
    clean_text(&text, max)
}
pub(crate) fn clean_text(text: &str, max: usize) -> Option<String> {
    let clean:String=text.chars().filter(|c| !matches!(*c,'\u{200b}'..='\u{200f}'|'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'|'\u{feff}')).map(|c|if c.is_control(){' '}else{c}).collect();
    let redacted = redact(&clean);
    let s = redacted
        .replace(['<', '>', '@', '＠'], " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if s.is_empty() {
        return None;
    }
    let mut out = String::new();
    for (i, g) in s.graphemes(true).enumerate() {
        if i >= max || out.len() + g.len() > 360 {
            out.push('…');
            break;
        }
        out.push_str(g)
    }
    Some(out)
}
fn render(idx: usize, alias: &str, group: bool, mode: Mode, items: &[Item]) -> String {
    let n = items.len();
    let source = if alias.trim().is_empty() {
        format!("账号 {}", letter(idx))
    } else {
        alias.trim().to_owned()
    };
    let mut out = format!(
        "Larky · {source}\n{} 条新{}",
        n,
        if group { "群内 @我" } else { "私聊" }
    );
    match mode {
        Mode::Count => {}
        Mode::Summary => {
            let mut phrases = Vec::new();
            for item in items {
                for line in item
                    .snippet
                    .as_deref()
                    .unwrap_or_default()
                    .split_inclusive(['。', '；', '！', '？', '!', '?'])
                {
                    let t = line.trim();
                    if t.is_empty() || t == "[已隐藏]" {
                        continue;
                    }
                    let score = [
                        "请", "需要", "确认", "务必", "截止", "完成", "安排", "紧急", "决定",
                        "取消", "改到", "明天", "今天", "周", "?", "？", "deadline", "please",
                    ]
                    .iter()
                    .filter(|w| t.contains(**w))
                    .count()
                        + usize::from(t.contains(':') && t.chars().any(|c| c.is_ascii_digit()));
                    let phrase = t.graphemes(true).take(60).collect::<String>();
                    if !phrases.iter().any(|(_, _, s)| s == &phrase) {
                        phrases.push((score, phrases.len(), phrase));
                    }
                }
            }
            phrases.sort_by_key(|(score, i, _)| std::cmp::Reverse((*score, *i)));
            phrases.truncate(3);
            phrases.sort_by_key(|(_, i, _)| *i);
            if !phrases.is_empty() {
                out.push_str("\n重点摘录")
            }
            for (_, _, phrase) in phrases {
                out.push_str(&format!("\n• {phrase}"))
            }
        }
        Mode::Preview => {
            // Only inspect messages revalidated for this delivery and conversation.
            match items.iter().rev().find_map(|m| m.snippet.as_deref()) {
                Some(text) => out += &format!("\n{text}"),
                None => {
                    if let Some(kind) = items.iter().rev().find_map(|item| item.media) {
                        out += &format!("\n[{kind}] ");
                    } else {
                        out.push('\n');
                    }
                    out.push_str("本次没有可预览的文字，请在飞书中查看。");
                }
            }
        }
        Mode::Digest => {
            for (i, item) in items.iter().enumerate() {
                if i > 0 && i + 2 < n {
                    if i == 1 {
                        out += &format!("\n… 省略 {} 条", n - 3)
                    }
                    continue;
                }
                out += &format!(
                    "\n{} · {}",
                    i + 1,
                    item.snippet.as_deref().unwrap_or("[仅计数]")
                )
            }
        }
    }
    out
}
pub fn sample(mode: Mode, group: bool, idx: usize) -> Value {
    let item = Item {
        id: String::new(),
        at: 0,
        recovered: false,
        media: None,
        snippet: Some("请在午前确认周五的评审时间。".into()),
    };
    cards::notification(&render(idx, "模拟测试", group, mode, &[item]), idx, mode)
}
fn active(stop: &AtomicBool) -> Result<()> {
    if stop.load(Ordering::Acquire) {
        Err("已停止。".into())
    } else {
        Ok(())
    }
}
impl Route {
    pub fn filter(&self, room: &str) -> &Filter {
        self.filters.get(room).unwrap_or(&Filter::Mention)
    }
    pub fn accepts(
        &self,
        m: &Value,
        src: &Account,
        group: bool,
        room: &str,
        lo: i64,
        hi: i64,
    ) -> bool {
        if group && (!self.groups.contains_key(room) || !self.filter(room).accepts(m, src)) {
            return false;
        }
        allow_for_rule(m, src, group, room, lo, hi, self.permits_external(room))
    }
    pub fn permits_external(&self, room: &str) -> bool {
        self.rule.external && self.groups.get(room) == Some(&true)
    }
    pub fn next(&self) -> Option<i64> {
        self.rule.enabled.then_some(self.due)
    }
    pub fn summary(&self, now: i64) -> Vec<Summary> {
        self.rollup(now, false)
    }
    pub(crate) fn hourly(&self, now: i64) -> Vec<Summary> {
        self.rollup(now, true)
    }
    fn rollup(&self, now: i64, hourly: bool) -> Vec<Summary> {
        let end = now.div_euclid(1000);
        let mut rows = BTreeMap::new();
        for (&(sec, target), counts) in self
            .day
            .range((end - 86399, None)..=(end, Some(usize::MAX)))
        {
            let hour = if hourly { sec.div_euclid(3600) } else { 0 };
            let row = rows.entry((hour, target)).or_insert_with(|| Summary {
                target,
                first: sec * 1000,
                last: sec * 1000,
                counts: Totals::default(),
            });
            row.last = sec * 1000;
            row.counts.add(counts);
        }
        rows.into_values().collect()
    }
    pub fn clear_history(&mut self) {
        self.day.clear();
        self.log.clear();
    }
    pub fn forget_target(&mut self, i: usize) {
        self.day.retain(|(_, target), _| *target != Some(i));
        self.log.retain(|e| e.target != Some(i));
        if self.destination == Some(i) {
            self.destination = None;
        }
    }
    fn push_event(&mut self, event: Event, check: bool) {
        if check || event.sent != 0 || event.warning {
            let sec = event.at.div_euclid(1000);
            while self
                .day
                .first_key_value()
                .is_some_and(|(&(t, _), _)| t <= sec - 86400)
            {
                self.day.pop_first();
            }
            // A wall-clock rollback must not resurrect future activity.
            while self
                .day
                .last_key_value()
                .is_some_and(|(&(t, _), _)| t > sec)
            {
                self.day.pop_last();
            }
            self.day
                .entry((sec, event.target))
                .or_default()
                .add(&Totals {
                    checks: usize::from(check),
                    messages: event.messages,
                    cards: event.sent.saturating_sub(event.calendar),
                    calendar: event.calendar,
                    recovered: event.recovered,
                    warnings: usize::from(event.warning),
                    gaps: usize::from(event.uncovered.is_some()),
                    filtered: event.filtered,
                    repeated: event.scan.as_ref().map_or(0, |s| s.repeated),
                    history_limited: usize::from(
                        event.scan.as_ref().is_some_and(|s| s.history_limited),
                    ),
                    uncovered_ms: event.uncovered.map_or(0, |[a, b]| b - a),
                });
        }
        self.log.push_front(event);
        self.log.truncate(100);
    }
    pub(crate) fn record(
        &mut self,
        before: (usize, usize, usize, usize, usize),
        now: i64,
        check: bool,
        previous: Option<[i64; 2]>,
    ) {
        let s = &self.stats;
        // A stalled cursor extends the same gap at every retry. The overview
        // keeps the whole gap, but count only newly uncovered time in the log.
        let uncovered = s.uncovered.filter(|_| check).and_then(|[start, end]| {
            let from = match previous {
                Some([old_start, old_end]) if old_start == start => old_end,
                _ => start,
            };
            (from < end).then_some([from, end])
        });
        let incomplete = if check { s.incomplete } else { 0 };
        let delivery = if check {
            self.outcomes.join(" · ")
        } else if s.sent > before.1 {
            "仅计数（手动复核）".to_owned()
        } else {
            String::new()
        };
        let delivery = if delivery.is_empty() {
            delivery
        } else {
            let label = match self.rule.mode {
                Mode::Count => "仅提醒",
                Mode::Preview => "消息预览",
                Mode::Summary => "重点摘要",
                Mode::Digest => "合并简报",
            };
            format!("设置为{label}，实际投递 {delivery}")
        };
        let event = Event {
            delivery,
            uncovered,
            scan: if check { s.scan.clone() } else { None },
            incomplete,
            target: self.destination.filter(|_| check || s.sent > before.1),
            at: now,
            message: s.message.clone(),
            warning: s.warning || incomplete > 0 || uncovered.is_some(),
            messages: s.messages - before.0,
            sent: s.sent - before.1,
            filtered: s.filtered - before.2,
            recovered: s.recovered - before.3,
            calendar: s.calendar_sent - before.4,
        };
        if event.warning {
            self.stats.last_issue = Some(now);
        }
        self.push_event(event, check);
    }
    pub fn mark(&mut self) {
        let s = &self.stats;
        self.record(
            (s.messages, s.sent, s.filtered, s.recovered, s.calendar_sent),
            Utc::now().timestamp_millis(),
            false,
            None,
        );
    }
    pub fn set(&mut self, rule: Rule, now: i64) {
        self.focus.freeze();
        self.paused = false;
        self.preview = None;
        self.recent.clear();
        self.resume = [None, None];
        self.stats.scan = None;
        self.agenda.reset();
        self.rule = rule;
        self.start = now;
        self.excerpt_after = 0;
        self.cursor = now;
        self.due = now + i64::from(self.rule.interval) * 1000;
        self.seen.clear();
        self.pending.clear();
        self.stats.pending = 0;
        self.destination = None;
        self.failures = 0;
        self.stats = Stats {
            message: if rule.enabled {
                "已开启，等待首次检查"
            } else {
                "已关闭"
            }
            .into(),
            ..Stats::default()
        };
        self.mark();
    }
    // Update cadence in place. Keep the deduplication window, counters and any server backoff.
    pub(crate) fn adjust(&mut self, rule: Rule, now: i64) {
        if self.rule.mode != rule.mode {
            self.excerpt_after = now;
        }
        if self.rule.interval != rule.interval && self.failures == 0 && self.rule.enabled {
            self.due = self.due.min(now + i64::from(rule.interval) * 1000);
        }
        self.rule = rule;
    }
    pub fn suspend(&mut self) {
        if self.rule.enabled {
            let until = self.rule.until;
            self.pause();
            self.rule.until = until;
            self.log.pop_front();
            self.paused = true;
            self.stats.message = "已暂停，恢复后仅检查新消息".into();
            self.mark();
        }
    }
    pub fn check_now(&mut self) {
        if self.failures == 0 {
            self.force_due()
        }
    }
    pub fn pause(&mut self) {
        self.focus.freeze();
        self.agenda.reset();
        self.paused = false;
        self.preview = None;
        self.recent.clear();
        self.resume = [None, None];
        self.stats.scan = None;
        self.stats.warning = false;
        self.rule.enabled = false;
        self.rule.until = None;
        self.stats.incomplete = 0;
        self.stats.message = "已关闭，重新开启时从当前时间开始".into();
        self.seen.clear();
        self.pending.clear();
        self.stats.pending = 0;
        self.mark();
    }
    pub fn finish_if_due(&mut self, now: i64) -> bool {
        if !(self.rule.enabled || self.paused) || !self.rule.expired(now) {
            return false;
        }
        let end = self.rule.until.unwrap();
        let start = end.saturating_sub(86_400_000);
        let mut total = Totals::default();
        // Use the original window even after a delayed wake from sleep.
        for (&(sec, _), bucket) in &self.day {
            if sec >= start.div_euclid(1000) && sec <= end.div_euclid(1000) {
                total.add(bucket);
            }
        }
        self.pause();
        self.log.pop_front();
        self.stats.message = if now < end {
            "系统时间发生变化，限时提醒已关闭。".into()
        } else {
            format!("24 小时已到，提醒已关闭。本次运行保留的记录中，检查 {} 轮，计入 {} 条，消息卡 {} 张，补入 {} 条，异常 {} 次，超出回看 {} 次。",
                total.checks, total.messages, total.cards, total.recovered, total.warnings, total.gaps)
        };
        self.mark();
        true
    }
    pub fn ready(&self, now: i64) -> bool {
        self.rule.enabled
            && !self.rule.expired(now)
            && (now >= self.due
                || now < self.cursor
                || (self.failures == 0
                    && !self.rule.muted(now)
                    && self.agenda.due(now)
                    && self.agenda.reminder().is_some_and(|t| t <= now / 1000)))
    }
    fn window(&mut self, now: i64) -> Result<(DateTime<Utc>, DateTime<Utc>)> {
        if now < self.cursor {
            self.rule.enabled = false;
            return Err("系统时间回拨，已停止。请校时后重新开启。".into());
        }
        if now - self.cursor > 900_000 && (self.rule.dm || self.rule.group) {
            self.stats.gap = true;
            self.stats.uncovered = Some([self.cursor, now - 900_000]);
        }
        let lo = self.start.max(self.cursor - 300_000).max(now - 900_000);
        let before = self.pending.len();
        self.pending.retain(|p| now - p.discovered < 900_000);
        if self.pending.len() < before {
            self.stats.gap = true;
            self.stats.expired += before - self.pending.len();
        }
        self.seen.retain(|_, t| *t >= lo);
        Ok((
            DateTime::from_timestamp_millis(lo).ok_or("时间异常")?,
            DateTime::from_timestamp_millis(now).ok_or("时间异常")?,
        ))
    }
    pub fn poll(
        &mut self,
        api: &impl Source,
        src: &mut Account,
        dst: &Account,
        idx: usize,
        stop: &AtomicBool,
    ) {
        self.poll_at(api, src, dst, idx, stop, Utc::now().timestamp_millis())
    }
    pub(crate) fn poll_at(
        &mut self,
        api: &impl Source,
        src: &mut Account,
        dst: &Account,
        idx: usize,
        stop: &AtomicBool,
        now: i64,
    ) {
        if !self.ready(now) || active(stop).is_err() {
            return;
        }
        self.due = now + i64::from(self.rule.interval) * 1000;
        let s = &self.stats;
        let before = (s.messages, s.sent, s.filtered, s.recovered, s.calendar_sent);
        self.stats.limited = false;
        self.stats.incomplete = 0;
        if self.rule.muted(now) && now >= self.cursor {
            self.focus.freeze();
            self.start = now;
            self.cursor = now;
            self.preview = None;
            self.recent.clear();
            self.resume = [None, None];
            self.stats.scan = None;
            self.seen.clear();
            self.pending.clear();
            self.stats.pending = 0;
            self.stats.warning = false;
            self.stats.checked = None;
            if self.stats.message != "免打扰时段，已跳过检查" {
                self.stats.message = "免打扰时段，已跳过检查".into();
                self.mark();
            }
            return;
        }
        self.stats.scan = None;
        let previous = self.stats.uncovered;
        self.outcomes.clear();
        let result = self.cycle(api, src, dst, idx, stop, now);
        self.pending.retain(|p| !self.seen.contains_key(&p.id));
        self.stats.pending = self.pending.len();
        if let Some(scan) = &mut self.stats.scan {
            scan.remaining = self.pending.len();
            scan.paging = self.resume.iter().any(Option::is_some);
            scan.interrupted = result.is_err();
        }
        // Optional history coverage does not determine the search watermark.
        let history_limited = self.stats.scan.as_ref().is_some_and(|s| s.history_limited);
        let search_limited = self.stats.limited;
        self.stats.limited |= history_limited;
        self.stats.incomplete = self.pending.iter().filter(|p| p.failed).count();
        if active(stop).is_err() && self.rule.enabled {
            if self.stats.sent > before.1 {
                self.stats.message = "暂停前已有卡片获飞书受理".into();
                self.record(before, now, true, previous);
            }
            return;
        }
        match result {
            Ok(more) => {
                let resumed = self.failures > 0;
                self.failures = 0;
                if !more && self.stats.pending == 0 && !search_limited {
                    self.cursor = now;
                    if !history_limited {
                        self.stats.checked = Some(now);
                    }
                }
                self.stats.warning = self.stats.pending > 0
                    || more
                    || self.stats.incomplete > 0
                    || self.stats.limited
                    || !self.stats.calendar_error.is_empty();
                if !self.stats.warning {
                    self.stats.last_success = Some(now);
                }
                self.stats.message = if !self.stats.calendar_error.is_empty() {
                    self.stats.calendar_error.as_str()
                } else if self.stats.incomplete > 0 {
                    "有消息详情未确认，已处理其他消息，将在回看范围内重试。"
                } else if self.resume.iter().any(Option::is_some) {
                    "搜索还有下一页，下轮先查最新消息，再继续上次的搜索。"
                } else if search_limited {
                    "搜索覆盖不完整，已保留可确认的结果。"
                } else if history_limited {
                    "近期私聊复核受限，消息搜索仍在运行。"
                } else if more || self.stats.pending > 0 {
                    "候选较多，下轮继续核对。"
                } else if resumed {
                    "重试成功，已恢复检查"
                } else {
                    "本轮检查完成"
                }
                .into();
            }
            Err(e) if e == feishu::DEFERRED => {
                self.due = now + 1000;
                self.stats.message = e;
            }
            Err(e) => {
                self.stats.errors += 1;
                self.failures = (self.failures + 1).min(4);
                let retry = (30 * (1 << self.failures)).max(i64::from(self.rule.interval));
                self.due = now + 1000 * retry;
                self.stats.warning = true;
                self.stats.message = if self.rule.enabled {
                    format!("{e} {retry} 秒后重试检查。")
                } else {
                    e
                };
            }
        }
        self.record(before, now, true, previous);
    }
    fn defer_detail(&mut self, id: &str) {
        self.stats.errors += 1;
        if let Some(p) = self.pending.iter_mut().find(|p| p.id == id) {
            p.failed = true;
        }
    }
    fn enqueue(&mut self, id: &str, group: bool, room: &str, now: i64) -> bool {
        if self.seen.contains_key(id) || self.pending.iter().any(|p| p.id == id) {
            return false;
        }
        if self.pending.len() >= 300 {
            self.stats.gap = true;
            self.stats.limited = true;
            if let Some(scan) = &mut self.stats.scan {
                scan.overflow = true;
            }
            return false;
        }
        self.pending.push_back(Pending {
            id: id.into(),
            group,
            room: room.into(),
            discovered: now,
            failed: false,
        });
        true
    }
    fn cycle(
        &mut self,
        api: &impl Source,
        src: &mut Account,
        dst: &Account,
        idx: usize,
        stop: &AtomicBool,
        now: i64,
    ) -> Result<bool> {
        // A manual review may have delivered one of these between scans.
        self.pending.retain(|p| !self.seen.contains_key(&p.id));
        let range = self.window(now)?;
        if src.needs_refresh() {
            if let Err(e) = api.renew(src) {
                if !src.renewable() {
                    self.rule.enabled = false;
                }
                return Err(e);
            }
        }
        if !self.focus.held.is_empty() && self.focus.until <= now {
            let held = std::mem::take(&mut self.focus.held);
            let mut dm = 0;
            let mut at = 0;
            let mut recovered = 0;
            let started = Instant::now();
            for (id, ts, group, room, extra) in held {
                if active(stop).is_err()
                    || started.elapsed() > Duration::from_secs(15)
                    || (self.focus.until > 0 && now - self.focus.until > 900000)
                {
                    self.focus.local += 1;
                    continue;
                }
                match api.detail(src, &id) {
                    Ok(m) if self.accepts(&m, src, group, &room, ts, ts + 1) => {
                        if group {
                            at += 1
                        } else {
                            dm += 1
                        };
                        recovered += usize::from(extra);
                    }
                    Ok(_) => self.stats.filtered += 1,
                    Err(_) => self.focus.local += 1,
                }
            }
            if dm + at > 0 {
                if self.rule.muted(Utc::now().timestamp_millis()) || active(stop).is_err() {
                    self.focus.local += dm + at;
                    return Ok(true);
                }
                let source = if self.focus.protected || self.alias.trim().is_empty() {
                    format!("账号 {}", letter(idx))
                } else {
                    self.alias.trim().to_owned()
                };
                let text = format!("Larky · {source}\n会后汇总 · {dm} 条私聊，{at} 条群消息");
                if let Err(e) = api.deliver(dst, &text, stop, self.rule, idx) {
                    if feishu::not_submitted(&e) {
                        self.focus.local += dm + at;
                        return Err(e);
                    }
                    self.rule.enabled = false;
                    return Err(format!("汇总未确认，停止此方向。{e}"));
                }
                self.outcomes.push("仅计数（会后汇总）");
                self.stats.messages += dm + at;
                self.stats.recovered += recovered;
                self.stats.sent += 1;
                self.stats.delivered = Some(Utc::now().timestamp_millis());
            }
        }
        if self.rule.calendar.is_some() {
            let ctx = calendar::CalendarContext {
                src,
                dst,
                idx,
                stop,
                now,
                rule: if self.focus.protected {
                    let mut r = self.rule;
                    if let Some(c) = r.calendar.as_mut() {
                        c.titles = false
                    }
                    r
                } else {
                    self.rule
                },
                alias: (!self.focus.protected).then_some(self.alias.as_str()),
            };
            if let Err(e) = self.agenda.poll(api, ctx, &mut self.stats) {
                if feishu::not_submitted(&e) {
                    return Err(e);
                }
                self.rule.enabled = false;
                return Err(e);
            }
            if !self.rule.dm && !self.rule.group && !self.stats.calendar_error.is_empty() {
                self.due = now + i64::from(self.rule.interval) * 1000;
                self.stats.errors = self.stats.errors.saturating_sub(1);
                return Err(self.stats.calendar_error.clone());
            }
        }
        // Collect both kinds before applying the shared detail budget.
        let mut batches: BTreeMap<(bool, String), Vec<Item>> = BTreeMap::new();
        let mut visited = HashSet::new();
        let mut more = false;
        let mut covered_until = now;
        let mut partial_search = None;
        for group in [false, true] {
            if !(if group { self.rule.group } else { self.rule.dm }) {
                continue;
            }
            self.stats.scan.get_or_insert_with(Scan::default);
            let mentions_only = !group || !self.groups.keys().any(|room| self.filter(room).broad());
            let kind = usize::from(group);
            if self.resume[kind]
                .as_ref()
                .is_some_and(|r| r.mentions_only != mentions_only || r.range.1 <= range.0)
            {
                self.resume[kind] = None;
                self.stats.gap = true;
            }
            // Always fetch a fresh head. If a previous window has unfinished pages,
            // spend the remaining three requests on that exact query and token.
            let mut query = Resume {
                range,
                page: String::new(),
                mentions_only,
            };
            let mut continuing = false;
            for n in 0..4 {
                active(stop)?;
                let data = match api.search(src, query.range, group, &query.page, mentions_only) {
                    Ok(data) => data,
                    // A rejected first-page query need not stall the other chat type.
                    // Keep global backoff for transport, auth and rate-limit failures.
                    Err(e) if n == 0 && self.rule.dm && self.rule.group && e.query_only => {
                        let e = e.message;
                        if partial_search.is_some() {
                            return Err(format!("私聊和群聊搜索均失败。{e}"));
                        }
                        let kind = if group { "群聊" } else { "私聊" };
                        partial_search = Some(format!("{kind}搜索异常。{e}"));
                        break;
                    }
                    Err(e) => {
                        // Do not keep replaying a rejected continuation indefinitely.
                        if continuing {
                            self.stats.gap = true;
                        }
                        return Err(e.message);
                    }
                };
                let scan = self.stats.scan.as_mut().unwrap();
                scan.pages += 1;
                scan.continued += usize::from(continuing);
                if data["notice"].as_str().is_some_and(|s| !s.is_empty()) {
                    return Err("飞书提示搜索结果不完整。".into());
                }
                for row in data["items"].as_array().ok_or("搜索结果缺失。")? {
                    let meta = &row["meta_data"];
                    let id = field(meta, "message_id")?;
                    if !valid_id(id) || meta["is_p2p_chat"].as_bool() != Some(!group) {
                        return Err("会话类型或标识异常。".into());
                    }
                    if meta["from_id"] == src.id {
                        continue;
                    }
                    let room = field(meta, "chat_id")?;
                    if group
                        && (!self.groups.contains_key(room) || *self.filter(room) == Filter::Off)
                    {
                        continue;
                    }
                    if self.seen.contains_key(id) || self.pending.iter().any(|p| p.id == id) {
                        self.stats.scan.as_mut().unwrap().repeated += 1;
                    } else if self.enqueue(id, group, room, now) {
                        self.stats.scan.as_mut().unwrap().queued += 1;
                    }
                }
                let has_more = data["has_more"].as_bool().ok_or("未取得完整分页信息。")?;
                if n == 0 {
                    if let Some(next) = self.resume[kind].take() {
                        // A multi-page live head still needs a fresh scan next cycle.
                        if has_more {
                            more = true;
                            covered_until = covered_until.min(next.range.1.timestamp_millis());
                        }
                        query = next;
                        continuing = true;
                        continue;
                    }
                }
                if !has_more {
                    break;
                }
                let next = field(&data, "page_token")?;
                if next == query.page || next.len() > 4096 || next.is_empty() {
                    self.stats.gap = true;
                    self.stats.limited = true;
                    break;
                }
                query.page = next.to_owned();
                if n == 3 {
                    self.resume[kind] = Some(query);
                    more = true;
                    break;
                }
            }
        }
        // Rotate each attempted candidate to the back. A bad item cannot
        // monopolize the budget or disappear on a later empty search page.
        let total = self.pending.len();
        more |= total > 20;
        for _ in 0..total.min(20) {
            active(stop)?;
            let candidate = self.pending.pop_front().unwrap();
            self.pending.push_back(candidate.clone());
            let Pending {
                id,
                room,
                group,
                failed,
                ..
            } = candidate;
            visited.insert(id.clone());
            let m = match api.detail(src, &id) {
                Ok(m) => m,
                Err(e) if feishu::isolated_detail_error(&e) => {
                    self.defer_detail(&id);
                    continue;
                }
                Err(e) => {
                    self.defer_detail(&id);
                    return Err(e);
                }
            };
            let Some(ts) = m["create_time"]
                .as_str()
                .and_then(|s| s.parse::<i64>().ok())
            else {
                self.defer_detail(&id);
                continue;
            };
            if ts >= now {
                continue;
            }
            if self.rule.muted(ts)
                || !self.accepts(&m, src, group, &room, range.0.timestamp_millis(), now)
            {
                if ts >= range.0.timestamp_millis() {
                    self.stats.filtered += 1;
                } else if failed {
                    self.stats.gap = true;
                    self.stats.expired += 1;
                }
                self.seen.insert(id, ts);
                continue;
            }
            if self.rule.verify && !group && room.starts_with("oc_") {
                self.recent
                    .entry(room.clone())
                    .and_modify(|t| *t = (*t).max(ts))
                    .or_insert(ts);
            }
            batches.entry((group, room)).or_default().push(Item {
                id,
                at: ts,
                media: None,
                snippet: None,
                recovered: failed,
            });
        }
        if self.rule.verify && self.rule.dm {
            let lo = self.start.max(now - 300_000);
            self.recent.retain(|_, t| *t >= lo);
            let mut rooms: Vec<_> = self.recent.iter().map(|(k, t)| (*t, k.clone())).collect();
            rooms.sort_by(|a, b| b.cmp(a));
            if rooms.len() > 3 {
                self.stats.scan.as_mut().unwrap().history_limited = true;
            }
            for (_, room) in rooms.into_iter().take(3) {
                active(stop)?;
                let Ok(data) = api.history(src, &room, lo, now) else {
                    self.stats.scan.as_mut().unwrap().history_limited = true;
                    continue;
                };
                if data["has_more"] != false {
                    self.stats.scan.as_mut().unwrap().history_limited = true;
                }
                let Some(rows) = data["items"].as_array() else {
                    self.stats.scan.as_mut().unwrap().history_limited = true;
                    continue;
                };
                for m in rows {
                    let Some(id) = m["message_id"].as_str().filter(|s| valid_id(s)) else {
                        continue;
                    };
                    if self.seen.contains_key(id)
                        || visited.contains(id)
                        || !allow_for_rule(m, src, false, &room, lo, now, self.rule.external)
                    {
                        continue;
                    }
                    if visited.len() >= 20 {
                        more = true;
                        break;
                    }
                    let Some(at) = m["create_time"]
                        .as_str()
                        .and_then(|v| v.parse::<i64>().ok())
                    else {
                        continue;
                    };
                    if self.rule.muted(at) {
                        continue;
                    }
                    if !self.enqueue(id, false, &room, now) {
                        continue;
                    }
                    self.stats.scan.as_mut().unwrap().history += 1;
                    visited.insert(id.to_owned());
                    batches
                        .entry((false, room.clone()))
                        .or_default()
                        .push(Item {
                            id: id.to_owned(),
                            at,
                            media: None,
                            snippet: None,
                            recovered: true,
                        });
                }
            }
        }
        let mut deliveries = Vec::new();
        for (room, mut items) in batches {
            items.sort_by_key(|x| x.at);
            if self.rule.separate {
                for item in items {
                    deliveries.push((room.clone(), vec![item]));
                }
            } else {
                deliveries.push((room, items));
            }
        }
        deliveries.sort_by_key(|(_, items)| items[0].at);
        for (seq, ((group, room), items)) in deliveries.into_iter().enumerate() {
            if seq >= 5 {
                more = true;
                break;
            }
            if seq > 0 {
                std::thread::sleep(Duration::from_secs(1))
            }
            let mut confirmed = Vec::new();
            let mut priority = false;
            for mut item in items {
                active(stop)?;
                let m = match api.detail(src, &item.id) {
                    Ok(m) => m,
                    Err(e) if feishu::isolated_detail_error(&e) => {
                        self.defer_detail(&item.id);
                        continue;
                    }
                    Err(e) => {
                        self.defer_detail(&item.id);
                        return Err(e);
                    }
                };
                let Some(timestamp) = m["create_time"]
                    .as_str()
                    .and_then(|v| v.parse::<i64>().ok())
                else {
                    self.defer_detail(&item.id);
                    continue;
                };
                if timestamp != item.at
                    || self.rule.muted(item.at)
                    || !self.accepts(&m, src, group, &room, range.0.timestamp_millis(), now)
                {
                    self.stats.filtered += 1;
                    self.seen.insert(item.id, item.at);
                    continue;
                }
                let urgent = self.focus.priority(&m, group, feishu::mentions_me(&m, src));
                if self.focus.until > now && !urgent {
                    self.seen.insert(item.id.clone(), item.at);
                    if self.focus.held.len() < 60 {
                        self.focus.held.push((
                            item.id,
                            item.at,
                            group,
                            room.clone(),
                            item.recovered,
                        ));
                    } else {
                        self.focus.local += 1
                    }
                    continue;
                }
                priority |= urgent;
                if !self.focus.protected && item.at > self.excerpt_after {
                    item.snippet = excerpt(&m, self.rule.mode);
                    if self.rule.mode == Mode::Preview {
                        item.media = media_type(&m);
                    }
                }
                confirmed.push(item);
            }
            if confirmed.is_empty() {
                continue;
            }
            confirmed.sort_by_key(|x| x.at);
            active(stop)?;
            let mut delivery_rule = self.rule;
            let prior = confirmed.iter().all(|x| x.at <= self.excerpt_after);
            if self.focus.protected || prior {
                delivery_rule.mode = Mode::Count;
            }
            let mut text = render(
                idx,
                if self.focus.protected {
                    ""
                } else {
                    &self.alias
                },
                group,
                delivery_rule.mode,
                &confirmed,
            );
            if group && self.filter(&room).broad() {
                let label = if matches!(self.filter(&room), Filter::Keywords(_)) {
                    "群消息（关键词）"
                } else {
                    "群消息"
                };
                text = text.replacen("条新群内 @我", &format!("条新{label}"), 1);
            }
            if priority {
                text = text.replacen('\n', "\n重点 · ", 1);
            }
            if self.rule.muted(Utc::now().timestamp_millis()) {
                return Ok(true);
            }
            if let Err(e) = api.deliver(dst, &text, stop, delivery_rule, idx) {
                if feishu::not_submitted(&e) {
                    return Err(e);
                }
                self.rule.enabled = false;
                return Err(format!("{e} 本方向已停，请核对接收端，不自动重发。"));
            }
            let outcome = match delivery_rule.mode {
                Mode::Count if self.focus.protected => "仅计数（共享屏幕保护）",
                Mode::Count if prior && self.rule.mode != Mode::Count => "仅计数（切换前消息）",
                Mode::Count => "仅计数",
                Mode::Preview if confirmed.iter().all(|x| x.snippet.is_none()) => {
                    "消息预览（没有可预览的文字）"
                }
                Mode::Preview => "消息预览",
                Mode::Summary if text.lines().count() < 3 => "仅计数（无可摘录内容）",
                Mode::Summary => "重点摘要",
                Mode::Digest => "合并简报",
            };
            self.outcomes.push(outcome);
            self.stats.messages += confirmed.len();
            for item in confirmed {
                if item.recovered {
                    self.stats.recovered += 1;
                    if self.rule.verify && !group {
                        self.recent
                            .entry(room.clone())
                            .and_modify(|t| *t = (*t).max(item.at))
                            .or_insert(item.at);
                    }
                }
                self.seen.insert(item.id, item.at);
            }
            self.stats.sent += 1;
            self.stats.delivered = Some(Utc::now().timestamp_millis());
        }
        // Keep the shared cursor and the normal retry delay. Successfully
        // delivered items are already in seen, so recovery cannot replay them.
        if let Some(error) = partial_search {
            return Err(error);
        }
        // During sustained traffic, advance only through fully paged snapshots.
        // Never expire a queued candidate or skip an unfinished message type.
        if covered_until < now
            && !self.stats.limited
            && self.resume.iter().all(Option::is_none)
            && self.pending.iter().all(|p| self.seen.contains_key(&p.id))
        {
            self.cursor = self.cursor.max(covered_until);
        }
        Ok(more)
    }
}

pub(crate) fn allow(m: &Value, src: &Account, group: bool, room: &str, lo: i64, hi: i64) -> bool {
    (!group || feishu::mentions_me(m, src)) && allow_for_rule(m, src, group, room, lo, hi, false)
}

pub(crate) fn allow_for_rule(
    m: &Value,
    src: &Account,
    group: bool,
    room: &str,
    lo: i64,
    hi: i64,
    external: bool,
) -> bool {
    if m["chat_id"] != room
        || !feishu::inbound_filtered(
            m,
            src,
            group,
            lo,
            hi,
            src.connected_tenant.as_deref(),
            external && group,
            false,
        )
    {
        return false;
    }
    match m["msg_type"].as_str() {
        Some("text") => feishu::text(m).is_some_and(|text| {
            !text.split_whitespace().any(|w| {
                w.len() == 10 && w.starts_with("LB") && w[2..].bytes().all(|b| b.is_ascii_digit())
            })
        }),
        Some("post") => post_text(m).is_some_and(|s| {
            !s.split_whitespace().any(|w| {
                w.len() == 10 && w.starts_with("LB") && w[2..].bytes().all(|b| b.is_ascii_digit())
            })
        }),
        Some("image" | "file" | "audio" | "media") => true,
        _ => false,
    }
}

impl Route {
    pub(crate) fn force_due(&mut self) {
        self.due = 0;
    }
}
pub(crate) trait Source {
    fn primary(&self, _: &Account) -> Result<String> {
        Err("离线日历未配置".into())
    }
    fn instances(&self, _: &Account, _: &str, _: i64, _: i64) -> Result<Vec<Value>> {
        Err("离线日程未配置".into())
    }
    fn notify(
        &self,
        _: &Account,
        _: Value,
        _: &str,
        _: &AtomicBool,
        _: Rule,
        _: i64,
    ) -> Result<()> {
        Err("离线日历投递未配置".into())
    }
    fn renew(&self, a: &mut Account) -> Result<()>;
    fn search(
        &self,
        a: &Account,
        range: (DateTime<Utc>, DateTime<Utc>),
        group: bool,
        page: &str,
        mentions_only: bool,
    ) -> std::result::Result<Value, feishu::ApiError>;
    fn history(&self, a: &Account, room: &str, start: i64, end: i64) -> Result<Value>;
    fn detail(&self, a: &Account, id: &str) -> Result<Value>;
    fn deliver(
        &self,
        a: &Account,
        text: &str,
        stop: &AtomicBool,
        rule: Rule,
        idx: usize,
    ) -> Result<()>;
}
impl Source for Api {
    fn primary(&self, a: &Account) -> Result<String> {
        Api::primary(self, a)
    }
    fn instances(&self, a: &Account, id: &str, lo: i64, hi: i64) -> Result<Vec<Value>> {
        Api::instances(self, a, id, lo, hi)
    }
    fn notify(
        &self,
        a: &Account,
        card: Value,
        key: &str,
        stop: &AtomicBool,
        rule: Rule,
        deadline: i64,
    ) -> Result<()> {
        self.send_card(a, card, key, || {
            active(stop).is_ok()
                && !rule.muted(Utc::now().timestamp_millis())
                && Utc::now().timestamp() < deadline
        })
    }
    fn renew(&self, a: &mut Account) -> Result<()> {
        Api::renew(self, a)
    }
    fn search(
        &self,
        a: &Account,
        range: (DateTime<Utc>, DateTime<Utc>),
        group: bool,
        page: &str,
        mentions_only: bool,
    ) -> std::result::Result<Value, feishu::ApiError> {
        self.search_filtered(a, range, group, None, page, mentions_only)
    }
    fn history(&self, a: &Account, room: &str, start: i64, end: i64) -> Result<Value> {
        Api::history(self, a, room, start, end)
    }
    fn detail(&self, a: &Account, id: &str) -> Result<Value> {
        Api::detail(self, a, id)
    }
    fn deliver(
        &self,
        a: &Account,
        text: &str,
        stop: &AtomicBool,
        rule: Rule,
        idx: usize,
    ) -> Result<()> {
        self.send_card(
            a,
            cards::notification(text, idx, rule.mode),
            &feishu::uuid(),
            || active(stop).is_ok() && !rule.muted(Utc::now().timestamp_millis()),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_sleep_and_clock_rollback() {
        let mut r = Route::default();
        r.set(
            Rule {
                enabled: true,
                dm: true,
                ..Default::default()
            },
            1_000,
        );
        assert!(!r.ready(30_999));
        assert!(r.ready(31_000));
        assert_eq!(r.window(31_000).unwrap().0.timestamp_millis(), 1_000);
        r.cursor = 330_000;
        assert_eq!(r.window(360_000).unwrap().0.timestamp_millis(), 30_000);
        assert_eq!(r.window(1_300_000).unwrap().0.timestamp_millis(), 400_000);
        assert!(r.stats.gap);
        assert!(r.window(100_000).is_err());
        assert!(!r.rule.enabled);
    }
    #[test]
    fn digest_first_and_latest_two_only() {
        let items: Vec<Item> = (0..5)
            .map(|i| Item {
                id: format!("om_{i}"),
                at: i,
                recovered: false,
                media: None,
                snippet: Some(format!("line{i}")),
            })
            .collect();
        let content = render(0, "", false, Mode::Digest, &items);
        assert!(
            content.contains("line0") && content.contains("line3") && content.contains("line4")
        );
        assert!(
            content.contains("省略 2 条")
                && !content.contains("line1")
                && !content.contains("line2")
        );
        assert!(!render(0, "", false, Mode::Count, &items).contains("line"));
        let m = serde_json::json!({"msg_type":"text","body":{"content":serde_json::json!({"text":"字".repeat(120)}).to_string()}});
        assert_eq!(excerpt(&m, Mode::Preview).unwrap().chars().count(), 81);
        assert_eq!(excerpt(&m, Mode::Digest).unwrap().chars().count(), 49);
    }

    #[test]
    fn night_belongs_to_start_weekday_and_old_rules_use_every_day() {
        let r = Rule {
            quiet: Some([1320, 480]),
            days: 31,
            ..Default::default()
        };
        assert!(r.muted_local(4, 1320) && r.muted_local(5, 479));
        assert!(!r.muted_local(5, 480) && !r.muted_local(5, 1320) && !r.muted_local(0, 60));
        assert!(Rule { days: 64, ..r }.muted_local(0, 60));
        assert!(!Rule { days: 0, ..r }.valid());
        let mut old = serde_json::to_value(r).unwrap();
        old.as_object_mut().unwrap().remove("days");
        let restored: Rule = serde_json::from_value(old).unwrap();
        assert!(restored.muted_local(6, 1321) && restored.muted_local(0, 420));
    }
}
