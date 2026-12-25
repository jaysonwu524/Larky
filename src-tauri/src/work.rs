use super::*;
use monitor::Rule;
use serde_json::Value;
#[derive(Default, Serialize, Deserialize, Copy, Clone)]
pub struct Trust {
    pub at: i64,
    pub days: i32,
}
impl Slot {
    pub fn can_send(&self) -> bool {
        self.scopes
            .as_ref()
            .is_some_and(|s| s.iter().any(|v| v == "im:message:send_as_bot"))
    }
    pub fn preflight_ok(&self) -> bool {
        self.confirmed
            && self.trusted()
            && self.can_send()
            && self
                .preflight
                .is_some_and(|t| t.elapsed() < Duration::from_secs(900))
    }
    pub fn cutoff(&self) -> Option<i64> {
        (self.trust.days > 0).then(|| {
            self.trust
                .at
                .saturating_add(i64::from(self.trust.days) * 86400)
        })
    }
    pub fn trusted(&self) -> bool {
        self.verified
            && self.trust.at <= Utc::now().timestamp()
            && self.cutoff().is_none_or(|t| Utc::now().timestamp() < t)
    }
}
#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Prefs {
    pub keywords: Vec<String>,
    pub people: Vec<String>,
    pub urgent_at: bool,
}
#[derive(Default)]
pub struct Focus {
    pub until: i64,
    pub protected: bool,
    pub prefs: Prefs,
    pub held: Vec<(String, i64, bool, String, bool)>,
    pub local: usize,
    pub contacts: Vec<String>,
}
impl Focus {
    pub fn freeze(&mut self) {
        self.local += self.held.len();
        self.held.clear()
    }
    pub fn priority(&mut self, m: &Value, group: bool, mentioned: bool) -> bool {
        let sender = m["sender"]["id"].as_str().unwrap_or_default();
        if !group
            && !sender.is_empty()
            && self.contacts.len() < 50
            && !self.contacts.iter().any(|p| p == sender)
        {
            self.contacts.push(sender.into());
        }
        (group && mentioned && self.prefs.urgent_at)
            || self.prefs.people.iter().any(|x| x == sender)
            || (!self.prefs.keywords.is_empty()
                && feishu::text(m).is_some_and(|s| {
                    self.prefs
                        .keywords
                        .iter()
                        .any(|k| s.to_lowercase().contains(&k.to_lowercase()))
                }))
    }
}
pub fn base(i: usize, r: Rule) -> usize {
    r.target.unwrap_or(usize::from(i == 0))
}
pub fn allowed(i: usize, r: Rule, j: usize) -> bool {
    j < MAX && i != j && (j == base(i, r) || r.also & (1 << j) != 0)
}
impl Bridge {
    pub fn target(&self, i: usize, r: Rule) -> usize {
        self.work
            .filter(|j| allowed(i, r, *j))
            .unwrap_or(base(i, r))
    }
    pub fn selected(&self, i: usize) -> bool {
        self.work.is_none_or(|j| allowed(i, self.routes[i].rule, j))
    }
    pub fn switch(&mut self, to: Option<usize>) -> Result<()> {
        if self.work == to {
            return Ok(());
        }
        let old = self.work;
        self.work = to;
        let mut found = false;
        for (i, route) in self.routes.iter().enumerate() {
            if route.rule.enabled && self.selected(i) {
                if let Err(e) = self.validate(i, route.rule) {
                    self.work = old;
                    return Err(e);
                }
                found = true
            }
        }
        if to.is_some() && !found {
            self.work = old;
            return Err("没有已开启并允许发往该账号的方向。".into());
        }
        let now = Utc::now().timestamp_millis();
        for (i, r) in self.routes.iter_mut().enumerate() {
            if !r.rule.enabled {
                continue;
            }
            let dest = |w: Option<usize>| match w {
                None => Some(base(i, r.rule)),
                Some(k) => allowed(i, r.rule, k).then_some(k),
            };
            if dest(old) != dest(to) {
                r.focus.freeze();
                r.set(r.rule, now);
            }
        }
        if self.vault.enabled {
            self.save()?
        }
        Ok(())
    }
    pub fn expire(&mut self) -> bool {
        let mut changed = false;
        let now = Utc::now().timestamp_millis();
        for route in &mut self.routes {
            changed |= route.finish_if_due(now);
        }
        for x in self.slots.iter_mut().flatten() {
            if x.proof.is_some() && !x.waiting_for_pin() {
                x.proof = None;
            }
            if x.verified && !x.trusted() {
                x.verified = false;
                changed = true
            }
        }
        for i in 0..MAX {
            if !self.routes[i].rule.enabled || !self.selected(i) {
                continue;
            }
            let dest = self.target(i, self.routes[i].rule);
            if self
                .slots
                .get(dest)
                .and_then(Option::as_ref)
                .is_none_or(|x| !x.trusted())
            {
                let r = &mut self.routes[i];
                r.suspend();
                r.stats.warning = true;
                r.stats.message = "接收验证失效，请重新验证后恢复。".into();
                r.mark();
                changed = true;
            }
        }
        changed
    }
    pub fn detach(&mut self, i: usize) {
        for (k, r) in self.routes.iter_mut().enumerate() {
            if k == i || base(k, r.rule) == i || (self.work == Some(i) && allowed(k, r.rule, i)) {
                let alias = std::mem::take(&mut r.alias);
                *r = Default::default();
                if k != i {
                    r.alias = alias
                }
            }
            r.forget_target(i);
            r.rule.also &= !(1 << i);
        }
        if self.work == Some(i) {
            self.work = None;
            for r in &mut self.routes {
                r.suspend()
            }
        }
        self.extras[i] = Default::default();
        self.slots[i] = None;
        if i < 2 {
            self.prepared[i] = None
        }
        for x in self.slots.iter_mut().flatten() {
            x.trial = None
        }
    }
    pub fn mode(&mut self, op: &str, val: usize) -> Result<()> {
        match op {
            "work" => return self.switch((val < MAX).then_some(val)),
            "meeting" if [0, 15, 30, 60].contains(&val) => {
                for r in &mut self.routes {
                    r.preview = None
                }
                self.meeting = if val == 0 {
                    0
                } else {
                    Utc::now().timestamp_millis() + val as i64 * 60_000
                };
                for r in &mut self.routes {
                    if val == 0 && !r.focus.held.is_empty() {
                        r.check_now()
                    }
                }
            }
            "shield" => {
                self.protected = val != 0;
                if self.protected {
                    for slot in self.slots.iter_mut().flatten() {
                        slot.analysis = None
                    }
                }
            }
            _ => return Err("设置无效".into()),
        }
        if self.vault.enabled {
            self.save()?
        }
        Ok(())
    }
}

