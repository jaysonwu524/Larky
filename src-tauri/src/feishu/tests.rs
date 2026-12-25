use super::*;
use crate::{Bridge, Input, Slot};
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::TcpListener,
    sync::atomic::AtomicBool,
    thread,
};
fn user(id: &str, tenant: &str, app: &str) -> Account {
    Account {
        app: App {
            id: app.into(),
            secret: "test-app-secret".into(),
        },
        id: id.into(),
        tenant: tenant.into(),
        name: "测试身份".into(),
        refresh_until: None,
        cutoff: None,
        access: "test-user".into(),
        connected_tenant: None,
        refresh: Some("refresh-once".into()),
        expires: Lifetime::new(Started::now(), Duration::from_secs(600)),
    }
}
fn message(id: &str, marker: &str) -> Value {
    json!({"message_id":id,"msg_type":"text","deleted":false,"create_time":(Utc::now().timestamp_millis()-1000).to_string(),
 "sender":{"id":"ou_peer","sender_type":"user","id_type":"open_id","tenant_key":"source"},
 "body":{"content":json!({"text":marker}).to_string()},"mentions":[{"id":"ou_self","id_type":"open_id"}]})
}
#[test]
fn direct_mentions_only() {
    let a = user("ou_self", "source", "app1");
    let mut m = message("om_1", "@_user_1 LB123");
    let check = |v: &Value| eligible(v, &a, true, "LB123", 0, i64::MAX);
    assert!(check(&m));
    assert!(!eligible(&m, &a, false, "LB12", 0, i64::MAX));
    for (key, value) in [
        ("id", "ou_self"),
        ("id_type", "union_id"),
        ("sender_type", "app"),
        ("tenant_key", "other"),
    ] {
        let mut v = m.clone();
        v["sender"][key] = json!(value);
        assert!(!check(&v))
    }
    let mut cross = m.clone();
    cross["sender"]["tenant_key"] = json!("other");
    cross["is_external"] = json!(true);
    assert!(inbound_with_tenant(
        &cross,
        &a,
        false,
        0,
        i64::MAX,
        Some("other")
    ));
    assert!(!inbound_with_tenant(&cross, &a, false, 0, i64::MAX, None));
    assert!(!inbound_with_tenant(
        &cross,
        &a,
        true,
        0,
        i64::MAX,
        Some("other")
    ));
    assert!(inbound_with_scope(
        &cross,
        &a,
        true,
        0,
        i64::MAX,
        Some("other"),
        true
    ));
    m["deleted"] = json!(true);
    assert!(!check(&m));
    m["deleted"] = json!(false);
    m["mentions"][0]["id"] = json!("all");
    assert!(!check(&m));
    assert!(eligible(&m, &a, false, "LB123", 0, i64::MAX));
    m["mentions"][0]["id"] = json!("ou_self");
    m["is_external"] = json!(false);
    m["sender"]["tenant_key"] = json!("source");
    assert!(eligible(&m, &a, false, "LB123", 0, i64::MAX));
    assert!(!eligible(&m, &a, false, "LB123", 0, 1));
}
#[test]
fn duplicate_bindings_and_pending_target_rejected() {
    let mut b = Bridge::default();
    let api = Api::new().unwrap();
    let c = AtomicBool::new(false);
    b.bind(0, user("ou_self", "source", "app1")).unwrap();
    assert!(b.bind(1, user("ou_self", "source", "app1")).is_err());
    assert!(b.bind(1, user("ou_other", "source", "app2")).is_err());
    b.bind(1, user("ou_other", "source", "app1")).unwrap();
    assert!(b.run(&api, action("relay", 0), &c).is_err());
    assert!(b.run(&api, action("challenge", 0), &c).is_err());
    let view = serde_json::to_string(&b.snapshot()).unwrap();
    assert!(
        !view.contains("test-user")
            && !view.contains("test-app-secret")
            && !view.contains("refresh-once")
    );
}
fn action(op: &str, index: usize) -> Input {
    Input {
        op: op.into(),
        index,
        ..Input::default()
    }
}
type Record = (String, String, String);
fn server(responses: Vec<Value>) -> (Api, thread::JoinHandle<Vec<Record>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let handle = thread::spawn(move || {
        let mut result = Vec::new();
        for body in responses {
            let (mut tcp, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(&tcp);
            let mut path = String::new();
            reader.read_line(&mut path).unwrap();
            let mut headers = String::new();
            let mut size = 0;
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                if line.trim().is_empty() {
                    break;
                }
                if line.to_lowercase().starts_with("content-length:") {
                    size = line.split(':').nth(1).unwrap().trim().parse().unwrap()
                }
                headers += &line;
            }
            let mut bytes = vec![0; size];
            reader.read_exact(&mut bytes).unwrap();
            result.push((path, headers, String::from_utf8(bytes).unwrap()));
            let raw = body.to_string();
            write!(tcp,"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",raw.len(),raw).unwrap()
        }
        result
    });
    (
        Api {
            switching: None,
            http: Client::builder()
                .no_proxy()
                .timeout(Duration::from_secs(3))
                .build()
                .unwrap(),
            api: base,
        },
        handle,
    )
}
#[test]
fn grant_and_rotate() {
    let token = json!({"code":0,"access_token":"test-user","refresh_token":"refresh-once","expires_in":7200});
    let identity =
        json!({"code":0,"data":{"open_id":"ou_self","name":"test","tenant_key":"source"}});
    let (api, h) = server(vec![
        token,
        identity.clone(),
        json!({"code":0,"access_token":"updated","refresh_token":"new-refresh","expires_in":7200}),
        identity,
    ]);
    let auth = oauth::Authorization::new("cli_example", false);
    let mut a = api
        .login(user("x", "x", "cli_example").app, "code", &auth.verifier)
        .unwrap();
    api.renew(&mut a).unwrap();
    assert_eq!(a.refresh.unwrap(), "new-refresh");
    let r = h.join().unwrap();
    for k in [0, 2] {
        assert!(r[k].0.starts_with("POST /authen/v2/oauth/token "));
        assert!(r[k]
            .1
            .to_lowercase()
            .contains("content-type: application/json"));
    }
    let grant = serde_json::from_str::<Value>(&r[0].2).unwrap();
    assert_eq!(grant["grant_type"], "authorization_code");
    assert_eq!(grant["code_verifier"], auth.verifier);
    assert_eq!(grant["redirect_uri"], oauth::REDIRECT);
    assert_eq!(grant["client_id"], "cli_example");
    let refresh = serde_json::from_str::<Value>(&r[2].2).unwrap();
    assert_eq!(refresh["refresh_token"], "refresh-once");
    assert_eq!(refresh["grant_type"], "refresh_token");
    assert!(refresh.get("code_verifier").is_none());
    assert!(r[3].1.contains("Bearer updated"));
}
fn page(more: bool) -> Value {
    json!({"code":0,"data":{"has_more":more,"page_token":"next","items":[{"meta_data":{"message_id":"om_1","is_p2p_chat":true,"from_id":"ou_peer"}}]}})
}
#[test]
fn end_to_end_probe_and_single_target_relay() {
    let mut b = Bridge::default();
    let c = AtomicBool::new(false);
    let proof_token = json!({"code":0,"tenant_access_token":"target-bot"});
    let receipt = json!({"code":0,"data":{"message_id":"om_ack"}});
    let detail = json!({"code":0,"data":{"items":[message("om_1","LB123")]}});
    let (api, h) = server(vec![
        page(true),
        detail.clone(),
        page(false),
        page(false),
        detail,
        proof_token,
        receipt,
    ]);
    b.bind(0, user("ou_self", "source", "app_a")).unwrap();
    b.bind(1, user("ou_other", "destination", "app_b")).unwrap();
    for i in 0..2 {
        b.run(&api, action("confirm", i), &c).unwrap()
    }
    assert!(b.run(&api, action("challenge", 1), &c).is_err());
    assert!(b.run(&api, action("verify", 1), &c).is_err());
    b.run(&api, action("start", 0), &c).unwrap();
    let t = b.slots[0].as_mut().unwrap().trial.as_mut().unwrap();
    t.since = Utc::now() - chrono::Duration::minutes(1);
    t.marker = "LB123".into();
    b.run(&api, action("probe", 0), &c).unwrap();
    let send = || Input {
        marker: Some("LB123".into()),
        ..action("relay", 0)
    };
    b.run(&api, send(), &c).unwrap();
    assert!(b.run(&api, send(), &c).is_err());
    let r = h.join().unwrap();
    assert_eq!(r.len(), 7);
    assert!(r[0].1.contains("Bearer test-user") && r[2].0.contains("page_token=next"));
    assert!(r[5].2.contains("app_b") && !r[5].2.contains("app_a"));
    assert!(r[6].1.contains("Bearer target-bot"));
    let body: Value = serde_json::from_str(&r[6].2).unwrap();
    assert_eq!(body["receive_id"], "ou_other");
    assert!(r[6].2.contains("匹配 1 条") && !r[6].2.contains("LB123"));
}
#[test]
fn errors_redacted_and_incomplete_results_visible() {
    let (api, h) = server(vec![
        json!({"code":0,"data":{"notice":"incomplete","items":[],"has_more":false}}),
        json!({"code":99991672,"msg":"test-app-secret"}),
    ]);
    let mut a = user("ou_self", "source", "app_a");
    let x = api
        .probe(
            &mut a,
            Utc::now() - chrono::Duration::minutes(1),
            "test",
            true,
            true,
        )
        .unwrap();
    assert!(x.partial);
    let err = api.renew(&mut a).unwrap_err();
    assert!(err.contains("99991672") && !err.contains("test-app-secret"));
    assert!(a.refresh.is_none());
    let r = h.join().unwrap();
    assert!(r[0].2.contains("is_at_me") && r[0].2.contains("query"));
}

