// Local exercises use the same scheduler as the live routes and a pure in-memory transport.
use super::*;
use monitor::{Mode, Route, Rule, Source};
use serde_json::{json, Value};
use std::cell::{Cell, RefCell};

struct Offline {
    round: Cell<u8>,
    at: i64,
    output: RefCell<Vec<String>>,
}
impl Offline {
    fn row(&self, id: &str) -> Value {
        let content = match id {
            "om_1" => "请确认明天的清单。",
            "om_2" => "请在下午完成。验证码 123456",
            _ => "改到周一。https://example.com",
        };
        json!({"message_id":id,"chat_id":"oc_check","deleted":id=="om_removed","create_time":self.at.to_string(),
            "sender":{"id":"ou_peer","tenant_key":"sample","sender_type":if id=="om_bot"{"app"}else{"user"},"id_type":"open_id"},
            "msg_type":"text","body":{"content":json!({"text":content}).to_string()}})
    }
}
impl Source for Offline {
    fn renew(&self, _: &mut Account) -> Result<()> {
        Err("模拟身份失效".into())
    }
    fn search(
        &self,
        _: &Account,
        _: (DateTime<Utc>, DateTime<Utc>),
        _: bool,
        _: &str,
        _: bool,
    ) -> std::result::Result<Value, feishu::ApiError> {
        let n = self.round.get();
        self.round.set(n + 1);
        if n == 1 {
            return Err("模拟搜索错误 9499".to_owned().into());
        }
        let mut ids = vec!["om_1", "om_bot", "om_removed", "om_1"];
        if n >= 2 {
            ids.push("om_2")
        }
        let rows:Vec<_>=ids.into_iter().map(|id|json!({"meta_data":{"message_id":id,"chat_id":"oc_check","is_p2p_chat":true,"from_id":"ou_peer"}})).collect();
        Ok(json!({"items":rows,"has_more":false}))
    }
    fn history(&self, _: &Account, _: &str, _: i64, _: i64) -> Result<Value> {
        let mut rows = vec![self.row("om_1")];
        if self.round.get() >= 3 {
            rows.push(self.row("om_3"))
        }
        Ok(json!({"items":rows,"has_more":false}))
    }
    fn detail(&self, _: &Account, id: &str) -> Result<Value> {
        Ok(self.row(id))
    }
    fn deliver(&self, to: &Account, text: &str, _: &AtomicBool, _: Rule, _: usize) -> Result<()> {
        if to.id != "ou_check_target" {
            return Err("模拟目标错误".into());
        }
        self.output.borrow_mut().push(text.into());
        Ok(())
    }
}
#[derive(Serialize)]
pub struct Check {
    name: &'static str,
    ok: bool,
}
#[tauri::command]
pub fn self_check() -> Result<Vec<Check>> {
    let account = |id: &str| {
        serde_json::from_value::<Account>(json!({"app":{"id":"demo","secret":""},"id":id,"tenant":"sample","name":"离线","refresh":null})).map_err(|_|"无法创建模拟身份".to_string())
    };
    let mut a = account("ou_check_source")?;
    a.expires = lifetime::Lifetime::new(Started::now(), Duration::from_secs(60));
    let b = account("ou_check_target")?;
    let now = Utc::now().timestamp_millis();
    let api = Offline {
        round: Cell::new(0),
        at: now - 1000,
        output: RefCell::new(Vec::new()),
    };
    let mut route = Route::default();
    let mut results = Vec::new();
    let stop = AtomicBool::new(false);
    for mode in [Mode::Count, Mode::Summary] {
        api.output.borrow_mut().clear();
        api.round.set(0);
        route.set(
            Rule {
                enabled: true,
                dm: true,
                verify: true,
                mode,
                ..Default::default()
            },
            now - 60000,
        );
        for round in 0..4 {
            route.force_due();
            route.poll(&api, &mut a, &b, 0, &stop);
            let s = &route.stats;
            if mode == Mode::Count {
                let (name, ok) = match round {
                    0 => ("排除机器人和撤回项", s.filtered == 2 && s.messages == 1),
                    1 => (
                        "搜索异常时保留进度",
                        s.warning && s.errors == 1 && s.sent == 1 && route.rule.enabled,
                    ),
                    2 => (
                        "复核补齐 1 条，合计 3 条",
                        s.messages == 3 && s.sent == 2 && s.recovered == 1 && !s.warning,
                    ),
                    _ => (
                        "重复返回时不再发送",
                        s.sent == 2 && s.messages == 3 && api.output.borrow().len() == 2,
                    ),
                };
                results.push(Check { name, ok });
            }
        }
        let sent = api.output.borrow().join(" ");
        let (name, ok) = if mode == Mode::Count {
            (
                "计数提醒不含聊天原文",
                sent == "Larky · 账号 A\n1 条新私聊 Larky · 账号 A\n2 条新私聊",
            )
        } else {
            (
                "本地摘要隐藏链接及验证码",
                sent.contains("重点摘录")
                    && sent.contains("确认")
                    && !sent.contains("123456")
                    && !sent.contains("example.com"),
            )
        };
        results.push(Check { name, ok })
    }
    // Run the real scheduler across a 25-minute jump, with an overlapping recheck.
    route.set(
        Rule {
            enabled: true,
            dm: true,
            ..Default::default()
        },
        now - 1_500_000,
    );
    api.round.set(2);
    api.output.borrow_mut().clear();
    route.poll_at(&api, &mut a, &b, 0, &stop, now);
    route.poll_at(&api, &mut a, &b, 0, &stop, now + 30_000);
    results.push(Check {
        name: "休眠后限定回看范围并去重",
        ok: route.stats.uncovered == Some([now - 1_500_000, now - 900_000])
            && route.stats.messages == 2
            && api.output.borrow().len() == 1,
    });
    let event = json!({"event_id":"test","visibility":"private","summary":"hidden calendar","status":"confirmed","start_time":{"timestamp":"1200"},"end_time":{"timestamp":"1800"}});
    let plan = calendar::Plan {
        minutes: 10,
        titles: true,
        morning: None,
        tentative: false,
        changes: false,
    };
    let reminders = calendar::plan(&[event.clone(), event], 600, 0, plan, Rule::default());
    results.push(Check {
        name: "日历去重和私密标题隐藏",
        ok: reminders.len() == 1 && !reminders[0].card.to_string().contains("hidden calendar"),
    });
    let card = cards::message("Larky · 账号 B\n2 条新私聊");
    results.push(Check {
        name: "卡片来源与纯文本组件",
        ok: card["header"]["title"]["content"]
            .as_str()
            .is_some_and(|s| s.contains("账号 B"))
            && card["elements"][0]["text"]["tag"] == "plain_text",
    });
    Ok(results)
}
#[test]
fn production_self_check() {
    let report = self_check().unwrap();
    assert_eq!(report.len(), 9);
    for r in report {
        assert!(r.ok, "{}", r.name)
    }
}

