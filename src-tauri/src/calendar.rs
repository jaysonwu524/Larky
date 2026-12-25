// Only time information and deduplication keys live beyond one poll.
use super::*;
use chrono::{Local, NaiveDate, Timelike};
use monitor::{Rule, Source};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Plan {
    pub minutes: u16,
    pub titles: bool,
    pub morning: Option<u16>,
    pub tentative: bool,
    #[serde(default)]
    pub changes: bool,
}
impl Plan {
    pub fn valid(self) -> bool {
        matches!(self.minutes, 5 | 10 | 15 | 30 | 60) && self.morning.is_none_or(|m| m < 1440)
    }
}
#[derive(Default)]
pub struct Agenda {
    primary: Option<String>,
    busy: Vec<[i64; 2]>,
    due: i64,
    sent: HashMap<String, i64>,
    failures: u8,
    shown: HashMap<String, i64>,
    later: Option<(String, i64, i64)>,
    pub alert: Option<i64>,
    pub upcoming: Vec<i64>,
}
struct Meeting {
    id: String,
    start: i64,
    end: i64,
    name: Option<String>,
    busy: bool,
    tentative: bool,
}
pub fn overlap(a: &Agenda, b: &Agenda, now: i64) -> Option<[i64; 2]> {
    a.busy
        .iter()
        .flat_map(|[start, end]| {
            b.busy.iter().map(move |[other_start, other_end]| {
                [(*start).max(*other_start), (*end).min(*other_end)]
            })
        })
        .filter(|[s, e]| s < e && *e > now && *s < now + 86400)
        .min()
}
fn timestamp(v: &Value) -> Option<i64> {
    let s = v["timestamp"].as_str()?.parse().ok()?;
    DateTime::from_timestamp(s, 0).map(|t| t.timestamp())
}
fn local(t: i64) -> DateTime<Local> {
    DateTime::from_timestamp(t, 0)
        .expect("validated timestamp")
        .with_timezone(&Local)
}
fn clock(t: i64) -> String {
    local(t).format("%H:%M").to_string()
}
fn label(e: &Meeting) -> String {
    let end = if local(e.start).date_naive() == local(e.end).date_naive() {
        clock(e.end)
    } else {
        local(e.end).format("%m/%d %H:%M").to_string()
    };
    let mut line = format!("{} – {end}", clock(e.start));
    if e.tentative {
        line.push_str("  ·  待确认")
    }
    if let Some(name) = &e.name {
        line.push_str("   ");
        line.push_str(name)
    }
    line
}
pub struct Notice {
    key: String,
    expire: i64,
    pub card: Value,
    deadline: i64,
}
pub fn plan(rows: &[Value], now: i64, idx: usize, config: Plan, rule: Rule) -> Vec<Notice> {
    plan_named(rows, now, idx, config, rule, None)
}
pub fn plan_named(
    rows: &[Value],
    now: i64,
    idx: usize,
    config: Plan,
    rule: Rule,
    alias: Option<&str>,
) -> Vec<Notice> {
    let today = local(now).date_naive();
    let minute = (local(now).hour() * 60 + local(now).minute()) as u16;
    let mut events = Vec::new();
    let mut all_day = 0;
    let mut seen = HashSet::new();
    let account = alias
        .filter(|name| !name.trim().is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| format!("账号 {}", letter(idx)));
    for e in rows {
        let tentative = e["status"] == "tentative";
        if !(e["status"] == "confirmed" || config.tentative && tentative) {
            continue;
        }
        let Some(id) = e["event_id"].as_str().filter(|id| !id.is_empty()) else {
            continue;
        };
        if let Some(date) = e["start_time"]["date"].as_str().filter(|v| !v.is_empty()) {
            let d = |v: &str| NaiveDate::parse_from_str(v, "%Y-%m-%d").ok();
            if let Some(start) = d(date) {
                let end = e["end_time"]["date"].as_str().and_then(d);
                if start <= today
                    && (start == today || end.is_some_and(|end| today < end))
                    && seen.insert((id, 0))
                {
                    all_day += 1
                }
            }
            continue;
        }
        let (Some(start), Some(end)) = (timestamp(&e["start_time"]), timestamp(&e["end_time"]))
        else {
            continue;
        };
        if end <= start || end <= now || !seen.insert((id, start)) {
            continue;
        }
        let name =
            if config.titles && matches!(e["visibility"].as_str(), Some("public" | "default")) {
                e["summary"]
                    .as_str()
                    .and_then(|s| monitor::clean_text(s, 40))
            } else {
                None
            };
        events.push(Meeting {
            id: id.to_owned(),
            start,
            end,
            name,
            busy: e["free_busy_status"] != "free",
            tentative,
        });
    }
    events.sort_by_key(|e| e.start);
    let mut out = Vec::new();
    let footer = format!("Lark Bridge  ·  本机时间 UTC{}", local(now).format("%:z"));
    let mut due = Vec::new();
    let mut next = Vec::new();

    for e in &events {
        if local(e.start).date_naive() == today && e.start >= now {
            next.push(label(e))
        }
        let trigger = e.start - i64::from(config.minutes) * 60;
        if e.start <= now || trigger > now || rule.muted(trigger * 1000) {
            continue;
        }
        let overlap = e.busy
            && events.iter().any(|o| {
                o.busy && (o.id != e.id || o.start != e.start) && o.start < e.end && o.end > e.start
            });
        let mut line = label(e);
        if overlap {
            line.push_str("  ·  时间冲突");
        }
        due.push((e, line));
    }
    for (e, line) in due {
        let left = (e.start - now + 59) / 60;
        let title = format!("{account}  ·  日程提醒");
        let start = local(e.start).format("%m/%d");
        let lead = format!("{left} 分钟后开始  ·  {start}");
        out.push(Notice {
            key: format!("event:{}:{}", e.id, e.start),
            expire: e.end,
            deadline: e.start,
            card: cards::build(
                &title,
                if line.ends_with("时间冲突") {
                    "orange"
                } else {
                    "blue"
                },
                &lead,
                &[line],
                &footer,
            ),
        });
    }
    if let Some(at) = config.morning {
        let in_window = minute >= at && minute < at + 15;
        let trigger = now - (i64::from(minute) - i64::from(at)) * 60;
        if in_window && !rule.muted(trigger * 1000) && (!next.is_empty() || all_day > 0) {
            let total = next.len();
            next.truncate(6);
            if total > 6 {
                next.push(format!("另有 {} 项，请在来源日历查看", total - 6))
            }
            let lead = format!("今天还有 {total} 项定时日程  ·  全天 {all_day} 项");
            out.push(Notice {
                key: format!("daily:{today}"),
                expire: now + 86400,
                deadline: trigger + 900,
                card: cards::build(
                    &format!("{account}  ·  今日日程"),
                    "indigo",
                    &lead,
                    &next,
                    &footer,
                ),
            });
        }
    }
    out
}
// A changed occurrence must have a unique, stable identity in the current response.
fn unique<'a>(rows: &'a [Value], id: &str) -> Option<&'a Value> {
    let mut matches = rows.iter().filter(|e| e["event_id"] == id);
    let first = matches.next()?;
    if matches.next().is_some()
        || first["recurrence"].as_str().is_some_and(|s| !s.is_empty())
            && first["original_time"].as_i64().is_none_or(|v| v <= 0)
    {
        None
    } else {
        Some(first)
    }
}
impl Agenda {
    pub fn snooze(&mut self, start: i64, before: bool, now: i64) -> Result<()> {
        let due = if before { start - 120 } else { now + 300 };
        if due <= now || due >= start || !self.upcoming.contains(&start) {
            return Err("请选择尚未开始且有足够提前时间的日程".into());
        }
        let id = self
            .shown
            .iter()
            .find(|(_, s)| **s == start)
            .ok_or("日程已变化")?
            .0
            .clone();
        self.later = Some((id, start, due));
        self.alert = None;
        Ok(())
    }
    pub fn reminder(&self) -> Option<i64> {
        self.later.as_ref().map(|x| x.2)
    }
    fn follow(&mut self, rows: &[Value], now: i64, idx: usize, changes: bool) -> Vec<Notice> {
        self.follow_named(rows, now, idx, changes, None)
    }
    fn follow_named(
        &mut self,
        rows: &[Value],
        now: i64,
        idx: usize,
        changes: bool,
        alias: Option<&str>,
    ) -> Vec<Notice> {
        let account = alias
            .filter(|name| !name.trim().is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| format!("账号 {}", letter(idx)));
        self.shown.retain(|_, s| *s > now);
        self.alert = self.alert.filter(|s| *s > now);
        self.upcoming.clear();
        let mut notes = vec![];
        for (id, &old) in &self.shown {
            let Some(e) = unique(rows, id) else { continue };
            let when = timestamp(&e["start_time"]);
            let cancel = e["status"] == "cancelled";
            if !cancel && e["status"] != "confirmed" {
                continue;
            }
            if !cancel && when == Some(old) {
                self.upcoming.push(old);
                continue;
            }
            if !changes {
                continue;
            }
            let label = local(old).format("%m/%d %H:%M");
            let (name, info, new) = if cancel {
                ("日程取消", format!("原定 {label} 的日程已取消"), 0)
            } else if let Some(s) = when.filter(|s| *s > now) {
                (
                    "日程改期",
                    format!("原定 {label}，现改为 {}", local(s).format("%m/%d %H:%M")),
                    s,
                )
            } else {
                continue;
            };
            notes.push(Notice {
                key: format!("change:{id}:{old}:{new}"),
                expire: old.max(new) + 86400,
                deadline: if cancel { old } else { old.min(new) },
                card: cards::build(
                    &format!("{account}  ·  {name}"),
                    "orange",
                    &info,
                    &[],
                    "Lark Bridge  ·  本机时间",
                ),
            })
        }
        self.upcoming.sort();
        self.upcoming
            .retain(|s| self.shown.values().filter(|v| *v == s).count() == 1);
        self.alert = self.alert.filter(|s| self.upcoming.contains(s));
        if let Some((id, start, due)) = &self.later {
            if *start <= now || !self.upcoming.contains(start) || self.shown.get(id) != Some(start)
            {
                self.later = None
            } else if *due <= now {
                self.alert = Some(*start);
                self.later = None
            }
        }
        notes
    }
    fn remember(&mut self, key: &str, rows: &[Value], now: i64, minutes: u16) {
        if let Some(rest) = key.strip_prefix("event:") {
            if let Some((id, ts)) = rest.rsplit_once(':') {
                if let Ok(t) = ts.parse() {
                    if unique(rows, id).is_some() {
                        self.shown.insert(id.into(), t);
                    }
                }
            }
        } else if let Some(rest) = key.strip_prefix("change:") {
            if let Some((prefix, t)) = rest.rsplit_once(':') {
                if let Some((id, _)) = prefix.rsplit_once(':') {
                    self.shown.remove(id);
                    if let Ok(next) = t.parse::<i64>() {
                        if next > now && next - now <= i64::from(minutes) * 60 {
                            self.shown.insert(id.into(), next);
                        }
                    }
                }
            }
        }
    }