#[test]
fn late_indexed_dm_is_found_without_a_keyword_on_recheck() {
    let detail = json!({"code":0,"data":{"items":[message("om_1","LB123")]}});
    let (api, h) = server(vec![
        json!({"code":0,"data":{"items":[],"has_more":false}}),
        page(false),
        detail.clone(),
        page(false),
        detail,
    ]);
    let mut b = Bridge::default();
    let cancel = AtomicBool::new(false);
    b.bind(0, user("ou_self", "source", "app_a")).unwrap();
    b.run(&api, action("confirm", 0), &cancel).unwrap();
    b.run(&api, action("start", 0), &cancel).unwrap();
    let t = b.slots[0].as_mut().unwrap().trial.as_mut().unwrap();
    let since = Utc::now() - chrono::Duration::minutes(2);
    t.since = since;
    t.marker = "LB123".into();
    for (keyword, expected) in [(false, 0), (true, 1), (false, 1)] {
        let mut query = action("probe", 0);
        query.keyword = Some(keyword);
        b.run(&api, query, &cancel).unwrap();
        let t = b.slots[0].as_ref().unwrap().trial.as_ref().unwrap();
        let result = t.result.as_ref().unwrap();
        assert_eq!(t.since, since);
        assert_eq!(
            (result.checked, result.dm, result.at),
            (expected, expected, 0)
        );
        assert!(!t.sent && !result.partial);
    }
    let requests = h.join().unwrap();
    for (i, keyword) in [(0, false), (1, true), (3, false)] {
        let body: Value = serde_json::from_str(&requests[i].2).unwrap();
        assert_eq!(
            body["filter"]["time_range"]["start_time"],
            since.to_rfc3339_opts(SecondsFormat::Secs, true)
        );
        assert_eq!(body.get("query").is_some(), keyword);
    }
}

use crate::monitor::{Mode, Rule};
fn send_scope() -> Value {
    json!({"code":0,"data":{"scopes":[{"scope_name":"im:message:send_as_bot","grant_status":1}]}})
}
fn ready_slot(s: &mut Slot) {
    s.verified = true;
    s.scopes = Some(vec!["im:message:send_as_bot".into()]);
    s.preflight = Some(Started::now());
}
fn bound() -> Bridge {
    let mut b = Bridge::default();
    b.bind(0, user("ou_self", "source", "app_a")).unwrap();
    b.bind(1, user("ou_other", "destination", "app_b")).unwrap();
    for slot in b.slots.iter_mut().flatten() {
        slot.confirmed = true;
        ready_slot(slot);
    }
    b.slots[0].as_mut().unwrap().user.connected_tenant = Some("destination".into());
    b.slots[1].as_mut().unwrap().user.connected_tenant = Some("source".into());
    b
}
fn start(b: &mut Bridge, idx: usize, group: bool, mode: Mode) {
    let rule = Rule {
        enabled: true,
        dm: !group,
        group,
        mode,
        ..Default::default()
    };
    b.validate(idx, rule).unwrap();
    b.routes[idx].set(rule, Utc::now().timestamp_millis() - 60_000);
}
fn hits(group: bool, ids: &[&str]) -> Value {
    let rows:Vec<Value>=ids.iter().map(|id|json!({"meta_data":{"message_id":id,"chat_id":"oc_room","is_p2p_chat":!group,"from_id":"ou_peer"}})).collect();
    json!({"code":0,"data":{"items":rows,"has_more":false}})
}
fn detail(id: &str, text: &str) -> Value {
    let mut m = message(id, text);
    m["chat_id"] = json!("oc_room");
    json!({"code":0,"data":{"items":[m]}})
}
fn bot() -> Value {
    json!({"code":0,"tenant_access_token":"target-bot"})
}
fn ack() -> Value {
    json!({"code":0,"data":{"message_id":"om_ack"}})
}
#[test]
fn automatic_count_rechecks_and_deduplicates_overlapping_windows() {
    let mut b = bound();
    start(&mut b, 0, false, Mode::Count);
    let c = AtomicBool::new(false);
    let d = detail("om_1", "never transmit this");
    let page = hits(false, &["om_1", "om_1"]);
    let (api, h) = server(vec![page.clone(), d.clone(), d, bot(), ack(), page]);
    b.tick(&api, 0, &c);
    assert_eq!(b.routes[0].stats.sent, 1);
    b.routes[0].force_due();
    b.tick(&api, 0, &c);
    assert!(!b.routes[0].stats.warning);
    let r = h.join().unwrap();
    assert_eq!(r.len(), 6);
    assert!(
        r[4].2.contains("ou_other")
            && r[4].2.contains("1 条新私聊")
            && !r[4].2.contains("never transmit")
    );
    assert!(!r[0].2.contains("query"));
}
#[test]
fn four_minute_index_delay_counts_once_and_skips_prestart_messages() {
    let mut b = bound();
    start(&mut b, 0, false, Mode::Count);
    let now = Utc::now().timestamp_millis();
    let rule = b.routes[0].rule;
    b.routes[0].set(rule, now - 270_000);
    let cancel = AtomicBool::new(false);
    let mut late = detail("om_late", "delayed");
    late["data"]["items"][0]["create_time"] = json!((now - 240_000).to_string());
    let mut old = detail("om_old", "before start");
    old["data"]["items"][0]["create_time"] = json!((now - 270_001).to_string());
    let (api, h) = server(vec![
        hits(false, &[]),
        hits(false, &["om_old", "om_late"]),
        old,
        late.clone(),
        late,
        bot(),
        ack(),
        hits(false, &["om_late"]),
    ]);
    b.tick(&api, 0, &cancel);
    assert_eq!(b.routes[0].stats.messages, 0);
    for _ in 0..2 {
        b.routes[0].force_due();
        b.tick(&api, 0, &cancel);
        let s = &b.routes[0].stats;
        assert_eq!((s.messages, s.sent, s.filtered, s.errors), (1, 1, 0, 0));
    }
    let req = h.join().unwrap();
    assert!(req[4].0.contains("om_late"));
    assert!(req[6].2.contains("1 条新私聊"));
}
#[test]
fn search_retry_keeps_delivered_ids_and_accepts_new_dm() {
    let mut b = bound();
    start(&mut b, 0, false, Mode::Count);
    let cancel = AtomicBool::new(false);
    let first = detail("om_first", "old private text");
    let next = detail("om_next", "new private text");
    let last = detail("om_third", "last private text");
    let recovered = hits(false, &["om_first", "om_next", "om_third"]);
    let (api, h) = server(vec![
        hits(false, &["om_first"]),
        first.clone(),
        first,
        bot(),
        ack(),
        json!({"code":9499,"msg":"private diagnostic"}),
        recovered.clone(),
        next.clone(),
        last.clone(),
        next,
        last,
        bot(),
        ack(),
        recovered,
    ]);
    b.tick(&api, 0, &cancel);
    let checked = b.routes[0].stats.checked.unwrap();
    b.routes[0].force_due();
    b.tick(&api, 0, &cancel);
    let route = &b.routes[0];
    assert!(route.rule.enabled && route.stats.warning);
    assert_eq!(route.stats.checked, Some(checked));
    assert_eq!(route.stats.sent, 1);
    assert!(route.stats.message.contains("9499"));
    assert!(route.stats.message.contains("60 秒"));
    assert!(!route.stats.message.contains("private diagnostic"));
    assert!(!route.ready(Utc::now().timestamp_millis() + 30_000));
    for _ in 0..2 {
        b.routes[0].force_due();
        b.tick(&api, 0, &cancel);
        assert!(!b.routes[0].stats.warning);
        assert_eq!(b.routes[0].stats.sent, 2);
        assert_eq!(b.routes[0].stats.messages, 3);
        assert_eq!(b.routes[0].stats.errors, 1);
        assert_eq!(b.routes[0].stats.filtered, 0);
    }
    let requests = h.join().unwrap();
    for i in [7, 9] {
        assert!(requests[i].0.contains("om_next"));
        assert!(requests[i + 1].0.contains("om_third"));
    }
    for (i, count) in [(4, "1 条新私聊"), (12, "2 条新私聊")] {
        assert!(requests[i].2.contains(count));
        assert!(!requests[i].2.contains("private text"));
    }
}
#[test]
fn reverse_preview_targets_a_and_masks_sensitive_text() {
    let mut b = bound();
    start(&mut b, 1, false, Mode::Preview);
    let mut d = detail(
        "om_1",
        "明早开会 https://private.test 消息验证码 987654 @someone",
    );
    d["data"]["items"][0]["sender"]["tenant_key"] = json!("destination");
    let (api, h) = server(vec![hits(false, &["om_1"]), d.clone(), d, bot(), ack()]);
    b.tick(&api, 1, &AtomicBool::new(false));
    assert_eq!(b.routes[1].stats.sent, 1);
    let r = h.join().unwrap();
    assert!(r[3].2.contains("app_a"));
    let body = &r[4].2;
    assert!(body.contains("ou_self") && body.contains("账号 B") && body.contains("明早开会"));
    for secret in ["private.test", "987654", "@someone"] {
        assert!(!body.contains(secret))
    }
}
#[test]
fn preview_uses_only_the_latest_text_in_the_same_batch_and_labels_media_only() {
    let mut b = bound();
    start(&mut b, 0, false, Mode::Preview);
    let stop = AtomicBool::new(false);
    let mut rows = vec![];
    let now = Utc::now().timestamp_millis() - 3000;
    for (i, (id, text)) in [
        ("om_old", "较早的文字"),
        ("om_new", "请核对清单"),
        ("om_img", "private-image"),
        ("om_file", "private-file"),
    ]
    .iter()
    .enumerate()
    {
        let mut row = detail(id, text);
        let m = &mut row["data"]["items"][0];
        m["create_time"] = json!((now + i as i64).to_string());
        if i >= 2 {
            m["msg_type"] = json!(if i == 2 { "image" } else { "file" });
            m["body"]["content"] = json!(json!({"file_key":text}).to_string());
        }
        rows.push(row);
    }
    let file = rows.pop().unwrap();
    let mut res = vec![hits(false, &["om_old", "om_new", "om_img"])];
    res.extend(rows.clone());
    res.extend(rows);
    res.extend([
        bot(),
        ack(),
        hits(false, &["om_file"]),
        file.clone(),
        file,
        bot(),
        ack(),
    ]);
    let (api, h) = server(res);
    b.tick(&api, 0, &stop);
    b.routes[0].force_due();
    b.tick(&api, 0, &stop);
    let req = h.join().unwrap();
    let first = &req[8].2;
    assert!(
        first.contains("3 条新私聊") && first.contains("请核对清单") && first.contains("消息预览")
    );
    assert!(!first.contains("较早的文字") && !first.contains("private-image"));
    let second = &req[13].2;
    assert!(second.contains("本次没有可预览的文字") && second.contains("消息预览"));
    assert!(!second.contains("核对清单") && !second.contains("private-file"));
}
#[test]
fn approved_group_only_direct_mention_no_bot_no_recall() {
    let mut b = bound();
    assert!(b
        .validate(
            0,
            Rule {
                enabled: true,
                group: true,
                dm: false,
                mode: Mode::Count,
                ..Default::default()
            }
        )
        .is_err());
    b.routes[0].groups.insert("oc_room".into(), false);
    start(&mut b, 0, true, Mode::Count);
    let mut page = hits(true, &["om_else", "om_all", "om_bot", "om_del", "om_1"]);
    page["data"]["items"][0]["meta_data"]["chat_id"] = json!("oc_else");
    let mut all = detail("om_all", "x");
    all["data"]["items"][0]["mentions"][0]["id"] = json!("all");
    let mut app = detail("om_bot", "x");
    app["data"]["items"][0]["sender"]["sender_type"] = json!("app");
    let d = detail("om_del", "x");
    let mut recalled = d.clone();
    recalled["data"]["items"][0]["deleted"] = json!(true);
    let valid = detail("om_1", "meeting");
    let (api, h) = server(vec![
        page,
        all,
        app,
        d,
        valid.clone(),
        recalled,
        valid,
        bot(),
        ack(),
    ]);
    b.tick(&api, 0, &AtomicBool::new(false));
    assert_eq!(b.routes[0].stats.sent, 1);
    let r = h.join().unwrap();
    assert_eq!(b.routes[0].stats.messages, 1);
    assert_eq!(b.routes[0].stats.filtered, 3);
    assert!(r[0].2.contains("is_at_me") && r[8].2.contains("1 条新群内 @我"));
    assert!(r.iter().all(|x| !x.0.contains("om_else")));
}
#[test]
fn external_group_scope_accepts_external_member_after_confirmation() {
    let mut b = bound();
    b.routes[0].groups.insert("oc_room".into(), true);
    let rule = Rule {
        enabled: true,
        dm: false,
        group: true,
        external: true,
        mode: Mode::Count,
        ..Default::default()
    };
    b.validate(0, rule).unwrap();
    b.routes[0].set(rule, Utc::now().timestamp_millis() - 60_000);
    let mut d = detail("om_external", "来自外部成员");
    d["data"]["items"][0]["is_external"] = json!(true);
    d["data"]["items"][0]["sender"]["tenant_key"] = json!("partner");
    let (api, h) = server(vec![
        hits(true, &["om_external"]),
        d.clone(),
        d,
        bot(),
        ack(),
    ]);
    b.tick(&api, 0, &AtomicBool::new(false));
    assert_eq!(b.routes[0].stats.messages, 1);
    let requests = h.join().unwrap();
    assert!(requests
        .last()
        .is_some_and(|x| x.2.contains("1 条新群内 @我")));
}
#[test]
fn uncertain_send_disables_route_and_disconnect_clears_pair() {
    let mut b = bound();
    start(&mut b, 0, false, Mode::Count);
    let d = detail("om_1", "private");
    let (api, h) = server(vec![
        hits(false, &["om_1"]),
        d.clone(),
        d,
        bot(),
        json!({"code":0,"data":{}}),
    ]);
    let c = AtomicBool::new(true);
    b.tick(&api, 0, &c);
    assert!(b.routes[0].stats.checked.is_none());
    c.store(false, std::sync::atomic::Ordering::Release);
    b.tick(&api, 0, &c);
    assert!(!b.routes[0].rule.enabled && b.routes[0].stats.warning);
    assert_eq!(h.join().unwrap().len(), 5);
    start(&mut b, 1, false, Mode::Digest);
    b.run(&api, action("disconnect", 0), &c).unwrap();
    assert!(b.routes.iter().all(|r| !r.rule.enabled));
}
#[test]
fn saved_account_has_no_live_access_token_and_must_renew() {
    let x = user("ou_a", "source", "cli_app");
    let raw = serde_json::to_string(&x).unwrap();
    assert!(!raw.contains("test-user"));
    let restored: Account = serde_json::from_str(&raw).unwrap();
    assert!(restored.needs_refresh() && restored.renewable());
}
#[test]
fn auto_delivery_requires_confirmed_target_and_valid_scope() {
    let mut b = bound();
    b.slots[1].as_mut().unwrap().verified = false;
    let r = Rule {
        enabled: true,
        dm: true,
        group: false,
        mode: Mode::Count,
        ..Default::default()
    };
    assert!(b.validate(0, r).is_err());
    assert!(b.validate(1, r).is_ok());
    assert!(b.validate(1, Rule { dm: false, ..r }).is_err());
}
static VAULT_TEST: std::sync::Mutex<()> = std::sync::Mutex::new(());
#[test]
fn vault_pair_roundtrip_pause_torn_commit_and_erase() {
    let _guard = VAULT_TEST.lock().unwrap_or_else(|e| e.into_inner());
    let marker = std::env::temp_dir().join(format!("lark-test-{}", uuid()));
    let mut b = bound();
    b.vault.path = Some(marker.clone());
    b.routes[0].alias = "研发部".into();
    b.routes[0].groups.insert("oc_legacy".into(), false);
    start(&mut b, 0, false, Mode::Count);
    b.save().unwrap();
    let old_entry = crate::vault::entry(0).unwrap();
    let mut old: Value = serde_json::from_slice(&old_entry.get_secret().unwrap()).unwrap();
    old.as_object_mut().unwrap().remove("groups");
    old["room"] = json!("oc_legacy");
    old["room_external"] = json!(true);
    old_entry
        .set_secret(&serde_json::to_vec(&old).unwrap())
        .unwrap();
    crate::vault::entry(crate::MAX)
        .unwrap()
        .delete_credential()
        .unwrap();
    let mut legacy = Bridge::default();
    legacy.load(marker.clone()).unwrap();
    assert!(legacy.routes[0].rule.enabled);
    assert_eq!(legacy.routes[0].groups.get("oc_legacy"), Some(&true));
    assert_eq!(legacy.routes[0].alias, "研发部");
    b.routes[0].groups.insert("oc_second".into(), true);
    b.routes[0].filters.insert(
        "oc_second".into(),
        crate::monitor::Filter::Keywords(vec!["验收".into()]),
    );
    b.routes[0].rule.days = 31;
    third(&mut b);
    b.slots[2].as_mut().unwrap().trust.days = -1;
    b.extras[2].people = vec!["id".repeat(60); 48];
    b.routes[0].rule.also = 4;
    b.save().unwrap();
    let mut next = Bridge::default();
    next.load(marker.clone()).unwrap();
    assert_eq!(next.snapshot().len(), 3);
    assert_eq!(next.routes[0].groups, b.routes[0].groups);
    assert_eq!(next.routes[0].filters, b.routes[0].filters);
    assert_eq!(next.routes[0].rule.days, 31);
    assert_eq!(next.routes[0].alias, "研发部");
    assert_eq!(next.extras[2].people.len(), 48);
    assert!(!next.slots[2].as_ref().unwrap().trusted());
    assert!(next.switch(Some(2)).is_err());
    assert!(next.routes[0].rule.enabled && next.slots[1].as_ref().unwrap().verified);
    assert!(next.slots[0].as_ref().unwrap().user.needs_refresh());
    next.update(0, "pause", None).unwrap();
    let mut paused = Bridge::default();
    paused.load(marker.clone()).unwrap();
    assert!(paused.vault.enabled && !paused.routes[0].rule.enabled);
    let file = std::fs::read_to_string(&marker).unwrap();
    assert!(uuid::Uuid::parse_str(&file).is_ok());
    std::fs::write(&marker, uuid()).unwrap();
    let mut other = Bridge::default();
    assert!(other.load(marker.clone()).is_err());
    assert!(other.slots.iter().all(Option::is_none));
    other.forget().unwrap();
    assert!(!marker.exists());
    assert!(crate::vault::entry(1).unwrap().get_secret().is_err());
}