#[cfg(test)]
mod continuity {
    use super::*;
    // One synthetic DM every ten minutes, or every two during a history outage. Results overlap across searches.
    #[derive(Default)]
    struct Line {
        history_down: bool,
        failures: Cell<usize>,
        ranges: RefCell<Vec<(i64, i64)>>,
        deliveries: Cell<usize>,
    }
    impl Source for Line {
        fn renew(&self, _: &mut Account) -> Result<()> {
            panic!("unexpected renewal")
        }
        fn history(&self, _: &Account, _: &str, _: i64, _: i64) -> Result<Value> {
            assert!(self.history_down);
            Err("模拟历史复核不可用".into())
        }
        fn search(
            &self,
            _: &Account,
            range: (DateTime<Utc>, DateTime<Utc>),
            _: bool,
            _: &str,
            _: bool,
        ) -> std::result::Result<Value, feishu::ApiError> {
            let (lo, hi) = (range.0.timestamp_millis(), range.1.timestamp_millis());
            self.ranges.borrow_mut().push((lo, hi));
            if self.failures.get() > 0 {
                self.failures.set(self.failures.get() - 1);
                return Err("模拟离线".to_owned().into());
            }
            let spacing = if self.history_down { 120_000 } else { 600_000 };
            let items:Vec<_>=(lo/spacing..=hi/spacing).map(|n|n*spacing+1)
                .filter(|t|(lo..hi).contains(t))
                .map(|t|json!({"meta_data":{"message_id":format!("om_{t}"),"chat_id":"oc_check","from_id":"ou_peer","is_p2p_chat":true}})).collect();
            Ok(json!({"items":items,"has_more":false}))
        }
        fn detail(&self, _: &Account, id: &str) -> Result<Value> {
            Ok(json!({"message_id":id,"chat_id":"oc_check","deleted":false,
                "create_time":id.strip_prefix("om_").unwrap(),
                "sender":{"id":"ou_peer","tenant_key":"sample","sender_type":"user","id_type":"open_id"},
                "msg_type":"text","body":{"content":"{\"text\":\"local\"}"}}))
        }
        fn deliver(
            &self,
            _: &Account,
            text: &str,
            _: &AtomicBool,
            _: Rule,
            _: usize,
        ) -> Result<()> {
            let count = text
                .lines()
                .last()
                .unwrap()
                .split_whitespace()
                .next()
                .unwrap()
                .parse::<usize>()
                .unwrap();
            self.deliveries.set(self.deliveries.get() + count);
            Ok(())
        }
    }
    fn simulate(times: impl IntoIterator<Item = i64>, failures: usize) -> (Route, Line) {
        simulate_line(times, failures, false)
    }
    fn simulate_line(
        times: impl IntoIterator<Item = i64>,
        failures: usize,
        history_down: bool,
    ) -> (Route, Line) {
        let account = |id: &str| {
            serde_json::from_value::<Account>(json!({"app":{"id":"demo","secret":""},"id":id,"tenant":"sample","name":"test","refresh":null})).unwrap()
        };
        let mut a = account("ou_src");
        a.expires = lifetime::Lifetime::new(Started::now(), Duration::from_secs(60));
        let b = account("ou_dst");
        let mut route = Route::default();
        route.set(
            Rule {
                enabled: true,
                dm: true,
                verify: history_down,
                ..Default::default()
            },
            0,
        );
        let api = Line {
            history_down,
            ..Line::default()
        };
        api.failures.set(failures);
        let stop = AtomicBool::new(false);
        for now in times {
            route.poll_at(&api, &mut a, &b, 0, &stop, now);
        }
        (route, api)
    }
    #[test]
    fn reliability_history_errors_do_not_create_search_gaps() {
        let (r, api) = simulate_line((1..=2880).map(|n| n * 30_000), 0, true);
        assert_eq!((r.stats.messages, api.deliveries.get()), (720, 720));
        assert!(r.stats.uncovered.is_none() && !r.stats.gap);
        assert_eq!(r.summary(86_400_000)[0].counts.gaps, 0);
        assert!(r
            .log
            .iter()
            .any(|e| e.warning && e.message.contains("复核")));
        assert!(api
            .ranges
            .borrow()
            .iter()
            .all(|(lo, hi)| hi - lo <= 330_000));
    }
    #[test]
    fn day_of_overlapping_checks_bounds_memory_and_delivers_once() {
        let (r, api) = simulate((1..=2880).map(|n| n * 30_000), 0);
        assert_eq!(api.ranges.borrow().len(), 2880);
        assert_eq!((r.stats.messages, api.deliveries.get()), (144, 144));
        assert!(r.seen.len() <= 1 && r.log.len() == 100);
        let totals = &r.summary(86_400_000)[0].counts;
        assert_eq!(
            (totals.checks, totals.messages, totals.cards),
            (2880, 144, 144)
        );
        assert_eq!(r.summary(86_430_000)[0].counts.checks, 2879);
        assert!(r.summary(172_800_000).is_empty());
        assert!(r.stats.uncovered.is_none() && !r.stats.warning);
    }
    #[test]
    fn two_days_of_hourly_counts_match_rolling_day_after_details_roll_off() {
        let (r, api) = simulate_line((1..=5760).map(|n| n * 30_000), 0, true);
        assert_eq!(api.deliveries.get(), 1440);
        assert_eq!(r.log.len(), 100);
        let end = 172_800_000;
        let hours = r.hourly(end);
        // The rolling day starts 30 seconds into one hour and ends on
        // the first sample of a new one. Never round up to 25 whole hours.
        assert_eq!(hours.len(), 25);
        assert_eq!(hours[0].counts.checks, 119);
        assert_eq!(hours[24].counts.checks, 1);
        let mut total = monitor::Totals::default();
        for h in hours {
            assert_eq!(h.first / 3_600_000, h.last / 3_600_000);
            assert!(h.first > end - 86_400_000 && h.last <= end);
            total.add(&h.counts);
        }
        assert_eq!(
            (total.checks, total.messages, total.cards),
            (2880, 720, 720)
        );
        assert_eq!(total.history_limited, 2880);
        assert_eq!(total.repeated, r.summary(end)[0].counts.repeated);
        assert!(total.repeated > 0);
        assert_eq!(total.uncovered_ms, 0);
        assert!(r.hourly(end + 86_400_000).is_empty());
    }