    pub fn reset(&mut self) {
        self.primary = None;
        self.shown.clear();
        self.upcoming.clear();
        self.alert = None;
        self.later = None;
        self.busy.clear();
        self.due = 0;
        self.failures = 0;
    }
    pub fn due(&self, now: i64) -> bool {
        self.due <= now
    }
    pub fn poll(
        &mut self,
        api: &impl Source,
        ctx: CalendarContext<'_>,
        stats: &mut monitor::Stats,
    ) -> Result<()> {
        let CalendarContext {
            src,
            dst,
            idx,
            stop,
            now,
            rule,
            alias,
        } = ctx;
        let Some(plan_config) = rule.calendar else {
            return Ok(());
        };
        if !self.due(now) || stop.load(Ordering::Acquire) {
            return Ok(());
        }
        let now_s = now / 1000;
        self.sent.retain(|_, until| *until > now_s);
        let result = (|| {
            if self.primary.is_none() {
                self.primary = Some(api.primary(src)?)
            }
            let rows = api.instances(
                src,
                self.primary.as_deref().unwrap(),
                now_s - 86400,
                now_s + 86400,
            )?;
            self.busy = rows
                .iter()
                .filter_map(|e| {
                    if e["free_busy_status"] == "free"
                        || e["status"] != "confirmed"
                        || e["start_time"]["date"]
                            .as_str()
                            .is_some_and(|d| !d.is_empty())
                    {
                        return None;
                    }
                    let s = timestamp(&e["start_time"])?;
                    let end = timestamp(&e["end_time"])?;
                    (s < end && end > now_s).then_some([s, end])
                })
                .collect();
            let mut sent = 0;
            let mut notices = self.follow_named(&rows, now_s, idx, plan_config.changes, alias);
            notices.extend(plan_named(&rows, now_s, idx, plan_config, rule, alias));
            for n in notices {
                let dest_key = format!("{}:{}:{}", dst.app.id, dst.id, n.key);
                if self.sent.contains_key(&dest_key) {
                    continue;
                }
                if sent >= 4 {
                    break;
                }
                if sent > 0 {
                    std::thread::sleep(Duration::from_millis(1050))
                }
                if stop.load(Ordering::Acquire) || rule.muted(Utc::now().timestamp_millis()) {
                    break;
                }
                if Utc::now().timestamp() >= n.deadline {
                    continue;
                }
                let mut h = Sha256::new();
                for s in [&src.app.id, &src.id, &dst.app.id, &dst.id, &n.key] {
                    h.update(s.as_bytes());
                    h.update([0])
                }
                let hash = h.finalize();
                let uuid = uuid::Builder::from_random_bytes(hash[..16].try_into().unwrap())
                    .into_uuid()
                    .to_string();

                if let Err(e) = api.notify(dst, n.card, &uuid, stop, rule, n.deadline) {
                    if feishu::not_submitted(&e) {
                        return Err(e);
                    }
                    self.sent.insert(dest_key, n.expire);
                    return Err(format!("日历投递未确认，已停止此方向，请核对接收端。{e}"));
                }
                self.sent.insert(dest_key, n.expire);
                self.remember(&n.key, &rows, now_s, plan_config.minutes);
                if let Some(rest) = n.key.strip_prefix("change:") {
                    if let Some((prefix, t)) = rest.rsplit_once(':') {
                        if let Some((id, _)) = prefix.rsplit_once(':') {
                            if self.shown.contains_key(id) {
                                self.sent.insert(
                                    format!("{}:{}:event:{id}:{t}", dst.app.id, dst.id),
                                    n.expire,
                                );
                            }
                        }
                    }
                }
                stats.calendar_sent += 1;
                stats.sent += 1;
                stats.delivered = Some(Utc::now().timestamp_millis());
                sent += 1;
            }
            self.follow(&rows, now_s, idx, false);
            Ok(())
        })();
        if let Err(e) = result {
            if e == feishu::DEFERRED || e.starts_with("日历投递") {
                return Err(e);
            }
            self.primary = None;
            self.failures = self.failures.saturating_add(1).min(4);
            self.due = now + 30_000 * (1 << self.failures);
            stats.calendar_error = format!("{e} 日历稍后重试。");
            stats.errors += 1;
        } else {
            self.failures = 0;
            self.due = now + 30_000;
            stats.calendar_error.clear();
            stats.calendar_checked = Some(now);
        }
        Ok(())
    }
}
pub struct CalendarContext<'a> {
    pub src: &'a Account,
    pub dst: &'a Account,
    pub idx: usize,
    pub stop: &'a AtomicBool,
    pub now: i64,
    pub rule: Rule,
    pub alias: Option<&'a str>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    use serde_json::json;
    fn base() -> i64 {
        Local
            .with_ymd_and_hms(2026, 12, 24, 8, 30, 0)
            .unwrap()
            .timestamp()
    }
    fn row(id: &str, s: i64) -> Value {
        json!({"event_id":id,"start_time":{"timestamp":s.to_string()},"end_time":{"timestamp":(s+1800).to_string()},"status":"confirmed","summary":"评审 15512345678","description":"private notes","visibility":"default","attendees":[{"name":"coworker"}],"location":{"name":"roomname"},"app_link":"https://example.com"})
    }
    fn sample() -> Plan {
        Plan {
            minutes: 10,
            titles: false,
            morning: None,
            tentative: false,
            changes: false,
        }
    }
    #[test]
    fn cross_account_overlap_is_local_and_ignores_adjacent_slots() {
        let a = Agenda {
            busy: vec![[10, 20], [40, 70]],
            ..Default::default()
        };
        let b = Agenda {
            busy: vec![[20, 30], [50, 90]],
            ..Default::default()
        };
        assert_eq!(overlap(&a, &b, 0), Some([50, 70]));
        assert_eq!(overlap(&a, &b, 70), None);
    }
    #[test]
    fn boundary_privacy_recurring_reschedule() {
        let t = base();
        let a = row("one", t + 600);
        let b = row("one", t + 640);
        let mut cancelled = row("three", t + 200);
        cancelled["status"] = json!("cancelled");
        let rows = [a.clone(), a, b, cancelled, row("now", t)];
        let notices = plan(&rows, t, 0, sample(), Rule::default());
        assert_eq!(notices.len(), 1);
        let c = notices[0].card.to_string();
        for blocked in [
            "评审",
            "15512345678",
            "coworker",
            "private notes",
            "roomname",
            "example.com",
            "one:",
        ] {
            assert!(!c.contains(blocked))
        }
        assert!(c.contains("时间冲突") && c.contains("10 分钟后"));
        let later = plan(&rows, t + 41, 0, sample(), Rule::default());
        assert_eq!(later.len(), 2);
        assert_ne!(later[1].key, notices[0].key);
        assert_eq!(later[0].key, notices[0].key);
    }
    #[test]
    fn private_titles_and_quiet_hours() {
        let t = base();
        let mut a = row("one", t + 300);
        a["visibility"] = json!("private");
        let mut b = row("two", t + 400);
        b["status"] = json!("tentative");
        let rows = [a, b];
        let config = Plan {
            titles: true,
            tentative: true,
            ..sample()
        };
        let n = plan(&rows, t, 1, config, Rule::default());
        assert_eq!(n.len(), 2);
        assert!(!n[0].card.to_string().contains("评审"));
        let c = n[1].card.to_string();
        assert!(c.contains("账号 B") && c.contains("评审") && !c.contains("15512345678"));
        assert!(plan(
            &rows,
            t,
            1,
            config,
            Rule {
                quiet: Some([1320, 540]),
                ..Default::default()
            }
        )
        .is_empty());
    }
    #[test]
    fn morning_summary_is_bounded_and_all_day_is_count_only() {
        let t = base();
        let mut rows = vec![
            json!({"event_id":"all","status":"confirmed","summary":"all day secret","start_time":{"date":"2026-12-24"}}),
        ];
        for i in 0..8 {
            rows.push(row(&format!("n{i}"), t + 3600 * (i + 1)))
        }
        let config = Plan {
            morning: Some(510),
            titles: true,
            ..sample()
        };
        let n = plan(&rows, t, 0, config, Rule::default());
        assert_eq!(n.len(), 1);
        let c = n[0].card.to_string();
        assert!(
            c.contains("全天 1 项") && c.contains("另有 2 项") && !c.contains("all day secret")
        );
        assert!(plan(&rows, t + 900, 0, config, Rule::default()).is_empty());
        assert!(plan(&[], t, 0, config, Rule::default()).is_empty());
    }
}
#[cfg(test)]
mod updates {
    use super::*;
    use serde_json::json;
    #[test]
    fn require_unique_explicit_change_and_current_time_for_snooze() {
        let mut a = Agenda::default();
        let event = |t: i64| json!({"event_id":"id:one","start_time":{"timestamp":t.to_string()},"status":"confirmed","summary":"secret"});
        a.remember("event:id:one:1800", &[event(1800)], 1200, 10);
        assert!(a.follow(&[], 1200, 0, true).is_empty());
        assert!(a
            .follow(&[event(1600), event(1900)], 1200, 0, true)
            .is_empty());
        a.follow(&[event(1800)], 1200, 0, true);
        a.snooze(1800, false, 1200).unwrap();
        assert_eq!(a.reminder(), Some(1500));
        a.follow(&[event(1800)], 1500, 0, true);
        assert_eq!(a.alert, Some(1800));
        a.snooze(1800, true, 1510).unwrap();
        let n = a.follow(&[event(1960)], 1600, 0, true);
        assert!(a.reminder().is_none());
        assert!(
            n[0].card.to_string().contains("日程改期") && !n[0].card.to_string().contains("secret")
        );
        a.remember(&n[0].key, &[event(1960)], 1600, 10);
        let cancel = json!({"event_id":"id:one","status":"cancelled"});
        let n = a.follow(&[cancel], 1600, 0, true);
        assert!(n[0].card.to_string().contains("日程取消"));
        a.remember(&n[0].key, &[], 1600, 10);
        assert!(a.shown.is_empty());
    }
}