#[test]
fn paused_routes_are_explicit_and_log_is_bounded() {
    let mut b = bound();
    start(&mut b, 0, false, Mode::Summary);
    b.update(0, "suspend", None).unwrap();
    assert!(b.routes[0].paused && !b.routes[1].paused);
    b.slots[1].as_mut().unwrap().verified = false;
    assert!(b.update(0, "resume", None).is_err());
    b.slots[1].as_mut().unwrap().verified = true;
    b.update(0, "resume", None).unwrap();
    assert!(b.routes[0].rule.enabled && !b.routes[1].rule.enabled);
    assert_eq!(b.routes[0].rule.mode, Mode::Summary);
    for _ in 0..120 {
        b.routes[0].mark();
    }
    assert_eq!(b.routes[0].log.len(), 100);
    b.update(0, "clear", None).unwrap();
    assert!(b.routes[0].log.is_empty() && b.routes[0].rule.enabled);
    b.update(0, "pause", None).unwrap();
    b.update(0, "resume", None).unwrap();
    assert!(!b.routes[0].rule.enabled);
    assert!(b.routes[1..].iter().all(|r| r.log.is_empty()));
}
#[test]
fn optional_history_does_not_block_search_or_leak_content() {
    let mut b = bound();
    start(&mut b, 0, false, Mode::Count);
    b.routes[0].rule.verify = true;
    let d = detail("om_1", "never in logs");
    let (api, h) = server(vec![
        hits(false, &["om_1"]),
        d.clone(),
        json!({"code":99991672,"msg":"private error"}),
        d,
        bot(),
        ack(),
    ]);
    b.tick(&api, 0, &AtomicBool::new(false));
    let s = &b.routes[0].stats;
    assert!(s.warning && s.limited && s.sent == 1);
    let req = h.join().unwrap();
    assert!(
        req[2].0.contains("container_id=oc_room")
            && req[2].0.contains("start_time=")
            && req[2].1.contains("test-user")
    );
    let logs = serde_json::to_string(&b.routes[0].log).unwrap();
    for item in [
        "never in logs",
        "oc_room",
        "test-user",
        "private error",
        "om_1",
    ] {
        assert!(!logs.contains(item))
    }
}
#[test]
fn history_requires_matching_room_sender_and_delivery_recheck() {
    let mut b = bound();
    start(&mut b, 0, false, Mode::Count);
    b.routes[0].rule.verify = true;
    let d = detail("om_1", "a");
    let good = detail("om_2", "b");
    let mut bad = detail("om_3", "c");
    bad["data"]["items"][0]["sender"]["tenant_key"] = json!("other");
    bad["data"]["items"][0]["is_external"] = json!(true);
    let mut wrong = detail("om_4", "d");
    wrong["data"]["items"][0]["chat_id"] = json!("oc_else");
    let history = json!({"code":0,"data":{"has_more":false,"items":[d["data"]["items"][0],good["data"]["items"][0],bad["data"]["items"][0],wrong["data"]["items"][0]]}});
    let (api, h) = server(vec![
        hits(false, &["om_1"]),
        d.clone(),
        history,
        d,
        good,
        bot(),
        ack(),
    ]);
    b.tick(&api, 0, &AtomicBool::new(false));
    let s = &b.routes[0].stats;
    assert_eq!((s.sent, s.messages, s.recovered), (1, 2, 1));
    let req = h.join().unwrap();
    assert!(req[6].2.contains("2 条新私聊"));
}
#[test]
fn separate_delivery_and_interval() {
    let mut b = bound();
    start(&mut b, 0, false, Mode::Count);
    b.routes[0].rule.separate = true;
    b.routes[0].rule.interval = 120;
    let d = detail("om_1", "a");
    let e = detail("om_2", "b");
    let (api, h) = server(vec![
        hits(false, &["om_1", "om_2"]),
        d.clone(),
        e.clone(),
        d,
        bot(),
        ack(),
        e,
        bot(),
        ack(),
    ]);
    b.tick(&api, 0, &AtomicBool::new(false));
    let s = &b.routes[0].stats;
    assert_eq!((s.sent, s.messages), (2, 2));
    assert_eq!(b.routes[0].next().unwrap() - s.checked.unwrap(), 120_000);
    let r = h.join().unwrap();
    assert!(r[5].2.contains("1 条新私聊") && r[8].2.contains("1 条新私聊"));
}
#[test]
fn quiet_hours_and_legacy_defaults() {
    use chrono::TimeZone;
    let mut rule: Rule =
        serde_json::from_value(json!({"enabled":true,"dm":true,"group":false,"mode":"count"}))
            .unwrap();
    assert!(
        rule.valid()
            && rule.interval == 30
            && !rule.verify
            && !rule.separate
            && rule.quiet.is_none()
    );
    rule.quiet = Some([1320, 480]);
    let at = |h| {
        chrono::Local
            .with_ymd_and_hms(2026, 12, 24, h, 0, 0)
            .unwrap()
            .timestamp_millis()
    };
    assert!(rule.muted(at(22)) && rule.muted(at(3)) && !rule.muted(at(8)) && !rule.muted(at(21)));
    rule.quiet = Some([480, 720]);
    assert!(rule.muted(at(8)) && !rule.muted(at(12)));
    rule.quiet = Some([20, 20]);
    assert!(!rule.valid());
    rule.quiet = None;
    rule.interval = 1;
    assert!(!rule.valid());
}