    #[test]
    fn summary_isolated_by_destination_and_cleared_without_affecting_counters() {
        let mut r = Route::default();
        r.destination = Some(1);
        r.stats.sent = 2;
        r.stats.calendar_sent = 1;
        r.stats.messages = 3;
        r.stats.message = "private example".into();
        r.record((0, 0, 0, 0, 0), 30000, true, None);
        r.destination = Some(2);
        r.stats.sent += 1;
        r.stats.messages += 2;
        r.stats.recovered += 2;
        r.record((3, 2, 0, 0, 1), 30200, false, None);
        let rows = r.summary(31000);
        assert_eq!(rows.len(), 2);
        assert_eq!(
            (
                rows[0].counts.cards,
                rows[0].counts.calendar,
                rows[0].counts.messages
            ),
            (1, 1, 3)
        );
        assert_eq!((rows[1].counts.recovered, rows[1].counts.checks), (2, 0));
        assert!(!serde_json::to_string(&rows).unwrap().contains("private"));
        r.forget_target(1);
        assert_eq!(r.summary(31000).len(), 1);
        assert_eq!(r.log.len(), 1);
        r.clear_history();
        assert!(r.summary(31000).is_empty() && r.log.is_empty());
        assert_eq!(r.stats.messages, 5);
    }
    #[test]
    fn short_outage_obeys_backoff_and_recovers_the_first_message() {
        let (r, api) = simulate(
            [30_000, 60_000, 90_000, 209_999, 210_000, 449_999, 450_000],
            3,
        );
        assert_eq!(
            api.ranges.borrow().as_slice(),
            &[(0, 30_000), (0, 90_000), (0, 210_000), (0, 450_000)]
        );
        assert_eq!((r.stats.errors, api.deliveries.get()), (3, 1));
        assert!(r.stats.message.contains("恢复") && r.stats.uncovered.is_none());
        assert_eq!(r.next(), Some(480_000));
    }
    #[test]
    fn prolonged_outage_reports_only_the_uncovered_span() {
        let (r, api) = simulate(
            [30_000, 90_000, 210_000, 450_000, 929_999, 930_000, 960_000],
            4,
        );
        assert_eq!(api.ranges.borrow()[4], (30_000, 930_000));
        assert_eq!(r.stats.uncovered, Some([0, 30_000]));
        assert_eq!(api.deliveries.get(), 1);
        assert_eq!(r.log[1].uncovered, Some([0, 30_000]));
        assert!(r.log[1].warning && r.log[0].uncovered.is_none());
        assert_eq!(r.summary(960_000)[0].counts.gaps, 1);
        assert!(!r.stats.warning && r.stats.gap);
    }
    #[test]
    fn prolonged_outage_reports_only_newly_uncovered_time_on_each_retry() {
        let (r, api) = simulate(
            [
                30_000, 90_000, 210_000, 450_000, 930_000, 1_410_000, 1_890_000, 1_920_000,
            ],
            6,
        );
        let gaps: Vec<_> = r.log.iter().rev().filter_map(|e| e.uncovered).collect();
        assert_eq!(gaps, [[0, 30_000], [30_000, 510_000], [510_000, 990_000]]);
        // The overview still needs the entire time range, not just the last slice.
        assert_eq!(r.stats.uncovered, Some([0, 990_000]));
        assert_eq!(r.hourly(1_920_000)[0].counts.uncovered_ms, 990_000);
        assert_eq!(api.deliveries.get(), 2);
        assert!(!r.stats.warning);
    }

    #[test]
    fn resume_after_sleep_never_replays_the_pre_sleep_card() {
        let (r, api) = simulate([30_000, 1_530_000, 1_560_000], 0);
        assert_eq!(r.stats.uncovered, Some([30_000, 630_000]));
        assert_eq!(api.ranges.borrow()[1], (630_000, 1_530_000));
        assert_eq!(api.deliveries.get(), 2);
    }
}
