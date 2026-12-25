use super::*;
use monitor::{Rule, Stats};
use tauri::{AppHandle, Manager, WindowEvent};
use tauri_plugin_autostart::ManagerExt;

#[derive(Serialize)]
pub struct Panel {
    work: Option<usize>,
    protected: bool,
    meeting: i64,
    held: [usize; MAX],
    local: [usize; MAX],
    extras: [work::Prefs; MAX],
    contacts: [Vec<String>; MAX],
    trusted: [bool; MAX],
    preflight: [bool; MAX],
    groups: [Vec<(String, bool)>; MAX],
    filters: [Vec<monitor::Filter>; MAX],
    candidate_known: [bool; MAX],
    candidate_external: [bool; MAX],
    refresh: [(bool, Option<i64>); MAX],
    overlap: Option<[i64; 2]>,
    rules: [Rule; MAX],
    aliases: [String; MAX],
    paused: [bool; MAX],
    next: [Option<i64>; MAX],
    daily: [Vec<monitor::Summary>; MAX],
    log: [Vec<monitor::Event>; MAX],
    stats: [Stats; MAX],

    candidates: [Option<String>; MAX],
    saved: bool,
    retryable: bool,
    incident_count: usize,
    can_restore: bool,
    error: String,
    autostart: bool,
}
impl Bridge {
    fn candidate(&self, i: usize) -> Option<&String> {
        let t = self.slots[i].as_ref()?.trial.as_ref()?;
        let c = t.result.as_ref()?;
        if !t.group
            || c.partial
            || c.at != 1
            || c.rooms.len() != 1
            || Utc::now() - t.since >= chrono::Duration::minutes(15)
        {
            return None;
        }
        c.rooms.iter().next()
    }
    pub fn validate(&self, i: usize, r: Rule) -> Result<()> {
        if !r.valid() {
            return Err("检查间隔、复核或免打扰时间无效。".into());
        }
        if !r.enabled {
            return Ok(());
        }
        if r.expired(Utc::now().timestamp_millis()) {
            return Err("限时提醒已到期，请重新确认开启。".into());
        }
        if r.calendar.is_some() && !self.slots[i].as_ref().is_some_and(|s| s.calendar) {
            return Err("请先到账号连接为来源账号授权只读日历。".into());
        }
        if !r.dm && !r.group && r.calendar.is_none() {
            return Err("至少选择一种消息来源。".into());
        }
        if r.group
            && self.routes[i]
                .groups
                .keys()
                .all(|id| *self.routes[i].filter(id) == monitor::Filter::Off)
        {
            return Err(if r.external {
                "请先在收发测试中核验并确认一个允许外部成员的群。".into()
            } else {
                "请先在收发测试中核验一个已确认群。".into()
            });
        }
        if r.external && !self.routes[i].groups.values().any(|outside| *outside) {
            return Err("请先按含外部成员的范围重新测试并确认群。".into());
        }
        if r.external && !r.group {
            return Err("外部群范围需与群消息一起开启。".into());
        }
        let j = self.target(i, r);
        if !work::allowed(i, r, j)
            || !work::allowed(i, r, work::base(i, r))
            || r.also >= 1 << MAX
            || r.also & (1 << i) != 0
        {
            return Err("接收方向无效".into());
        }
        if ![&self.slots[i], &self.slots[j]].into_iter().all(|x| {
            x.as_ref()
                .is_some_and(|x| x.confirmed && x.user.renewable())
        }) {
            return Err("请先绑定并确认两个可续期的账号。".into());
        }
        if !self.slots[j].as_ref().unwrap().trusted() {
            return Err("旧版接收授权已失效，请关闭该方向后重新开启。".into());
        }
        if self.slots[j]
            .as_ref()
            .and_then(|x| x.scopes.as_ref())
            .is_some_and(|scopes| !scopes.iter().any(|scope| scope == "im:message:send_as_bot"))
        {
            return Err("接收应用缺少机器人发送权限。请在账号设置中检查应用权限，补齐 im:message:send_as_bot 后再开启。".into());
        }
        Ok(())
    }
    fn panel(&self, autostart: bool) -> Panel {
        let now = Utc::now().timestamp_millis();
        let both = self.selected(0)
            && self.selected(1)
            && self.routes[..2].iter().all(|r| {
                r.rule.enabled
                    && r.rule.calendar.is_some()
                    && !r.rule.muted(now)
                    && r.stats.calendar_error.is_empty()
                    && r.stats
                        .calendar_checked
                        .is_some_and(|t| (0..=180_000).contains(&(now - t)))
            });
        Panel {
            work: self.work,
            protected: self.protected,
            meeting: self.meeting,
            held: self.routes.each_ref().map(|r| r.focus.held.len()),
            local: self.routes.each_ref().map(|r| r.focus.local),
            refresh: self.slots.each_ref().map(|s| {
                s.as_ref().map_or((false, None), |x| {
                    (x.user.renewable(), x.user.refresh_until)
                })
            }),
            preflight: self
                .slots
                .each_ref()
                .map(|s| s.as_ref().is_some_and(Slot::preflight_ok)),
            filters: self
                .routes
                .each_ref()
                .map(|r| r.groups.keys().map(|id| r.filter(id).clone()).collect()),
            groups: self.routes.each_ref().map(|r| {
                r.groups
                    .iter()
                    .map(|(room, external)| (suffix(room), *external))
                    .collect()
            }),
            candidate_known: std::array::from_fn(|i| {
                self.candidate(i).is_some_and(|id| {
                    self.routes[i].groups.get(id).is_some_and(|v| {
                        self.slots[i]
                            .as_ref()
                            .and_then(|s| s.trial.as_ref())
                            .is_some_and(|t| *v == t.external)
                    })
                })
            }),
            candidate_external: self.slots.each_ref().map(|s| {
                s.as_ref()
                    .and_then(|x| x.trial.as_ref())
                    .is_some_and(|t| t.external)
            }),
            trusted: self
                .slots
                .each_ref()
                .map(|x| x.as_ref().is_some_and(Slot::trusted)),
            contacts: self.routes.each_ref().map(|r| r.focus.contacts.clone()),
            extras: self.extras.clone(),
            overlap: if both {
                calendar::overlap(&self.routes[0].agenda, &self.routes[1].agenda, now / 1000)
            } else {
                None
            },
            aliases: std::array::from_fn(|i| self.routes[i].alias.clone()),
            paused: std::array::from_fn(|i| self.routes[i].paused),
            next: std::array::from_fn(|i| self.routes[i].next()),
            daily: self.routes.each_ref().map(|r| r.summary(now)),
            log: std::array::from_fn(|i| self.routes[i].log.iter().cloned().collect()),
            rules: std::array::from_fn(|i| self.routes[i].rule),

            candidates: std::array::from_fn(|i| self.candidate(i).map(|s| suffix(s))),
            stats: std::array::from_fn(|i| self.routes[i].stats.clone()),
            saved: self.vault.enabled,
            retryable: self.vault.retryable,
            incident_count: self.incidents.len(),
            can_restore: self.vault.restore_pending && self.slots.iter().all(Option::is_none),
            error: self.vault.error.clone(),
            autostart,
        }
    }
    pub fn revisions(&self) -> [Option<String>; MAX] {
        std::array::from_fn(|i| self.slots[i].as_ref().and_then(|x| x.user.generation()))
    }
    pub(crate) fn maintain(&mut self, api: &Api, i: usize) {
        let Some(slot) = self.slots[i]
            .as_mut()
            .filter(|s| s.confirmed && s.user.renewable())
        else {
            return;
        };
        let now = Utc::now().timestamp();
        if !slot
            .user
            .refresh_until
            .map_or_else(|| slot.user.needs_refresh(), |at| at <= now + 86400)
        {
            return;
        }
        let before = slot.user.generation();
        let result = api.renew(&mut slot.user);
        let changed = before != slot.user.generation();
        let warning = format!("账号 {} 续期异常。", letter(i));
        if let Err(e) = result {
            let lost = !slot.user.renewable();
            for k in 0..MAX {
                let r = self.routes[k].rule;
                if k != i && !(r.enabled && self.selected(k) && self.target(k, r) == i) {
                    continue;
                }
                let route = &mut self.routes[k];
                if lost {
                    route.suspend()
                }
                route.stats.warning = true;
                route.stats.message = format!("{warning}{e}");
                route.mark();
            }
        } else {
            // A receiving-only account does not poll, so its old renewal
            // warning would otherwise remain visible until the next restart.
            for route in &mut self.routes {
                if route.stats.warning && route.stats.message.starts_with(&warning) {
                    route.stats.warning = false;
                    route.stats.message = format!("账号 {} 已恢复续期。", letter(i));
                    route.mark();
                }
            }
        }
        if changed && self.vault.enabled {
            let _ = self.save();
        }
    }
    pub fn tick(&mut self, api: &Api, i: usize, stop: &AtomicBool) {
        if !self.selected(i)
            || !self.routes[i].ready(Utc::now().timestamp_millis())
            || stop.load(Ordering::Acquire)
        {
            return;
        }
        if let Err(e) = self.validate(i, self.routes[i].rule) {
            self.routes[i].pause();
            self.routes[i].stats.warning = true;
            self.routes[i].stats.message = e;
            self.routes[i].mark();
            if self.vault.enabled {
                let _ = self.save();
            }
            return;
        }
        let before = self.revisions();
        let j = self.target(i, self.routes[i].rule);
        let Ok([Some(src), Some(dst)]) = self.slots.get_disjoint_mut([i, j]) else {
            return;
        };
        src.user.connected_tenant = Some(dst.user.tenant.clone());
        dst.user.cutoff = dst.cutoff();
        let r = &mut self.routes[i];
        r.destination = Some(j);
        r.focus.prefs = self.extras[i].clone();
        r.focus.until = self.meeting;
        r.focus.protected = self.protected;
        r.poll(api, &mut src.user, &dst.user, i, stop);
        dst.user.cutoff = None;
        if self.vault.enabled && (before != self.revisions() || !self.routes[i].rule.enabled) {
            let _ = self.save();
        }
    }
    pub(crate) fn change_group(&mut self, i: usize, id: &str, scope: Option<bool>) -> Result<()> {
        let r = &mut self.routes[i];
        if r.rule.enabled || r.paused {
            return Err("请先关闭这个方向。".into());
        }
        match scope {
            Some(external) => {
                if id.len() > 128 || !id.starts_with("oc_") || id.len() < 4 {
                    return Err("测试群标识无效。".into());
                }
                if r.groups.len() >= 20 && !r.groups.contains_key(id) {
                    return Err("每个来源最多确认 20 个群，请移除不再需要的群。".into());
                }
                r.filters.remove(id);
                r.groups.insert(id.to_owned(), external);
            }
            None => {
                r.filters.remove(id);
                r.groups.remove(id).ok_or("群已变化，请刷新后重试。")?;
            }
        }
        if r.groups.is_empty() {
            r.rule.group = false;
        }
        if !r.groups.values().any(|outside| *outside) {
            r.rule.external = false;
        }
        Ok(())
    }
    // Only an explicit new direction grants access. Loading a revoked or expired
    // legacy recipient never resumes its routes, and a scope query sends no card.
    pub(crate) fn enable_checked(&mut self, api: &Api, i: usize, op: &str, r: Rule) -> Result<()> {
        if i >= MAX
            || !r.enabled
            || !matches!(op, "enable" | "enable_day")
            || self.work.is_some()
            || self.routes[i].rule.enabled
            || self.routes[i].paused
            || !self.vault.error.is_empty()
        {
            return Err("请先处理保存错误、关闭原方向或切回按各方向设置。".into());
        }
        if !self.slots[i]
            .as_ref()
            .is_some_and(|s| s.confirmed && s.user.renewable())
        {
            return Err("请先连接并确认来源账号。".into());
        }
        let mut grants = Vec::new();
        for j in 0..MAX {
            if !work::allowed(i, r, j) {
                continue;
            }
            let slot = self.slots[j]
                .as_ref()
                .filter(|s| s.confirmed && s.user.renewable())
                .ok_or_else(|| format!("请先确认接收账号 {}。", letter(j)))?;
            let scopes = api
                .scopes(&slot.user.app, false)
                .map_err(|e| format!("无法检查接收账号 {} 的机器人权限。{e}", letter(j)))?;
            if !scopes.iter().any(|v| v == "im:message:send_as_bot") {
                return Err(format!("账号 {} 缺少机器人发送权限。请启用机器人，开通 im:message:send_as_bot 并发布应用。",letter(j)));
            }
            grants.push((j, scopes));
        }
        let mut old = Vec::new();
        for (j, scopes) in grants {
            let x = self.slots[j].as_mut().unwrap();
            old.push((j, x.verified, x.trust, x.scopes.replace(scopes)));
            x.verified = true;
            x.trust = Default::default();
        }
        let result = self.update(i, op, Some(r));
        if result.is_err() {
            for (j, verified, trust, scopes) in old {
                let x = self.slots[j].as_mut().unwrap();
                x.verified = verified;
                x.trust = trust;
                x.scopes = scopes;
            }
        }
        result
    }
    pub(crate) fn live_rule(
        &mut self,
        i: usize,
        expected: Rule,
        next: Rule,
        target: usize,
    ) -> Result<()> {
        let old = self.routes[i].rule;
        if !old.enabled
            || self.protected
            || old != expected
            || self.target(i, old) != target
            || !self.selected(i)
            || next
                != (Rule {
                    mode: next.mode,
                    interval: next.interval,
                    ..old
                })
        {
            return Err("方向或设置已变化，请刷新后重新核对。".into());
        }
        if old.until.is_some()
            || (!old.dm && !old.group && next.mode != old.mode)
            || !self.vault.error.is_empty()
        {
            return Err("当前方向不支持此修改，请检查限时提醒和保存状态。".into());
        }
        self.validate(i, next)?;
        self.routes[i].adjust(next, Utc::now().timestamp_millis());
        if self.vault.enabled {
            self.save()?;
        }
        Ok(())
    }
    pub(crate) fn sample_card(
        &mut self,
        api: &Api,
        i: usize,
        expected: Rule,
        j: usize,
    ) -> Result<()> {
        let r = self.routes[i].rule;
        if r != expected
            || !r.enabled
            || !self.selected(i)
            || self.target(i, r) != j
            || self.protected
            || !(r.dm || r.group)
        {
            return Err("请核对运行方向和共享屏幕保护状态。".into());
        }
        self.validate(i, r)?;
        let x = self.slots[j].as_mut().ok_or("接收账号未连接。")?;
        if x.last_test_card
            .is_some_and(|t| t.elapsed() < Duration::from_secs(60))
        {
            return Err("同一接收账号每分钟只能测试一次。".into());
        }
        x.last_test_card = Some(Instant::now());
        api.send_card(
            &x.user,
            monitor::sample(r.mode, !r.dm, i),
            &feishu::uuid(),
            || {
                x.confirmed
                    && x.trusted()
                    && x.user.renewable()
                    && !r.expired(Utc::now().timestamp_millis())
            },
        )
    }
    pub(crate) fn update(&mut self, i: usize, op: &str, rule: Option<Rule>) -> Result<()> {
        match op {
            "enable" | "enable_day" => {
                let mut r = rule.filter(|r| r.enabled).ok_or("规则无效。")?;
                let now = Utc::now().timestamp_millis();
                if op == "enable_day"
                    && (!r.dm
                        || r.mode != monitor::Mode::Count
                        || r.group
                        || r.calendar.is_some()
                        || r.also != 0
                        || r.interval != 30
                        || r.separate
                        || r.quiet.is_some())
                {
                    return Err("24 小时试用仅支持每 30 秒合并提醒一次私聊条数。".into());
                }
                r.until = (op == "enable_day").then_some(now + 86_400_000);
                if self.routes[i].rule.enabled || self.routes[i].paused {
                    return Err("请先停用方向再修改范围。".into());
                }
                if !self.vault.error.is_empty() {
                    return Err("请先在本机设置中处理保存错误。".into());
                }
                if self.work.is_some() {
                    return Err("请先切回自定义方向，再新增规则。".into());
                }
                self.validate(i, r)?;
                for j in 0..MAX {
                    if work::allowed(i, r, j)
                        && !self.slots[j]
                            .as_ref()
                            .is_some_and(|x| x.confirmed && x.trusted() && x.user.renewable())
                    {
                        return Err(format!("请确认接收账号 {}", letter(j)));
                    }
                    if work::allowed(i, r, j) && !self.slots[j].as_ref().is_some_and(Slot::can_send)
                    {
                        return Err(format!("接收账号 {} 缺少机器人发送权限。", letter(j)));
                    }
                }
                self.routes[i].set(r, now);
            }
            "stop" => self.routes[i].pause(),
            "clear" => {
                self.incidents.clear();
                for r in &mut self.routes {
                    r.clear_history();
                }
                return Ok(());
            }
            "suspend_one" => self.routes[i].suspend(),
            "suspend" => {
                for r in &mut self.routes {
                    r.suspend();
                }
            }
            "resume" | "resume_one" => {
                if !self.vault.error.is_empty() {
                    return Err("请先处理保存错误。".into());
                }
                for (k, r) in self.routes.iter().enumerate() {
                    if r.paused && (op == "resume" || i == k) {
                        self.validate(
                            k,
                            Rule {
                                enabled: true,
                                ..r.rule
                            },
                        )?;
                    }
                }
                let now = Utc::now().timestamp_millis();
                for (k, r) in self.routes.iter_mut().enumerate() {
                    if r.paused && (op == "resume" || i == k) {
                        r.set(
                            Rule {
                                enabled: true,
                                ..r.rule
                            },
                            now,
                        );
                    }
                }
            }
            "pause" => {
                for route in &mut self.routes {
                    if route.rule.enabled || route.paused {
                        route.pause()
                    }
                }
            }
            "approve_room" | "approve_external_room" => {
                let external = op == "approve_external_room";
                if self.slots[i]
                    .as_ref()
                    .and_then(|s| s.trial.as_ref())
                    .is_none_or(|t| t.external != external)
                {
                    return Err("测试范围已变化，请重新核对。".into());
                }
                let id = self
                    .candidate(i)
                    .ok_or("请在目标群完成直接 @我 测试，15 分钟内只能匹配一条。")?
                    .clone();
                self.change_group(i, &id, Some(external))?;
            }
            "save" => {
                if !self.vault.error.is_empty() && !self.vault.retryable {
                    return Err("无法读取原有连接。请先检查系统权限，再重新打开应用。".into());
                }
                if self.slots.iter().flatten().next().is_none()
                    || self.slots.iter().filter(|s| s.is_some()).any(|s| {
                        !s.as_ref()
                            .is_some_and(|x| x.confirmed && x.user.renewable())
                    })
                {
                    return Err("请先确认所有已连接账号，并确保可以续期。".into());
                }
                return self.save_manual();
            }
            "forget" => return self.forget(),
            _ => return Err("不支持的规则操作。".into()),
        }
        if matches!(op, "pause" | "stop") && !self.routes.iter().any(|r| r.rule.enabled || r.paused)
        {
            self.work = None;
        }
        if self.vault.enabled {
            self.save()?
        }
        Ok(())
    }
}
#[tauri::command]
#[allow(clippy::too_many_arguments)] // Keep each IPC argument independently optional.
pub async fn controls(
    app: AppHandle,
    runtime: State<'_, Runtime>,
    op: String,
    index: usize,
    rule: Option<Rule>,
    alias: Option<String>,
    value: Option<usize>,
    prefs: Option<work::Prefs>,
    filter: Option<monitor::Filter>,
    expected: Option<Rule>,
) -> Result<Panel> {
    if index >= MAX {
        return Err("账号无效。".into());
    }
    let state = runtime.inner().clone();
    let transition = matches!(op.as_str(), "work" | "shield" | "meeting" | "live_mode")
        .then(|| state.transition());
    match op.as_str() {
        "stop" | "suspend_one" => state.stop[index].store(true, Ordering::Release),
        "pause" | "suspend" => state.halt(),
        _ => {}
    }
    tauri::async_runtime::spawn_blocking(move || {
        let _transition = transition;
        let mut b = if op == "status" {
            state.inner.try_lock().map_err(|_| "正在检查")?
        } else {
            state.inner.lock().map_err(|_| "请重启应用")?
        };
        let launcher = app.autolaunch();
        match op.as_str() {
            "status" => (),
            "live_mode" | "live_interval" => {
                let old = expected.ok_or("缺少原规则。")?;
                let new = rule.ok_or("缺少新规则。")?;
                if (op == "live_interval" && old.mode != new.mode)
                    || (op == "live_mode" && old.interval != new.interval)
                {
                    return Err("请一次修改一项。".into());
                }
                b.live_rule(index, old, new, value.ok_or("请确认接收账号。")?)?;
            }
            "sample_card" => {
                b.sample_card(
                    &state.delivery_api()?,
                    index,
                    expected.ok_or("缺少原规则。")?,
                    value.ok_or("请确认接收账号。")?,
                )?;
            }
            "restore_saved" if !cfg!(debug_assertions) => b.restore_saved()?,
            "work" | "meeting" | "shield" => b.mode(&op, value.ok_or("设置缺失")?)?,
            "dismiss" => b.routes[index].focus.local = 0,
            "check_now" => {
                if !b.selected(index)
                    || b.meeting > Utc::now().timestamp_millis()
                    || b.routes[index].rule.muted(Utc::now().timestamp_millis())
                    || b.routes[index].failures > 0
                {
                    return Err("切换、会议、免打扰或重试等待期间无法提前检查。".into());
                }
                let r = &mut b.routes[index];
                if !r.rule.enabled || !r.rule.verify {
                    return Err("请先启用近期私聊复核".into());
                }
                r.check_now();
            }
            "prefs" => {
                let v = prefs.ok_or("配置缺失")?;
                if v.people.len() > 50
                    || v.keywords.len() > 20
                    || v.keywords
                        .iter()
                        .any(|k| k.trim().is_empty() || k.len() > 90)
                    || v.people.iter().any(|k| k.len() > 128 || k.is_empty())
                {
                    return Err("请限制在 20 个关键词和 50 位联系人内。".into());
                }
                b.extras[index] = v;
                if b.vault.enabled {
                    b.save()?
                }
            }
            "alias" => {
                b.routes[index].alias = account_alias(&alias.unwrap_or_default())?;
                if b.vault.enabled {
                    b.save()?
                }
            }
            "remove_room" | "filter_room" => {
                let id = b.routes[index]
                    .groups
                    .keys()
                    .nth(value.ok_or("请选择要移除的群。")?)
                    .cloned()
                    .ok_or("群列表已变化。")?;
                if alias.as_deref() != Some(suffix(&id).as_str()) {
                    return Err("群列表已变化，请重新核对。".into());
                }
                if op == "remove_room" {
                    b.change_group(index, &id, None)?;
                } else {
                    let f = filter
                        .filter(|f| f.valid())
                        .ok_or("请填写 1–6 个关键词，每个最多 20 字。")?;
                    let route = &mut b.routes[index];
                    if route.rule.enabled || route.paused {
                        return Err("请先关闭这个方向。".into());
                    }
                    route.filters.insert(id, f);
                }
                if b.vault.enabled {
                    b.save()?;
                }
            }
            "startup_on" | "startup_off" => set_startup(&app, op == "startup_on")?,
            "save" if cfg!(debug_assertions) => return Err("仅安装版可保存授权。".into()),
            _ => {
                let paused = b.routes.each_ref().map(|r| r.paused);
                if matches!(op.as_str(), "enable" | "enable_day") {
                    if let Err(e) = b.enable_checked(
                        &state.delivery_api()?,
                        index,
                        &op,
                        rule.ok_or("缺少提醒设置")?,
                    ) {
                        b.incident(Some(index), "开启转发", &e);
                        return Err(e);
                    }
                } else {
                    b.update(index, &op, rule)?;
                }
                if op == "resume" || op == "resume_one" {
                    for (i, was) in paused.into_iter().enumerate() {
                        if was && b.routes[i].rule.enabled {
                            state.stop[i].store(false, Ordering::Release)
                        }
                    }
                }
                if op == "enable" || op == "enable_day" {
                    state.stop[index].store(false, Ordering::Release)
                }
            }
        }
        Ok(b.panel(launcher.is_enabled().unwrap_or(false)))
    })
    .await
    .map_err(|_| "设置操作中断。".to_string())?
}
// A command can be waiting on a slow Feishu request. Block the final
// submission step immediately, without changing a user's explicit pause flags.
pub(crate) struct Transition(Arc<std::sync::atomic::AtomicUsize>);
impl Drop for Transition {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}
impl Runtime {
    pub(crate) fn transition(&self) -> Transition {
        self.switching.fetch_add(1, Ordering::AcqRel);
        Transition(self.switching.clone())
    }
    pub(crate) fn changing(&self) -> bool {
        self.switching.load(Ordering::Acquire) > 0
    }
    pub(crate) fn delivery_api(&self) -> Result<Api> {
        let mut api = Api::new()?;
        api.switching = Some(self.switching.clone());
        Ok(api)
    }
    pub fn halt(&self) {
        for flag in self.stop.iter() {
            flag.store(true, Ordering::Release)
        }
    }
}
pub(crate) fn set_startup(app: &AppHandle, on: bool) -> Result<()> {
    if cfg!(any(debug_assertions, test)) {
        return Err("请使用安装版设置登录启动。".into());
    }
    if on {
        app.autolaunch()
            .enable()
            .map_err(|_| "无法添加登录项。".to_string())
    } else {
        app.autolaunch()
            .disable()
            .map_err(|_| "无法移除登录项。".to_string())
    }
}
pub(crate) fn hide_window(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.hide();
        #[cfg(target_os = "macos")]
        let _ = app.set_dock_visibility(false);
    }
}
pub(crate) fn show(app: &AppHandle) {
    #[cfg(target_os = "macos")]
    let _ = app.set_dock_visibility(true);
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}
pub fn launch(runtime: Runtime) {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| show(app)))
        .plugin(
            tauri_plugin_autostart::Builder::new()
                .arg("--background")
                .build(),
        )
        .manage(runtime)
        .setup(|app| {
            let state = app.state::<Runtime>().inner().clone();
            let path = app.path().app_local_data_dir()?.join("saved-pair.v2");
            let mut b = state.inner.lock().unwrap();
            if !cfg!(debug_assertions) && (b.prepared.iter().all(Option::is_none) || !path.exists())
            {
                if let Err(e) = b.load(path) {
                    b.vault.restore_pending = true;
                    b.incident(None, "读取本机连接", &e);
                    b.vault.error =
                        "未能读取保存的连接。请到「本机设置」手动恢复，后台不会反复请求授权。"
                            .into();
                }
            }
            let hide = std::env::args_os().any(|a| a == "--background")
                && b.vault.enabled
                && b.routes.iter().any(|r| r.rule.enabled);
            drop(b);
            quick::install(app.handle(), &state)?;
            if hide {
                hide_window(app.handle())
            } else {
                show(app.handle())
            }
            std::thread::spawn(move || {
                let mut renewal = [0i64; MAX];
                loop {
                    std::thread::sleep(Duration::from_secs(1));
                    for (i, next) in renewal.iter_mut().enumerate() {
                        if let Ok(mut b) = state.inner.try_lock() {
                            let now = Utc::now().timestamp();
                            if now >= *next && b.slots[i].is_some() {
                                *next = now + 3600;
                                if let Ok(api) = Api::new() {
                                    b.maintain(&api, i);
                                    if b.slots[i].as_ref().is_some_and(|s| {
                                        s.user.renewable()
                                            && s.user.refresh_until.map_or_else(
                                                || s.user.needs_refresh(),
                                                |t| t <= now + 3600,
                                            )
                                    }) {
                                        *next = now + 300;
                                    }
                                }
                            }
                            if i == 0 {
                                let expired = b.expire();
                                if expired && b.vault.enabled {
                                    let _ = b.save();
                                }
                            }
                            if state.changing()
                                || !b.selected(i)
                                || !b.routes[i].ready(Utc::now().timestamp_millis())
                            {
                                continue;
                            }
                            match state.delivery_api() {
                                Ok(api) => b.tick(&api, i, &state.stop[i]),
                                Err(e) => {
                                    b.routes[i].stats.warning = true;
                                    b.routes[i].stats.message = e;
                                    b.routes[i].mark();
                                }
                            }
                        }
                    }
                }
            });
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                hide_window(window.app_handle());
            }
        })
        .invoke_handler(tauri::generate_handler![
            operate,
            cancel_login,
            inspect_application,
            updates::check_update,
            updates::open_release,
            prepared_apps,
            check::self_check,
            diagnostics::export_diagnostics,
            controls,
            review::reconcile,
            review::materials,
            assistant::model,
            assistant::analyze,
            work::availability,
            work::setup
        ])
        .build(tauri::generate_context!())
        .expect("无法启动 Larky")
        .run(|_app, event| {
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Reopen { .. } = event {
                show(_app);
            }
            if let tauri::RunEvent::ExitRequested { .. } = event {
                _app.state::<Runtime>().halt()
            }
        });
}