fn calendar_rule() -> Rule {
    Rule {
        enabled: true,
        calendar: Some(crate::calendar::Plan {
            minutes: 10,
            titles: false,
            morning: None,
            tentative: false,
            changes: false,
        }),
        ..Default::default()
    }
}
fn primary_response() -> Value {
    json!({"code":0,"data":{"calendars":[{"user_id":"ou_self","calendar":{"type":"primary","calendar_id":"test@group.calendar.feishu.cn"}}]}})
}
#[test]
fn calendar_only_sends_one_private_card_and_uses_user_token() {
    let mut b = bound();
    let rule = calendar_rule();
    assert!(b.validate(0, rule).is_err());
    b.slots[0].as_mut().unwrap().calendar = true;
    b.update(0, "enable", Some(rule)).unwrap();
    let now = Utc::now().timestamp();
    let event = json!({"event_id":"simulated-id","start_time":{"timestamp":(now+280).to_string()},"end_time":{"timestamp":(now+860).to_string()},"summary":"hidden words","status":"confirmed","visibility":"public"});
    let events = json!({"code":0,"data":{"items":[event]}});
    let (api, h) = server(vec![
        primary_response(),
        events.clone(),
        bot(),
        ack(),
        primary_response(),
        events,
    ]);
    for _ in 0..2 {
        b.routes[0].set(rule, now * 1000 - 60000);
        b.tick(&api, 0, &AtomicBool::new(false));
        assert!(!b.routes[0].stats.warning);
    }
    let r = h.join().unwrap();
    assert!(
        r[0].0.starts_with("POST /calendar/v4/calendars/primary")
            && r[0].1.contains("Bearer test-user")
    );
    assert!(r[1].0.contains("/events/instance_view?start_time=") && r[1].0.contains("end_time="));
    let data: Value = serde_json::from_str(&r[3].2).unwrap();
    assert_eq!(data["msg_type"], "interactive");
    assert_eq!(data["receive_id"], "ou_other");
    assert!(!r[3].2.contains("hidden words") && !r[3].2.contains("simulated-id"));
    assert!(uuid::Uuid::parse_str(data["uuid"].as_str().unwrap()).is_ok());
    assert_eq!(b.routes[0].stats.sent, 0);
    let card: Value = serde_json::from_str(data["content"].as_str().unwrap()).unwrap();
    assert_eq!(card["config"]["enable_forward"], false);
    assert_eq!(card["elements"][0]["text"]["tag"], "plain_text");
}
#[test]
fn calendar_failure_does_not_block_chat() {
    let mut b = bound();
    b.slots[0].as_mut().unwrap().calendar = true;
    let r = Rule {
        dm: true,
        ..calendar_rule()
    };
    b.routes[0].set(r, Utc::now().timestamp_millis() - 60000);
    let mut bad = primary_response();
    bad["data"]["calendars"][0]["user_id"] = json!("ou_wrong");
    let d = detail("om_1", "secret");
    let (api, h) = server(vec![
        bad,
        hits(false, &["om_1"]),
        d.clone(),
        d,
        bot(),
        ack(),
    ]);
    b.tick(&api, 0, &AtomicBool::new(false));
    let req = h.join().unwrap();
    let s = &b.routes[0].stats;
    assert!(s.warning && s.sent == 1 && s.calendar_sent == 0 && !s.calendar_error.is_empty());
    assert!(req[5].2.contains("interactive") && !req[5].2.contains("secret"));
}

#[test]
fn tray_resume_one_never_revives_the_other_or_a_stopped_route() {
    let mut b = bound();
    start(&mut b, 0, false, Mode::Count);
    start(&mut b, 1, false, Mode::Preview);
    b.update(0, "suspend_one", None).unwrap();
    assert!(b.routes[0].paused && b.routes[1].rule.enabled);
    b.update(1, "suspend_one", None).unwrap();
    b.slots[1].as_mut().unwrap().verified = false;
    assert!(b.update(0, "resume_one", None).is_err());
    b.update(1, "resume_one", None).unwrap();
    assert!(b.routes[0].paused && b.routes[1].rule.enabled);
    b.update(0, "stop", None).unwrap();
    b.slots[1].as_mut().unwrap().verified = true;
    b.update(0, "resume_one", None).unwrap();
    assert!(!b.routes[0].rule.enabled && !b.routes[0].paused);
}

#[test]
fn tray_changes_keep_stats_and_only_reduce_content() {
    use crate::quick::Setting::*;
    let mut b = bound();
    start(&mut b, 0, false, Mode::Digest);
    b.routes[0].stats.messages = 9;
    b.adjust(0, Interval(15)).unwrap();
    b.adjust(0, Separate(true)).unwrap();
    b.adjust(0, Counts).unwrap();
    let r = b.routes[0].rule;
    assert!(r.separate && r.interval == 15 && r.mode == Mode::Count && r.enabled);
    assert_eq!(b.routes[0].stats.messages, 9);
    assert!(b.adjust(0, Lead(15)).is_err());
    assert!(b.adjust(0, Interval(1)).is_err());
    assert!(b.adjust(1, Interval(60)).is_err());
    assert_eq!(b.routes[0].rule, r);
    assert!(!b.routes[1].rule.enabled);
}

#[test]
fn tray_calendar_cannot_enable_chat_or_unapproved_lead() {
    use crate::quick::Setting::*;
    let mut b = bound();
    let mut r = calendar_rule();
    r.calendar.as_mut().unwrap().titles = true;
    b.slots[0].as_mut().unwrap().calendar = true;
    b.update(0, "enable", Some(r)).unwrap();
    b.adjust(0, HideTitles).unwrap();
    b.adjust(0, Lead(30)).unwrap();
    assert!(b.adjust(0, Lead(90)).is_err());
    assert!(b.adjust(0, Separate(true)).is_err());
    let plan = b.routes[0].rule.calendar.unwrap();
    assert_eq!(plan.minutes, 30);
    assert!(!plan.titles && !b.routes[0].rule.dm);
}

