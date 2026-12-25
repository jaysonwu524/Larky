use super::*;
use monitor::Source;
use serde_json::{json, Value};
use std::collections::HashSet;
pub struct Preview {
    id: String,
    at: i64,
    target: usize,
    items: Vec<(String, String, i64)>,
}
impl Bridge {
    pub(crate) fn review(
        &mut self,
        api: &Api,
        i: usize,
        stop: &AtomicBool,
        confirm: Option<String>,
    ) -> Result<Value> {
        let now = Utc::now().timestamp_millis();
        let r = &self.routes[i];
        if !self.selected(i)
            || !r.rule.enabled
            || !r.rule.dm
            || !r.rule.verify
            || self.meeting > now
            || r.rule.muted(now)
            || stop.load(Ordering::Acquire)
            || r.failures > 0
        {
            return Err("需开启近期私聊复核，且不在会议、免打扰或重试等待中。".into());
        }
        self.validate(i, r.rule)?;
        let j = self.target(i, r.rule);
        let Ok([Some(src), Some(dst)]) = self.slots.get_disjoint_mut([i, j]) else {
            return Err("账号无效".into());
        };
        if src.user.needs_refresh() {
            api.renew(&mut src.user)?
        }
        let r = &mut self.routes[i];
        let lo = r.start.max(now - 300000);
        let previous = r.preview.take();
        if let Some(id) = confirm {
            let prev = previous
                .filter(|p| p.id == id && p.target == j && (0..60000).contains(&(now - p.at)))
                .ok_or("预览已过期或方向已变化，请重新复核。")?;
            let mut valid = vec![];
            for (mid, room, t) in prev.items {
                if r.seen.contains_key(&mid) || t < lo || r.rule.muted(t) {
                    continue;
                }
                if stop.load(Ordering::Acquire) {
                    return Err("已停止".into());
                }
                let m = api.detail(&src.user, &mid)?;
                if monitor::allow(&m, &src.user, false, &room, t, t + 1) {
                    valid.push((mid, t))
                }
            }
            let n = valid.len();
            if n > 0 {
                let source = if r.alias.trim().is_empty() {
                    format!("账号 {}", letter(i))
                } else {
                    r.alias.trim().to_owned()
                };
                let text = format!("Larky · {source}\n复核补入 · {n} 条私聊");
                let allowed = || {
                    let time = Utc::now().timestamp_millis();
                    !stop.load(Ordering::Acquire)
                        && dst.trusted()
                        && !r.rule.muted(time)
                        && (0..60000).contains(&(time - prev.at))
                };
                if !allowed() {
                    return Err("复核超时或已暂停".into());
                }
                if let Err(e) = api.send_if(&dst.user, &text, &id, allowed) {
                    if feishu::not_submitted(&e) {
                        return Err(e);
                    }
                    r.pause();
                    r.stats.warning = true;
                    r.stats.message = "补发未确认，已停止此方向。".into();
                    r.mark();
                    return Err(e);
                }
                let s = &mut r.stats;
                let before = (s.messages, s.sent, s.filtered, s.recovered, s.calendar_sent);
                s.sent += 1;
                s.messages += n;
                s.recovered += n;
                s.delivered = Some(Utc::now().timestamp_millis());
                s.message = format!("手动复核补入 {n} 条私聊");
                r.destination = Some(j);
                r.seen.extend(valid);
                r.record(before, Utc::now().timestamp_millis(), false, None);
            }
            return Ok(json!({"sent":n}));
        }
        let mut rooms: Vec<_> = r
            .recent
            .iter()
            .filter(|(_, t)| **t >= lo)
            .map(|(room, t)| (*t, room))
            .collect();
        rooms.sort_by(|a, b| b.cmp(a));
        let mut limited = rooms.len() > 3;
        let mut visited = HashSet::new();
        let mut items = vec![];
        for (_, room) in rooms.iter().take(3) {
            if stop.load(Ordering::Acquire) {
                return Err("已停止".into());
            }
            let data = api.history(&src.user, room, lo, now)?;
            limited |= data["has_more"] != false;
            for m in data["items"].as_array().ok_or("会话历史不完整")? {
                let Some(mid) = m["message_id"].as_str().filter(|s| feishu::valid_id(s)) else {
                    continue;
                };
                if r.seen.contains_key(mid)
                    || !monitor::allow(m, &src.user, false, room, lo, now)
                    || !visited.insert(mid.to_owned())
                {
                    continue;
                }
                let t = m["create_time"]
                    .as_str()
                    .and_then(|s| s.parse().ok())
                    .ok_or("时间异常")?;
                if !r.rule.muted(t) {
                    if items.len() >= 20 {
                        limited = true;
                        break;
                    }
                    items.push((mid.to_string(), room.to_string(), t));
                }
            }
        }
        let id = feishu::uuid();
        let count = items.len();
        r.preview = Some(Preview {
            id: id.clone(),
            at: now,
            target: j,
            items,
        });
        Ok(json!({"tag":id,"count":count,"target":j,"limited":limited,"rooms":rooms.len().min(3)}))
    }
}
#[tauri::command]
pub async fn reconcile(
    runtime: State<'_, Runtime>,
    index: usize,
    confirm: Option<String>,
) -> Result<Value> {
    let rt = runtime.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        if index >= MAX {
            return Err("账号无效".into());
        }
        let mut b = rt.inner.lock().map_err(|_| "账号忙")?;
        let before = b.revisions();
        let res = b.review(&rt.delivery_api()?, index, &rt.stop[index], confirm);
        if b.vault.enabled && (before != b.revisions() || !b.routes[index].rule.enabled) {
            b.save()?
        }
        res
    })
    .await
    .map_err(|_| "复核中断")?
}
#[tauri::command]
pub async fn materials(runtime: State<'_, Runtime>, index: usize) -> Result<Vec<(i64, String)>> {
    let rt = runtime.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut b = rt.inner.lock().map_err(|_| "账号忙")?;
        if b.protected || rt.changing() {
            return Err("共享屏幕保护中".into());
        }
        let api = Api::new()?;
        let x = b
            .slots
            .get_mut(index)
            .and_then(Option::as_mut)
            .filter(|s| s.confirmed)
            .ok_or("请先确认主体")?;
        if x.user.needs_refresh() {
            let res = api.renew(&mut x.user);
            if b.vault.enabled {
                b.save()?
            }
            res?
        }
        let src = &b.slots[index].as_ref().unwrap().user;
        let results = recent(&api, src)?;
        if rt.changing() {
            return Err("设置已变化，请重新选择材料。".into());
        }
        Ok(results)
    })
    .await
    .map_err(|_| "读取中断")?
}
pub(crate) fn recent(api: &Api, src: &Account) -> Result<Vec<(i64, String)>> {
    let hi = Utc::now();
    let lo = hi - chrono::Duration::minutes(30);
    let page = api
        .search(src, (lo, hi), false, "", true)
        .map_err(|e| e.message)?;
    let mut seen = HashSet::new();
    let mut out = vec![];
    let started = Instant::now();
    for row in page["items"]
        .as_array()
        .ok_or("搜索结果缺失")?
        .iter()
        .take(12)
    {
        if started.elapsed() > Duration::from_secs(12) {
            break;
        }
        let meta = &row["meta_data"];
        if meta["is_p2p_chat"] != true || meta["from_id"] == src.id {
            continue;
        }
        let (Some(id), Some(room)) = (meta["message_id"].as_str(), meta["chat_id"].as_str()) else {
            continue;
        };
        if !seen.insert(id) {
            continue;
        }
        let m = api.detail(src, id)?;
        if monitor::allow(
            &m,
            src,
            false,
            room,
            lo.timestamp_millis(),
            hi.timestamp_millis(),
        ) {
            if let (Some(text), Some(t)) = (
                feishu::text(&m),
                m["create_time"].as_str().and_then(|v| v.parse().ok()),
            ) {
                out.push((t, monitor::redact(&text).chars().take(1000).collect()));
            }
        }
    }
    out.sort_by_key(|x| x.0);
    Ok(out)
}