#[tauri::command]
pub fn setup() -> Result<()> {
    open::that("https://open.feishu.cn/app")
        .map_err(|_| "请手动打开 https://open.feishu.cn/app".into())
}
#[tauri::command]
pub async fn availability(
    runtime: State<'_, Runtime>,
    indices: Vec<usize>,
    lo: i64,
    hi: i64,
) -> Result<Vec<(usize, i64, i64)>> {
    let state = runtime.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let now = Utc::now().timestamp();
        if indices.is_empty()
            || indices.len() > MAX
            || lo < now - 90000
            || hi <= lo
            || hi > now + 172800
        {
            return Err("日期或账号范围无效".into());
        }
        let api = Api::new()?;
        let mut result = vec![];
        let mut sessions = vec![];
        for i in indices {
            let mut b = state.inner.lock().map_err(|_| "本机忙")?;
            if b.protected || state.changing() {
                return Err("设置变更或保护中，已取消日历查询。".into());
            }
            let x = b
                .slots
                .get_mut(i)
                .and_then(Option::as_mut)
                .filter(|s| s.confirmed && s.calendar)
                .ok_or("请先授权所选账号的主日历。")?;
            sessions.push((i, x.session.clone()));
            if x.user.needs_refresh() {
                let res = api.renew(&mut x.user);
                if b.vault.enabled {
                    b.save()?
                }
                res?;
            }
            let a = &b.slots[i].as_ref().unwrap().user;
            let id = api.primary(a)?;
            let rows = api.instances(a, &id, lo, hi)?;
            if rows.len() >= 999 {
                return Err("日程过多，无法确认空档".into());
            }
            for row in rows {
                if row["status"] == "cancelled" || row["free_busy_status"] == "free" {
                    continue;
                }
                let parse = |v: &Value| v["timestamp"].as_str().and_then(|s| s.parse::<i64>().ok());
                if row["start_time"]["date"]
                    .as_str()
                    .is_some_and(|s| !s.is_empty())
                {
                    result.push((i, lo, hi));
                    continue;
                }
                let (Some(s), Some(e)) = (parse(&row["start_time"]), parse(&row["end_time"]))
                else {
                    return Err("日程时间缺失，无法确认空档".into());
                };
                if s >= e {
                    return Err("日程时间异常".into());
                }
                if s < hi && e > lo {
                    result.push((i, s.max(lo), e.min(hi)))
                }
            }
        }
        let b = state.inner.lock().map_err(|_| "本机忙")?;
        if b.protected
            || state.changing()
            || sessions
                .iter()
                .any(|(i, session)| b.slots[*i].as_ref().is_none_or(|s| &s.session != session))
        {
            return Err("日历查询期间设置或身份已变化，请重新查询。".into());
        }
        result.sort_by_key(|x| x.1);
        Ok(result)
    })
    .await
    .map_err(|_| "日历检查中断")?
}