fn third(b: &mut Bridge) {
    b.bind(2, user("ou_third", "third", "app_c")).unwrap();
    let x = b.slots[2].as_mut().unwrap();
    x.confirmed = true;
    ready_slot(x);
    x.trust.at = Utc::now().timestamp();
}
#[test]
fn switching_and_receiver_trust_are_scoped() {
    let mut b = bound();
    third(&mut b);
    let r = Rule {
        enabled: true,
        dm: true,
        target: Some(1),
        ..Default::default()
    };
    assert!(b.update(1, "enable", Some(r)).is_err());
    b.update(0, "enable", Some(Rule { also: 4, ..r })).unwrap();
    b.update(2, "enable", Some(r)).unwrap();
    b.switch(Some(1)).unwrap();
    assert!(b.selected(0) && b.selected(2));
    assert!(b.switch(Some(0)).is_err());
    assert_eq!(b.work, Some(1));
    b.switch(Some(2)).unwrap();
    assert!(b.selected(0) && !b.selected(2));
    assert_eq!(b.target(0, b.routes[0].rule), 2);
    let t = &mut b.slots[2].as_mut().unwrap().trust;
    t.days = 7;
    t.at -= 604801;
    assert!(b.expire());
    assert!(b.routes[0].paused && b.routes[2].rule.enabled);
    b.switch(None).unwrap();
    assert!(b.update(0, "resume_one", None).is_ok());
    assert!(b.switch(Some(2)).is_err());
    b.detach(2);
    assert!(!b.routes[2].rule.enabled && b.routes[0].rule.enabled && b.routes[0].rule.also == 0);
    third(&mut b);
    assert!(b.switch(Some(2)).is_err());
}
#[test]
fn scope_grants_and_receiving_only_renewal() {
    let mut b = bound();
    let slot = b.slots[1].as_mut().unwrap();
    slot.user.refresh_until = Some(Utc::now().timestamp() + 900);
    let (api, h) = server(vec![
        bot(),
        json!({"code":0,"data":{"scopes":[{"grant_status":1,"scope_name":"scope1"},{"grant_status":2,"scope_name":"scope2"}]}}),
        json!({"code":0,"access_token":"updated","refresh_token":"rotated","expires_in":7200,"refresh_token_expires_in":604800}),
        json!({"code":0,"data":{"open_id":"ou_other","tenant_key":"destination"}}),
    ]);
    assert_eq!(api.scopes(&slot.user.app, false).unwrap(), vec!["scope1"]);
    b.maintain(&api, 1);
    b.maintain(&api, 1);
    assert_eq!(
        b.slots[1].as_ref().unwrap().user.refresh.as_deref(),
        Some("rotated")
    );
    assert_eq!(h.join().unwrap().len(), 4);
}
#[test]
fn meeting_shields_urgent_then_rechecks_three_without_text() {
    let mut b = bound();
    start(&mut b, 0, false, Mode::Preview);
    b.extras[0].keywords = vec!["urgent".into(), "deadline".into()];
    b.mode("meeting", 30).unwrap();
    b.mode("shield", 1).unwrap();
    let ids = ["om_a", "om_b", "om_c", "om_d"];
    let ds = ids.map(|id| {
        detail(
            id,
            if id == "om_d" {
                "URGENT deadline private"
            } else {
                "private"
            },
        )
    });
    let mut items = vec![hits(false, &ids)];
    items.extend(ds.clone());
    items.extend(ds.clone());
    items.extend([bot(), ack()]);
    items.extend(ds[..3].iter().cloned());
    items.extend([bot(), ack(), hits(false, &ids)]);
    let (api, h) = server(items);
    let c = AtomicBool::new(false);
    b.tick(&api, 0, &c);
    assert_eq!(b.routes[0].focus.held.len(), 3);
    assert_eq!(b.routes[0].stats.messages, 1);
    b.mode("meeting", 0).unwrap();
    b.tick(&api, 0, &c);
    assert_eq!(b.routes[0].stats.messages, 4);
    assert_eq!(b.routes[0].stats.sent, 2);
    let rec = h.join().unwrap();
    assert!(
        rec[10].2.contains("重点")
            && rec[10].2.contains("仅计数")
            && !rec[10].2.contains("private")
    );
    assert!(rec[15].2.contains("3 条私聊") && !rec[15].2.contains("private"));
}
#[test]
fn read_only_then_confirm_one_missing_message_preserves_deduplication() {
    let mut b = bound();
    start(&mut b, 0, false, Mode::Preview);
    b.routes[0].rule.verify = true;
    let stop = AtomicBool::new(false);
    let first = detail("om_first", "a");
    let last = detail("om_last", "b");
    let extra = detail("om_extra", "must stay local");
    let history = json!({"code":0,"data":{"has_more":false,"items":[first["data"]["items"][0],extra["data"]["items"][0],last["data"]["items"][0]]}});
    let (api, h) = server(vec![
        hits(false, &["om_first", "om_last"]),
        first.clone(),
        last.clone(),
        json!({"code":0,"data":{"has_more":false,"items":[]}}),
        first,
        last,
        bot(),
        ack(),
        history.clone(),
        extra,
        bot(),
        ack(),
        history,
    ]);
    b.tick(&api, 0, &stop);
    let q = b.review(&api, 0, &stop, None).unwrap();
    assert_eq!(q["count"], 1);
    assert_eq!(b.routes[0].stats.messages, 2);
    let token = q["tag"].as_str().unwrap().to_owned();
    let res = b.review(&api, 0, &stop, Some(token.clone())).unwrap();
    assert_eq!(res["sent"], 1);
    assert_eq!(b.routes[0].stats.messages, 3);
    assert!(b.review(&api, 0, &stop, Some(token)).is_err());
    assert_eq!(b.review(&api, 0, &stop, None).unwrap()["count"], 0);
    let rec = h.join().unwrap();
    assert!(rec[11].2.contains("复核补入") && !rec[11].2.contains("must stay local"));
}
#[test]
fn materials_include_connected_cross_tenant_dm_and_mask_numbers_without_sending() {
    let b = bound();
    let mut other = detail("om_other", "business notes");
    other["data"]["items"][0]["sender"]["tenant_key"] = json!("destination");
    let (api, h) = server(vec![
        hits(false, &["om_one", "om_other"]),
        detail("om_one", "号码 15512345678"),
        other,
    ]);
    let rows = crate::review::recent(&api, &b.slots[0].as_ref().unwrap().user).unwrap();
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().all(|row| !row.1.contains("15512345678")));
    assert_eq!(h.join().unwrap().len(), 3);
}

#[test]
fn pkce_rejection_is_final_and_redacted() {
    let (api, h) = server(vec![
        json!({"code":20049,"error":"invalid_grant","error_description":"private-detail"}),
    ]);
    let auth = oauth::Authorization::new("cli_example", true);
    let err = api
        .login(
            user("x", "x", "cli_example").app,
            "fake-code",
            &auth.verifier,
        )
        .err()
        .unwrap();
    assert!(err.contains("20049") && err.contains("PKCE"));
    for value in [
        "private-detail",
        "fake-code",
        "test-app-secret",
        auth.verifier.as_str(),
    ] {
        assert!(!err.contains(value));
    }
    assert_eq!(h.join().unwrap().len(), 1);
}

#[test]
fn day_run_is_limited_and_survives_pause_without_extending_time() {
    let mut bridge = bound();
    let r = Rule {
        enabled: true,
        dm: true,
        verify: true,
        ..Default::default()
    };
    assert!(bridge
        .update(
            0,
            "enable_day",
            Some(Rule {
                mode: Mode::Summary,
                ..r
            })
        )
        .is_err());
    let now = Utc::now().timestamp_millis();
    bridge.update(0, "enable_day", Some(r)).unwrap();
    let rule = bridge.routes[0].rule;
    let end = rule.until.unwrap();
    assert!((now + 86400000..=Utc::now().timestamp_millis() + 86400000).contains(&end));
    let saved: Rule = serde_json::from_str(&serde_json::to_string(&rule).unwrap()).unwrap();
    assert_eq!(saved.until, Some(end));
    assert!(!saved.muted(end - 1) && saved.muted(end));
    assert!(saved.expired(end - 86400001));
    assert!(!bridge.routes[0].ready(end));
    bridge.update(0, "suspend_one", None).unwrap();
    bridge.update(0, "resume_one", None).unwrap();
    assert_eq!(bridge.routes[0].rule.until, Some(end));
    bridge.update(0, "suspend_one", None).unwrap();
    let route = &mut bridge.routes[0];
    assert!(!route.finish_if_due(end - 1));
    assert!(route.finish_if_due(end + 60000));
    assert!(!route.paused && !route.rule.enabled && route.rule.until.is_none());
    assert!(route.stats.message.contains("24 小时已到"));
    bridge.update(0, "resume", None).unwrap();
    assert!(!bridge.routes[0].rule.enabled);
    bridge.update(0, "enable", Some(r)).unwrap();
    assert!(bridge.routes[0].rule.until.is_none());
}
#[test]
fn expired_day_run_cannot_poll_on_reload() {
    let mut b = bound();
    let end = Utc::now().timestamp_millis() - 1;
    b.routes[0].set(
        Rule {
            enabled: true,
            dm: true,
            until: Some(end),
            ..Default::default()
        },
        end - 86400000,
    );
    assert!(b.expire());
    assert!(!b.routes[0].rule.enabled);
    assert!(!b.expire());
}
#[test]
fn enable_and_reopen_check_each_recipient_without_sending_any_card() {
    let mut b = bound();
    third(&mut b);
    let r = Rule {
        enabled: true,
        dm: true,
        also: 4,
        verify: true,
        interval: 60,
        ..Default::default()
    };
    for x in b.slots.iter_mut().flatten() {
        x.verified = false;
        x.preflight = None;
        x.scopes = None;
    }
    let (api, h) = server(vec![
        bot(),
        send_scope(),
        bot(),
        json!({"code":0,"data":{"scopes":[]}}),
    ]);
    assert!(b
        .enable_checked(&api, 0, "enable", r)
        .unwrap_err()
        .contains("发送权限"));
    assert!(!b.routes[0].rule.enabled && !b.slots[1].as_ref().unwrap().verified);
    h.join().unwrap();
    for _ in 0..2 {
        let (api, h) = server(vec![bot(), send_scope(), bot(), send_scope()]);
        b.enable_checked(&api, 0, "enable", r).unwrap();
        assert!(h
            .join()
            .unwrap()
            .iter()
            .all(|x| !x.0.contains("/im/v1/messages")));
        assert!(b.routes[0].rule.enabled && b.slots[1].as_ref().unwrap().preflight.is_none());
        b.update(0, "stop", None).unwrap();
        assert!(b.routes[0].rule.verify && b.routes[0].rule.interval == 60);
    }
}
#[test]
fn only_bot_receipt_grants_preflight_without_changing_trust() {
    let mut b = bound();
    let c = AtomicBool::new(false);
    let (api, h) = server(vec![bot(), send_scope(), bot(), ack()]);
    b.run(&api, action("preflight", 1), &c).unwrap();
    let requests = h.join().unwrap();
    assert!(requests[3].2.contains("接收测试卡") && requests[3].2.contains("ou_other"));
    let x = b.slots[1].as_ref().unwrap();
    assert!(x.preflight_ok() && x.trust.at == 0);
    assert!(b
        .run(&api, action("preflight", 1), &c)
        .unwrap_err()
        .contains("一分钟"));
    b.slots[1].as_mut().unwrap().verified = false;
    assert!(b.slots[1].as_ref().unwrap().preflight_ok());
    b.slots[1].as_mut().unwrap().confirmed = false;
    assert!(!b.slots[1].as_ref().unwrap().preflight_ok());
}
#[test]
fn missing_scope_or_receipt_invalidates_preflight() {
    for responses in [
        vec![bot(), json!({"code":0,"data":{"scopes":[]}})],
        vec![bot(), send_scope(), bot(), json!({"code":0,"data":{}})],
        vec![bot(), json!({"code":999})],
    ] {
        let mut b = bound();
        let (api, h) = server(responses);
        assert!(b
            .run(&api, action("preflight", 1), &AtomicBool::new(false))
            .is_err());
        assert!(!b.slots[1].as_ref().unwrap().preflight_ok());
        h.join().unwrap();
    }
}
#[test]
fn external_scope_is_bound_to_the_tested_room_and_removed_with_it() {
    let mut b = bound();
    let r = Rule {
        enabled: true,
        dm: false,
        group: true,
        external: true,
        ..Default::default()
    };
    b.routes[0].groups.insert("oc_room".into(), false);
    assert!(b.validate(0, r).is_err());
    let (api, _) = server(vec![]);
    b.run(&api, action("start", 0), &AtomicBool::new(false))
        .unwrap();
    let trial = b.slots[0].as_mut().unwrap().trial.as_mut().unwrap();
    trial.group = true;
    trial.external = true;
    trial.result = Some(Counts {
        at: 1,
        rooms: HashSet::from(["oc_room".into()]),
        ..Default::default()
    });
    assert!(b.update(0, "approve_room", None).is_err());
    b.update(0, "approve_external_room", None).unwrap();
    b.update(0, "enable", Some(r)).unwrap();
    b.update(0, "stop", None).unwrap();
    b.change_group(0, "oc_room", None).unwrap();
    let route = &b.routes[0];
    assert!(
        route.groups.is_empty()
            && !route.groups.values().any(|v| *v)
            && !route.rule.external
            && route.rule.valid()
    );
}

#[test]
fn failed_detail_survives_empty_search_and_outage_without_duplicate() {
    let mut b = bound();
    start(&mut b, 0, false, Mode::Count);
    let stop = AtomicBool::new(false);
    let a = detail("om_a", "first");
    let c = detail("om_c", "third");
    let middle = detail("om_b", "second");
    let page = hits(false, &["om_a", "om_b", "om_c"]);
    let (api, h) = server(vec![
        page.clone(),
        a.clone(),
        json!({"code":0,"data":{"items":[]}}),
        c.clone(),
        a,
        c,
        bot(),
        ack(),
        json!({"code":9499}),
        hits(false, &[]),
        middle.clone(),
        middle,
        bot(),
        ack(),
        page,
    ]);
    for expected in [(2, 1, 1), (2, 1, 1), (3, 2, 0), (3, 2, 0)] {
        b.routes[0].force_due();
        b.tick(&api, 0, &stop);
        let s = &b.routes[0].stats;
        assert_eq!((s.messages, s.sent, s.pending), expected);
    }
    assert_eq!(b.routes[0].stats.recovered, 1);
    let log = h.join().unwrap();
    assert!(log[7].2.contains("2 条新私聊") && log[13].2.contains("1 条新私聊"));
}
#[test]
fn backlog_of_one_hundred_from_four_pages_survives_empty_search() {
    let mut b = bound();
    start(&mut b, 0, false, Mode::Count);
    let ids: Vec<String> = (0..100).map(|k| format!("om_{k:03}")).collect();
    let rows: Vec<&str> = ids.iter().map(String::as_str).collect();
    let mut replies = vec![];
    for (i, part) in rows.chunks(30).enumerate() {
        let mut page = hits(false, part);
        if i < 3 {
            page["data"]["has_more"] = json!(true);
            page["data"]["page_token"] = json!(format!("p{i}"));
        }
        replies.push(page);
    }
    for (i, part) in rows.chunks(20).enumerate() {
        if i > 0 {
            replies.push(hits(false, &[]));
        }
        let batch: Vec<_> = part.iter().map(|id| detail(id, "private")).collect();
        replies.extend(batch.clone());
        replies.extend(batch);
        replies.extend([bot(), ack()]);
    }
    replies.push(hits(false, &rows[..30]));
    let (api, h) = server(replies);
    for i in 1..=6 {
        b.routes[0].force_due();
        b.tick(&api, 0, &AtomicBool::new(false));
        let s = &b.routes[0].stats;
        assert_eq!(
            (s.messages, s.sent, s.pending),
            (20 * i.min(5), i.min(5), 100 - 20 * i.min(5))
        );
    }
    let requests = h.join().unwrap();
    assert_eq!(
        requests
            .iter()
            .filter(|r| r.2.contains("20 条新私聊"))
            .count(),
        5
    );
    assert_eq!(b.routes[0].seen.len(), 100);
}
#[test]
fn external_group_does_not_grant_another_room_external_access() {
    let mut b = bound();
    b.change_group(0, "oc_room", Some(false)).unwrap();
    b.change_group(0, "oc_other", Some(true)).unwrap();
    let rule = Rule {
        enabled: true,
        dm: false,
        group: true,
        external: true,
        ..Default::default()
    };
    b.routes[0].set(rule, Utc::now().timestamp_millis() - 60_000);
    assert!(b.change_group(0, "oc_room", None).is_err());
    let mut hits = hits(true, &["om_blocked", "om_outside", "om_inside"]);
    hits["data"]["items"][1]["meta_data"]["chat_id"] = json!("oc_other");
    let external = |id: &str, room: &str| {
        let mut d = detail(id, "private");
        let row = &mut d["data"]["items"][0];
        row["is_external"] = json!(true);
        row["sender"]["tenant_key"] = json!("other");
        row["chat_id"] = json!(room);
        d
    };
    let blocked = external("om_blocked", "oc_room");
    let outside = external("om_outside", "oc_other");
    let mut inside = detail("om_inside", "private");
    inside["data"]["items"][0]["create_time"] =
        json!((Utc::now().timestamp_millis() - 500).to_string());
    let (api, h) = server(vec![
        hits,
        blocked,
        outside.clone(),
        inside.clone(),
        outside,
        bot(),
        ack(),
        inside,
        bot(),
        ack(),
    ]);
    b.tick(&api, 0, &AtomicBool::new(false));
    let s = &b.routes[0].stats;
    assert_eq!((s.messages, s.sent, s.filtered), (2, 2, 1));
    assert_eq!(
        h.join()
            .unwrap()
            .iter()
            .filter(|r| r.2.contains("1 条新群内 @我"))
            .count(),
        2
    );
}
#[test]
fn switching_directions_drops_a_pending_retry() {
    let mut b = bound();
    third(&mut b);
    start(&mut b, 0, false, Mode::Count);
    b.routes[0].rule.also = 4;
    let (api, h) = server(vec![
        hits(false, &["om_late"]),
        json!({"code":0,"data":{"items":[]}}),
        hits(false, &[]),
    ]);
    let stop = AtomicBool::new(false);
    b.tick(&api, 0, &stop);
    assert_eq!(b.routes[0].stats.pending, 1);
    b.switch(Some(2)).unwrap();
    b.routes[0].force_due();
    b.tick(&api, 0, &stop);
    assert_eq!((b.routes[0].stats.pending, b.routes[0].stats.sent), (0, 0));
    assert_eq!(h.join().unwrap().len(), 3);
}

#[test]
fn keyword_filter_rechecks_edits_and_excludes_external_members_and_other_groups() {
    use crate::monitor::Filter;
    let mut b = bound();
    b.change_group(0, "oc_room", Some(false)).unwrap();
    b.routes[0]
        .filters
        .insert("oc_room".into(), Filter::Keywords(vec!["API".into()]));
    start(&mut b, 0, true, Mode::Count);
    let plain = |id: &str, body: &str| {
        let mut v = detail(id, body);
        v["data"]["items"][0]["mentions"] = json!([]);
        v
    };
    let mut page = hits(
        true,
        &["om_no", "om_external", "om_edited", "om_yes", "om_skip"],
    );
    page["data"]["items"][4]["meta_data"]["chat_id"] = json!("oc_unapproved");
    let mut outside = plain("om_external", "api");
    outside["data"]["items"][0]["sender"]["tenant_key"] = json!("other");
    // Rechecks run in creation order. Keep the scripted responses independent
    // of whether fixture construction crosses a millisecond boundary.
    let now = Utc::now().timestamp_millis();
    let mut edited = plain("om_edited", "api");
    edited["data"]["items"][0]["create_time"] = json!((now - 2000).to_string());
    let mut yes = plain("om_yes", "api secret sample");
    yes["data"]["items"][0]["create_time"] = json!((now - 1000).to_string());
    let mut changed = edited.clone();
    changed["data"]["items"][0]["body"] = json!({"content":"{\"text\":\"gone\"}"});
    let (api, h) = server(vec![
        page,
        plain("om_no", "nothing"),
        outside,
        edited,
        yes.clone(),
        changed,
        yes,
        bot(),
        ack(),
    ]);
    b.tick(&api, 0, &AtomicBool::new(false));
    let s = &b.routes[0].stats;
    assert_eq!((s.messages, s.sent, s.filtered), (1, 1, 3));
    let r = h.join().unwrap();
    assert!(!r[0].2.contains("is_at_me"));
    assert!(!r.iter().any(|x| x.0.contains("om_skip")));
    assert!(r[8].2.contains("群消息") && !r[8].2.contains("secret sample"));
}
#[test]
fn ordinary_group_post_not_urgent_even_with_mentions_priority() {
    use crate::monitor::Filter;
    let mut b = bound();
    b.change_group(0, "oc_room", Some(false)).unwrap();
    b.routes[0].filters.insert("oc_room".into(), Filter::All);
    start(&mut b, 0, true, Mode::Count);
    b.extras[0].urgent_at = true;
    b.meeting = Utc::now().timestamp_millis() + 60000;
    let mut m = detail("om_plain", "hello");
    m["data"]["items"][0]["mentions"] = json!([]);
    let (api, h) = server(vec![hits(true, &["om_plain"]), m.clone(), m]);
    b.tick(&api, 0, &AtomicBool::new(false));
    assert_eq!(b.routes[0].focus.held.len(), 1);
    assert!(b.routes[0].focus.contacts.is_empty());
    assert_eq!(b.routes[0].stats.sent, 0);
    assert_eq!(h.join().unwrap().len(), 3);
}
#[test]
fn quick_nights_preserve_an_existing_custom_schedule() {
    let mut b = bound();
    start(&mut b, 0, false, Mode::Count);
    b.adjust(0, crate::quick::Setting::QuietNight(31)).unwrap();
    assert!(b.adjust(0, crate::quick::Setting::QuietNight(127)).is_err());
    assert_eq!(b.routes[0].rule.days, 31);
}

#[test]
fn fifth_page_recovers_third_message_after_two_counts() {
    let mut b = bound();
    start(&mut b, 0, false, Mode::Count);
    let mut replies = vec![];
    for (i, id) in ["om_first", "om_second"].into_iter().enumerate() {
        let mut page = hits(false, &[id]);
        if i == 1 {
            for k in 1..=4 {
                page["data"]["has_more"] = json!(true);
                page["data"]["page_token"] = json!(format!("private_token_{k}"));
                replies.push(page);
                page = hits(false, &["om_first"]);
            }
        } else {
            replies.push(page);
        }
        // Rechecking the same message must preserve its original creation time.
        let row = detail(id, "private");
        replies.extend([row.clone(), row, bot(), ack()]);
    }
    let third = detail("om_third", "private");
    replies.extend([
        hits(false, &["om_first"]),
        hits(false, &["om_third", "om_second"]),
        third.clone(),
        third,
        bot(),
        ack(),
        hits(false, &["om_first", "om_second", "om_third"]),
    ]);
    let (api, h) = server(replies);
    for expected in [1, 2, 3, 3] {
        b.routes[0].force_due();
        b.tick(&api, 0, &AtomicBool::new(false));
        assert_eq!(b.routes[0].stats.messages, expected);
    }
    let requests = h.join().unwrap();
    let events = serde_json::to_value(&b.routes[0].log).unwrap();
    assert_eq!(events[2]["scan"]["paging"], true);
    assert_eq!(events[1]["scan"]["continued"], 1);
    assert_eq!(events[1]["scan"]["queued"], 1);
    assert_eq!(events[1]["scan"]["repeated"], 2);
    assert_eq!(events[0]["scan"]["queued"], 0);
    assert_eq!(requests[5].2, requests[14].2);
    assert!(requests[14].0.contains("page_token=private_token_4"));
    assert_eq!(b.routes[0].stats.sent, 3);
    assert!(!serde_json::to_string(&b.routes[0].log)
        .unwrap()
        .contains("private"));
}

#[test]
fn rejected_continuation_keeps_fresh_candidates_and_restarts_from_head() {
    let mut b = bound();
    start(&mut b, 0, false, Mode::Count);
    let mut pages = vec![];
    for k in 1..=4 {
        pages.push(
            json!({"code":0,"data":{"items":[],"has_more":true,"page_token":format!("opaque{k}")}}),
        );
    }
    // Rechecking the same message must return the same creation timestamp.
    let new_message = detail("om_new", "secret");
    pages.extend([
        hits(false, &["om_new"]),
        json!({"code":9499}),
        hits(false, &[]),
        new_message.clone(),
        new_message,
        bot(),
        ack(),
    ]);
    let (api, h) = server(pages);
    for expected in [(0, 0), (0, 1), (1, 0)] {
        b.routes[0].force_due();
        b.tick(&api, 0, &AtomicBool::new(false));
        let s = &b.routes[0].stats;
        assert_eq!((s.messages, s.pending), expected);
    }
    let req = h.join().unwrap();
    assert!(req[5].0.contains("page_token=opaque4"));
    assert!(!req[6].0.contains("page_token"));
    assert!(b.routes[0].stats.gap);
    assert!(!b.routes[0].stats.warning);
    assert!(!serde_json::to_string(&b.routes[0].log)
        .unwrap()
        .contains("opaque"));
}

#[test]
fn pause_discards_unfinished_search() {
    let mut b = bound();
    start(&mut b, 0, false, Mode::Count);
    let mut pages = vec![];
    for k in 1..=4 {
        pages.push(
            json!({"code":0,"data":{"items":[],"has_more":true,"page_token":format!("opaque{k}")}}),
        );
    }
    pages.push(hits(false, &[]));
    let (api, h) = server(pages);
    b.tick(&api, 0, &AtomicBool::new(false));
    assert!(b.routes[0].stats.warning);
    b.routes[0].suspend();
    assert!(b.routes[0].stats.scan.is_none());
    start(&mut b, 0, false, Mode::Count);
    b.tick(&api, 0, &AtomicBool::new(false));
    assert!(!b.routes[0].stats.warning);
    assert!(!h.join().unwrap()[4].0.contains("page_token"));
}

#[test]
fn burst_121_plus_new_head_drains_without_duplicates() {
    let mut b = bound();
    start(&mut b, 0, false, Mode::Count);
    let ids: Vec<String> = (0..121).map(|k| format!("om_burst_{k}")).collect();
    let rows: Vec<_> = ids.iter().map(String::as_str).collect();
    let mut replies = Vec::new();
    for (k, chunk) in rows[..120].chunks(30).enumerate() {
        let mut p = hits(false, chunk);
        p["data"]["has_more"] = json!(true);
        p["data"]["page_token"] = json!(format!("more_{k}"));
        replies.push(p);
    }
    let mut order = rows[..120].to_vec();
    order.extend(["om_live", rows[120]]);
    for (round, chunk) in order.chunks(20).enumerate() {
        if round == 1 {
            let mut fresh = hits(false, &["om_live", rows[0]]);
            fresh["data"]["has_more"] = json!(true);
            fresh["data"]["page_token"] = json!("fresh");
            replies.extend([fresh, hits(false, &rows[120..])]);
        } else if round > 1 {
            replies.push(hits(false, &[]));
        }
        let details: Vec<_> = chunk.iter().map(|id| detail(id, "local only")).collect();
        replies.extend(details.clone());
        replies.extend(details);
        replies.extend([bot(), ack()]);
    }
    replies.push(hits(false, &["om_live", rows[120]]));
    let (api, h) = server(replies);
    for round in 1..=8 {
        b.routes[0].force_due();
        b.tick(&api, 0, &AtomicBool::new(false));
        let s = &b.routes[0].stats;
        assert_eq!(s.messages, (20 * round).min(122));
        assert_eq!(s.sent, round.min(7));
        assert_eq!(s.pending, if round == 1 { 100 } else { 122 - s.messages });
    }
    let requests = h.join().unwrap();
    assert!(requests[47].0.contains("page_token=more_3"));
    assert_eq!(b.routes[0].seen.len(), 122);
    assert!(!b.routes[0].stats.warning);
}

#[test]
fn waking_up_refreshes_before_search() {
    let mut b = bound();
    start(&mut b, 0, false, Mode::Count);
    let origin = b.slots[0].as_mut().unwrap();
    origin.user.expires = deadline(&json!({"expires_in":7200}), Started::slept(7201)).unwrap();
    let (api, h) = server(vec![
        json!({"code":0,"access_token":"woken","refresh_token":"rotated","expires_in":7200}),
        json!({"code":0,"data":{"open_id":"ou_self","tenant_key":"source"}}),
        hits(false, &[]),
    ]);
    let stop = AtomicBool::new(false);
    b.tick(&api, 0, &stop);
    assert!(!b.routes[0].stats.warning);
    let requests = h.join().unwrap();
    assert!(requests[0].0.contains("/oauth/token"));
    assert!(requests[2].0.contains("/messages/search") && requests[2].1.contains("Bearer woken"));
}

#[test]
fn unchanged_preflight_skips_vault_and_failed_writes_stop_routes() {
    let _guard = VAULT_TEST.lock().unwrap_or_else(|e| e.into_inner());
    let marker = std::env::temp_dir().join(format!("lark-test-{}", uuid()));
    let mut b = bound();
    b.vault.path = Some(marker.clone());
    b.save().unwrap();
    let original = std::fs::read(&marker).unwrap();
    let mut b = Bridge::default();
    b.load(marker.clone()).unwrap();
    let deny = |i| {
        let mock: &keyring::mock::MockCredential = crate::vault::entry(i)
            .unwrap()
            .get_credential()
            .downcast_ref()
            .unwrap();
        mock.set_error(keyring::Error::Invalid("test".into(), "denied".into()));
    };
    for i in [0, 1, 2, crate::MAX] {
        deny(i);
    }
    let (api, h) = server(vec![bot(), send_scope(), bot(), ack()]);
    b.run(&api, action("preflight", 1), &AtomicBool::new(false))
        .unwrap();
    h.join().unwrap();
    b.save().unwrap();
    assert_eq!(original, std::fs::read(&marker).unwrap());
    for i in [0, crate::MAX] {
        assert!(matches!(
            crate::vault::entry(i).unwrap().get_secret(),
            Err(keyring::Error::Invalid(..))
        ));
    }
    b.routes[0].alias = "办公室".into();
    b.save().unwrap();
    for i in [1, 2] {
        assert!(matches!(
            crate::vault::entry(i).unwrap().get_secret(),
            Err(keyring::Error::Invalid(..))
        ));
    }
    let mut restored = Bridge::default();
    restored.load(marker.clone()).unwrap();
    assert_eq!(restored.routes[0].alias, "办公室");
    assert!(restored.slots[1].as_ref().unwrap().trusted());
    start(&mut b, 0, false, Mode::Count);
    b.save().unwrap();
    let stale = std::fs::read(&marker).unwrap();
    deny(crate::MAX);
    b.slots[1].as_mut().unwrap().verified = false;
    assert!(b.save().is_err());
    assert!(!marker.exists() && !b.vault.enabled && b.vault.retryable);
    assert!(b.routes.iter().all(|r| !r.rule.enabled));
    std::fs::write(&marker, stale).unwrap();
    assert!(Bridge::default().load(marker.clone()).is_err());
    std::fs::remove_file(&marker).unwrap();
    b.update(0, "save", None).unwrap();
    let mut recovered = Bridge::default();
    recovered.load(marker.clone()).unwrap();
    assert!(!recovered.slots[1].as_ref().unwrap().trusted());
    assert!(!recovered.routes[0].rule.enabled && !recovered.vault.retryable);
    recovered.forget().unwrap();
}

#[test]
fn confirmation_saves_only_valid_account_names() {
    let mut b = bound();
    b.slots[0].as_mut().unwrap().confirmed = false;
    let c = AtomicBool::new(false);
    let (api, h) = server(vec![]);
    let confirm = |s: &str| Input {
        alias: Some(s.into()),
        ..action("confirm", 0)
    };
    assert!(b.run(&api, confirm("a\nb"), &c).is_err());
    assert!(!b.slots[0].as_ref().unwrap().confirmed);
    b.run(&api, confirm("  研发部  "), &c).unwrap();
    assert_eq!(b.routes[0].alias, "研发部");
    assert!(b.slots[0].as_ref().unwrap().confirmed);
    assert!(h.join().unwrap().is_empty());
}

#[test]
fn mac_upgrade_keeps_alias_pause_and_refuses_incomplete_bundle() {
    let _guard = VAULT_TEST.lock().unwrap_or_else(|e| e.into_inner());
    let path = std::env::temp_dir().join(format!("lark-test-{}", uuid()));
    let mut old = bound();
    old.vault.path = Some(path.clone());
    old.routes[0].alias = "工作".into();
    start(&mut old, 0, false, Mode::Count);
    old.save().unwrap();
    let mut next = Bridge::default();
    next.load(path.clone()).unwrap();
    next.routes[0].pause();
    next.write_storage(true).unwrap();
    let mark = std::fs::read_to_string(&path).unwrap();
    assert!(uuid::Uuid::parse_str(mark.strip_prefix("LB9:").unwrap()).is_ok());
    for i in [0, 1, crate::MAX] {
        assert!(matches!(
            crate::vault::entry(i).unwrap().get_secret(),
            Err(keyring::Error::NoEntry)
        ));
    }
    let mut fresh = Bridge::default();
    fresh.load(path.clone()).unwrap();
    assert_eq!(fresh.routes[0].alias, "工作");
    assert!(!fresh.routes[0].rule.enabled);
    assert!(fresh.slots[1].as_ref().unwrap().confirmed);
    fresh.write_storage(true).unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), mark);
    fresh.routes[0].alias = "更新".into();
    fresh.write_storage(true).unwrap();
    std::fs::write(&path, mark).unwrap();
    let mut stale = Bridge::default();
    assert!(stale.load(path.clone()).is_err());
    assert!(stale.slots.iter().all(Option::is_none));
    fresh.forget().unwrap();
    assert!(!path.exists());
}

#[test]
fn live_changes_keep_progress_reject_stale_inputs_and_limit_old_content() {
    let mut b = bound();
    start(&mut b, 0, false, Mode::Count);
    let old = b.routes[0].rule;
    let mut next = Rule {
        mode: Mode::Preview,
        ..old
    };
    b.routes[0].stats.messages = 7;
    b.routes[0]
        .seen
        .insert("om_done".into(), Utc::now().timestamp_millis() - 1000);
    assert!(b
        .live_rule(
            0,
            old,
            Rule {
                group: true,
                ..next
            },
            1
        )
        .is_err());
    assert!(b.live_rule(0, old, next, 2).is_err());
    b.live_rule(0, old, next, 1).unwrap();
    assert!(b.live_rule(0, old, old, 1).is_err());
    let previous = next;
    next.interval = 15;
    b.live_rule(0, previous, next, 1).unwrap();
    assert_eq!(b.routes[0].stats.messages, 7);
    assert!(b.routes[0].seen.contains_key("om_done"));
    let d = detail("om_late", "早于确认的消息");
    let (api, h) = server(vec![hits(false, &["om_late"]), d.clone(), d, bot(), ack()]);
    b.routes[0].force_due();
    b.tick(&api, 0, &AtomicBool::new(false));
    let req = h.join().unwrap();
    assert!(req[4].2.contains("仅计数") && !req[4].2.contains("早于确认"));
    assert!(b.routes[0].log[0].delivery.contains("切换前"));
}
#[test]
fn simulated_card_uses_real_renderer_fixed_content_and_confirmed_recipient() {
    let mut b = bound();
    start(&mut b, 0, false, Mode::Preview);
    b.routes[0].alias = "不应出现在测试卡".into();
    let r = b.routes[0].rule;
    let (api, h) = server(vec![bot(), ack()]);
    assert!(b.sample_card(&api, 0, r, 0).is_err());
    b.sample_card(&api, 0, r, 1).unwrap();
    assert!(b.sample_card(&api, 0, r, 1).is_err());
    let req = h.join().unwrap();
    assert!(
        req[1].2.contains("模拟测试")
            && req[1].2.contains("消息预览")
            && !req[1].2.contains("不应出现")
    );
    assert_eq!(b.routes[0].stats.sent, 0);
}
#[test]
fn post_preview_includes_text_but_no_links_identifiers_or_attachment_keys() {
    let mut b = bound();
    start(&mut b, 0, false, Mode::Preview);
    let mut d = detail("om_post", "unused");
    let m = &mut d["data"]["items"][0];
    m["msg_type"] = json!("post");
    m["body"]["content"]=json!(json!({"zh_cn":{"title":"明天","content":[[{"tag":"text","text":"开会 验证码 123456"},{"tag":"a","href":"internal-link"},{"tag":"img","image_key":"private-key"}]]}}).to_string());
    let (api, h) = server(vec![hits(false, &["om_post"]), d.clone(), d, bot(), ack()]);
    b.tick(&api, 0, &AtomicBool::new(false));
    let req = h.join().unwrap();
    let card = &req[4].2;
    assert!(
        card.contains("明天 开会")
            && !card.contains("123456")
            && !card.contains("private-key")
            && !card.contains("internal-link")
    );
    assert!(b.routes[0].log[0].delivery.contains("消息预览"));
    assert!(!serde_json::to_string(&b.routes[0].log)
        .unwrap()
        .contains("开会"));
}

#[test]
fn reliability_mixed_search_outage_preserves_previews_and_rechecks_external_group() {
    for failed_group in [true, false] {
        let mut b = bound();
        b.change_group(0, "oc_room", Some(true)).unwrap();
        let rule = Rule {
            enabled: true,
            dm: true,
            group: true,
            external: true,
            mode: Mode::Preview,
            ..Default::default()
        };
        b.validate(0, rule).unwrap();
        b.routes[0].set(rule, Utc::now().timestamp_millis() - 60_000);
        let mut dm_page = hits(false, &["om_dm", "om_dm"]);
        dm_page["data"]["items"][0]["meta_data"]["chat_id"] = json!("oc_dm");
        dm_page["data"]["items"][1]["meta_data"]["chat_id"] = json!("oc_dm");
        let mut dm = detail("om_dm", "请看清单");
        dm["data"]["items"][0]["chat_id"] = json!("oc_dm");
        let group_page = hits(true, &["om_group"]);
        let mut group = detail("om_group", "项目进展 验证码 123456");
        group["data"]["items"][0]["is_external"] = json!(true);
        group["data"]["items"][0]["sender"]["tenant_key"] = json!("partner");
        let outage = json!({"code":9499,"msg":"private diagnostic"});
        let (first, next, left, right) = if failed_group {
            (dm, group, dm_page.clone(), outage)
        } else {
            (group, dm, outage, group_page.clone())
        };
        let (api, h) = server(vec![
            left,
            right,
            first.clone(),
            first,
            bot(),
            ack(),
            dm_page.clone(),
            group_page.clone(),
            next.clone(),
            next,
            bot(),
            ack(),
            dm_page,
            group_page,
        ]);
        let stop = AtomicBool::new(false);
        b.tick(&api, 0, &stop);
        let s = &b.routes[0].stats;
        assert_eq!((s.messages, s.sent, s.errors), (1, 1, 1));
        assert!(s.warning && s.checked.is_none() && s.message.contains("9499"));
        assert!(s
            .message
            .contains(if failed_group { "群聊" } else { "私聊" }));
        assert!(!b.routes[0].ready(Utc::now().timestamp_millis() + 30_000));
        for _ in 0..2 {
            b.routes[0].force_due();
            b.tick(&api, 0, &stop);
            let s = &b.routes[0].stats;
            assert_eq!((s.messages, s.sent, s.pending), (2, 2, 0));
            assert!(!s.warning && s.checked.is_some());
        }
        let requests = h.join().unwrap();
        let (dm, group) = if failed_group { (5, 11) } else { (11, 5) };
        assert!(requests[dm].2.contains("请看清单") && !requests[dm].2.contains("项目进展"));
        assert!(requests[group].2.contains("项目进展") && !requests[group].2.contains("123456"));
        let log = serde_json::to_string(&b.routes[0].log).unwrap();
        assert!(!log.contains("项目进展") && !log.contains("private diagnostic"));
    }
}

#[test]
fn reliability_rate_limit_and_permission_errors_stop_the_whole_scan() {
    for code in [230020, 99991672, 888888] {
        let mut b = bound();
        b.change_group(0, "oc_room", Some(false)).unwrap();
        start(&mut b, 0, true, Mode::Count);
        b.routes[0].rule.dm = true;
        let (api, h) = server(vec![json!({"code":code})]);
        b.tick(&api, 0, &AtomicBool::new(false));
        let s = &b.routes[0].stats;
        assert!(s.warning && s.message.contains(&code.to_string()));
        assert_eq!((s.sent, s.errors), (0, 1));
        assert!(!b.routes[0].ready(Utc::now().timestamp_millis() + 30_000));
        assert_eq!(h.join().unwrap().len(), 1);
    }
}

#[test]
fn reliability_missing_send_receipt_overrides_partial_search_retry() {
    let mut b = bound();
    b.change_group(0, "oc_room", Some(false)).unwrap();
    start(&mut b, 0, true, Mode::Count);
    b.routes[0].rule.dm = true;
    let row = detail("om_dm", "private");
    let (api, h) = server(vec![
        hits(false, &["om_dm"]),
        json!({"code":230001}),
        row.clone(),
        row,
        bot(),
        json!({"code":0,"data":{}}),
    ]);
    let stop = AtomicBool::new(false);
    b.tick(&api, 0, &stop);
    assert!(!b.routes[0].rule.enabled);
    assert!(b.routes[0].stats.message.contains("不自动重发"));
    b.routes[0].force_due();
    b.tick(&api, 0, &stop);
    assert_eq!(h.join().unwrap().len(), 6);
}

#[test]
fn background_refresh_recovers_after_temporary_error_without_resuming_paused_routes() {
    let mut b = bound();
    start(&mut b, 0, false, Mode::Count);
    b.slots[1].as_mut().unwrap().user.refresh_until = Some(Utc::now().timestamp() + 1800);
    let (api, h) = server(vec![
        json!({"error":"temporarily_unavailable","error_description":"private"}),
        json!({"code":0,"access_token":"updated","refresh_token":"rotated","expires_in":7200,"refresh_token_expires_in":604800}),
        json!({"code":0,"data":{"open_id":"ou_other","tenant_key":"destination"}}),
    ]);
    b.maintain(&api, 1);
    assert!(b.slots[1].as_ref().unwrap().user.renewable());
    assert!(b.routes[0].rule.enabled && b.routes[0].stats.warning);
    assert!(!b.routes[0].stats.message.contains("private"));
    b.routes[0].suspend();
    b.maintain(&api, 1);
    assert!(b.routes[0].paused && !b.routes[0].rule.enabled);
    assert!(!b.routes[1].stats.warning);
    assert_eq!(h.join().unwrap().len(), 3);
}

#[test]
fn background_refresh_rejection_stops_both_sides_until_reauthorized() {
    let mut b = bound();
    start(&mut b, 0, false, Mode::Count);
    start(&mut b, 1, false, Mode::Count);
    b.slots[1].as_mut().unwrap().user.refresh_until = Some(Utc::now().timestamp() + 900);
    let (api, h) = server(vec![json!({"code":20037,"error":"invalid_grant"})]);
    b.maintain(&api, 1);
    assert!(!b.slots[1].as_ref().unwrap().user.renewable());
    assert!(b.routes[..2].iter().all(|r| r.paused && !r.rule.enabled));
    b.maintain(&api, 1);
    assert_eq!(h.join().unwrap().len(), 1);
}
