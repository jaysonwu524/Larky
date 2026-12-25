//! Native menus control the real scheduler even when the webview is hidden.
//! No chat bodies, credentials, calendar titles or API errors reach a menu.
use super::*;
use monitor::Mode;
use std::{collections::HashMap, sync::mpsc};
use tauri::{
    menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu},
    tray::TrayIconBuilder,
    AppHandle, Manager,
};
use tauri_plugin_autostart::ManagerExt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Setting {
    Interval(u16),
    Lead(u16),
    Separate(bool),
    Counts,
    HideTitles,
    QuietNight(u8),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    Open(u8, usize),
    ToggleWindow,
    Quit,
    Startup(bool),
    ModeSet(&'static str, usize),
    Control(usize, &'static str),
    Snooze(usize, i64, bool),
    Change(usize, Setting),
}
#[derive(Debug, PartialEq, Eq)]
enum Row {
    Label(String),
    Item(String, Action),
    Check(String, bool, Action),
    Group(String, Vec<Row>),
    Line,
}
use Action::*;
use Row::*;
use Setting::*;

impl Bridge {
    pub(crate) fn adjust(&mut self, i: usize, setting: Setting) -> Result<()> {
        let route = &self.routes[i];
        if !route.rule.enabled && !route.paused {
            return Err("请先在主窗口确认转发方向。".into());
        }
        let mut r = route.rule;
        match setting {
            Interval(v) => r.interval = v,
            QuietNight(days) if r.quiet.is_none() && matches!(days, 31 | 127) => {
                r.quiet = Some([1320, 480]);
                r.days = days;
            }
            Separate(v) if r.dm || r.group => r.separate = v,
            Counts if r.dm || r.group => r.mode = Mode::Count,
            Lead(v) => r.calendar.as_mut().ok_or("未启用日历。")?.minutes = v,
            HideTitles => r.calendar.as_mut().ok_or("未启用日历。")?.titles = false,
            _ => return Err("当前方向未启用消息。".into()),
        }
        self.validate(i, r)?;
        self.routes[i].adjust(r, Utc::now().timestamp_millis());
        if self.vault.enabled {
            self.save()?;
        }
        Ok(())
    }
    fn menu_name(&self, n: usize) -> String {
        let alias = &self.routes[n].alias;
        if alias.is_empty() || self.protected {
            format!("账号 {}", letter(n))
        } else {
            format!(
                "{} · {}",
                letter(n),
                alias.chars().take(8).collect::<String>().replace('&', "&&")
            )
        }
    }
    fn branch(&self, i: usize, now: i64) -> Row {
        let route = &self.routes[i];
        let r = route.rule;
        let status = if route.paused {
            "已暂停"
        } else if route.stats.warning {
            "需检查"
        } else if !r.enabled {
            "未开启"
        } else if r.muted(now) {
            "免打扰"
        } else {
            "运行中"
        };
        let status = if r.enabled && !self.selected(i) {
            "待切换"
        } else {
            status
        };
        let title = format!(
            "{} → {}　{status}",
            self.menu_name(i),
            self.menu_name(self.target(i, r))
        );
        let mut rows = vec![];
        if r.enabled || route.paused {
            let mut scope = vec![];
            if r.dm {
                scope.push("私聊")
            }
            if r.group {
                scope.push("群消息")
            }
            if r.calendar.is_some() {
                scope.push("日历")
            }
            rows.push(Label(scope.join(" · ")));
            if let Some(end) = r.until.and_then(chrono::DateTime::from_timestamp_millis) {
                rows.push(Label(format!(
                    "{} 自动关闭",
                    end.with_timezone(&chrono::Local).format("%m/%d %H:%M")
                )));
            }
            if r.group {
                let count = route
                    .groups
                    .keys()
                    .filter(|id| *route.filter(id) != monitor::Filter::Off)
                    .count();
                rows.push(Label(format!("已选 {count} 个群")));
                rows.push(Item("查看群筛选…".into(), Open(3, i)));
            }
            if r.quiet.is_none() {
                rows.push(Group(
                    "夜间免打扰".into(),
                    vec![
                        Item("每天 22:00 至次日 08:00".into(), Change(i, QuietNight(127))),
                        Item(
                            "周一至周五 22:00 至次日 08:00".into(),
                            Change(i, QuietNight(31)),
                        ),
                    ],
                ));
            } else {
                rows.push(Item("调整免打扰…".into(), Open(3, i)));
            }
            if route.stats.pending > 0 {
                rows.push(Label(format!("待核对 {} 条", route.stats.pending)));
            }

            rows.push(if route.paused {
                Item("恢复此方向".into(), Control(i, "resume_one"))
            } else {
                Item("暂停此方向".into(), Control(i, "suspend_one"))
            });
            rows.push(Line);
            rows.push(Group(
                format!("检查间隔　{} 秒", r.interval),
                [15, 30, 60, 120]
                    .into_iter()
                    .map(|v| Check(format!("{v} 秒"), v == r.interval, Change(i, Interval(v))))
                    .collect(),
            ));
            if r.dm || r.group {
                let mode = match r.mode {
                    Mode::Count => "仅计数",
                    Mode::Digest => "合并简报",
                    Mode::Summary => "重点摘要",
                    Mode::Preview => "消息预览",
                };
                let mut msg = vec![
                    Check("按会话合并".into(), !r.separate, Change(i, Separate(false))),
                    Check("逐条提醒".into(), r.separate, Change(i, Separate(true))),
                ];
                if r.mode != Mode::Count {
                    msg.extend([Line, Item("改为仅计数".into(), Change(i, Counts))]);
                }
                rows.push(Group(format!("消息提醒　{mode}"), msg));
            }
            if let Some(plan) = r.calendar {
                let mut opts: Vec<_> = [5, 10, 15, 30, 60]
                    .into_iter()
                    .map(|m| {
                        Check(
                            format!("提前 {m} 分钟"),
                            m == plan.minutes,
                            Change(i, Lead(m)),
                        )
                    })
                    .collect();
                if plan.titles {
                    opts.extend([Line, Item("隐藏日程标题".into(), Change(i, HideTitles))]);
                }
                rows.push(Group(format!("日历提醒　提前 {} 分钟", plan.minutes), opts));
            }
            rows.extend([Line, Item("停止此方向".into(), Control(i, "stop"))]);
        }
        if r.enabled && self.selected(i) && r.calendar.is_some() {
            if let Some(t) = route.agenda.reminder() {
                rows.push(Label(format!(
                    "本机再提醒　{}",
                    chrono::DateTime::from_timestamp(t, 0)
                        .unwrap()
                        .with_timezone(&chrono::Local)
                        .format("%H:%M")
                )));
            }
            for &start in route.agenda.upcoming.iter().take(3) {
                let mut actions = vec![];
                if start > now / 1000 + 300 {
                    actions.push(Item("5 分钟后".into(), Snooze(i, start, false)))
                }
                if start > now / 1000 + 120 {
                    actions.push(Item("开始前 2 分钟".into(), Snooze(i, start, true)))
                }
                if !actions.is_empty() {
                    rows.push(Group(
                        format!(
                            "本机再提醒　{} 开始",
                            chrono::DateTime::from_timestamp(start, 0)
                                .unwrap()
                                .with_timezone(&chrono::Local)
                                .format("%H:%M")
                        ),
                        actions,
                    ))
                }
            }
        }
        rows.push(Item(
            if r.enabled || route.paused {
                "配置此方向…"
            } else {
                "开启转发…"
            }
            .into(),
            Open(3, i),
        ));
        Group(title, rows)
    }
    fn menu_rows(&self, startup: bool, err: bool) -> Vec<Row> {
        let now = Utc::now().timestamp_millis();
        let running = self.routes.iter().filter(|r| r.rule.enabled).count();
        let paused = self.routes.iter().any(|r| r.paused);
        let status = if err {
            "操作失败，请检查设置"
        } else if !self.vault.error.is_empty() {
            "请检查保存的连接"
        } else if self.routes.iter().any(|r| r.stats.warning) {
            "有异常，请查看运行记录"
        } else if self.work.is_some() && running > 0 {
            "工作账号模式"
        } else if running > 2 {
            "多向运行"
        } else if running == 2 {
            "双向运行"
        } else if running == 1 {
            "单向运行"
        } else if paused {
            "已暂停"
        } else if self.slots[..self.count()]
            .iter()
            .any(|s| s.as_ref().is_none_or(|s| !s.confirmed))
        {
            "待连接"
        } else {
            "待开启"
        };
        // Keep initial setup focused. Once connected, expose the route controls.
        if running == 0
            && !paused
            && !self.protected
            && self.work.is_none()
            && self.meeting <= now
            && self.slots.iter().flatten().filter(|s| s.confirmed).count() < 2
        {
            return vec![
                Label(format!("Larky　·　{status}")),
                Item("账号连接…".into(), Open(0, 0)),
                Item("本机设置…".into(), Open(4, 0)),
                Item("使用说明…".into(), Open(10, 0)),
                Line,
                Item("显示或隐藏主窗口".into(), ToggleWindow),
                Item("退出 Larky".into(), Quit),
            ];
        }
        let mut rows = vec![
            Label(if let Some(i) = self.work {
                format!("{}接收　·　{status}", self.menu_name(i))
            } else {
                format!("Larky　·　{status}")
            }),
            Item("运行概览".into(), Open(5, 0)),
            Line,
        ];
        let mut directions = Vec::new();
        for i in 0..self.count() {
            let route = &self.routes[i];
            let rule = route.rule;
            if rule.enabled || route.paused {
                let (label, op) = if route.paused {
                    ("恢复", "resume_one")
                } else {
                    ("暂停", "suspend_one")
                };
                let waiting = if !self.selected(i) {
                    "（待切换）"
                } else {
                    ""
                };
                rows.push(Item(
                    format!(
                        "{label}　{} → {}{waiting}",
                        self.menu_name(i),
                        self.menu_name(self.target(i, rule))
                    ),
                    Control(i, op),
                ));
            }
            directions.push(self.branch(i, now));
        }
        if running > 1 {
            rows.push(Item("暂停全部转发".into(), Control(0, "suspend")));
        }
        if self.routes.iter().filter(|r| r.paused).count() > 1 {
            rows.push(Item("恢复已暂停的方向".into(), Control(0, "resume")));
        }
        if running == 0 && !paused {
            rows.push(Item("开启转发…".into(), Open(5, 0)));
        }
        let mut choices = vec![Check(
            "按各方向设置".into(),
            self.work.is_none(),
            ModeSet("work", MAX),
        )];
        for j in 0..self.count() {
            if self
                .routes
                .iter()
                .enumerate()
                .any(|(k, r)| r.rule.enabled && work::allowed(k, r.rule, j))
            {
                choices.push(Check(
                    format!("用{}接收", self.menu_name(j)),
                    self.work == Some(j),
                    ModeSet("work", j),
                ))
            }
        }
        for (i, r) in self.routes.iter().enumerate() {
            if r.rule.enabled && self.selected(i) && !r.rule.muted(now) {
                if let Some(t) = r.agenda.alert.filter(|t| *t > now / 1000) {
                    rows[0] = Label(format!(
                        "账号 {}　·　{} 有日程",
                        letter(i),
                        chrono::DateTime::from_timestamp(t, 0)
                            .unwrap()
                            .with_timezone(&chrono::Local)
                            .format("%H:%M")
                    ));
                    break;
                }
            }
        }
        if choices.len() > 1 || self.work.is_some() {
            rows.push(Group("接收账号".into(), choices));
        }
        rows.push(Group("转发设置".into(), directions));
        rows.push(Line);
        let in_meeting = self.meeting > now;
        rows.push(Group(
            if in_meeting {
                "会议中".into()
            } else {
                "会议模式".into()
            },
            [0, 15, 30, 60]
                .into_iter()
                .map(|n| {
                    Item(
                        if n == 0 {
                            "结束会议".into()
                        } else {
                            format!("{n} 分钟")
                        },
                        ModeSet("meeting", n),
                    )
                })
                .collect(),
        ));
        rows.push(Check(
            "共享屏幕保护".into(),
            self.protected,
            ModeSet("shield", usize::from(!self.protected)),
        ));
        rows.push(Item("AI 助手…".into(), Open(7, 0)));
        rows.push(Item("共同空档…".into(), Open(8, 0)));
        rows.push(Line);
        if running > 0 || paused {
            rows.extend([Item("停止全部转发".into(), Control(0, "pause")), Line])
        }
        rows.extend([
            Check("登录系统时启动".into(), startup, Startup(!startup)),
            Item("运行记录".into(), Open(6, 0)),
            Group(
                "更多设置".into(),
                vec![
                    Item("账号连接…".into(), Open(0, 0)),
                    Item("本机设置…".into(), Open(4, 0)),
                    Line,
                    Item("收发测试…".into(), Open(1, 0)),
                    Item("配置清单…".into(), Open(2, 0)),
                ],
            ),
            Line,
            Item("显示或隐藏主窗口".into(), ToggleWindow),
            Item("退出 Larky".into(), Quit),
        ]);
        rows
    }
}

type Bindings = HashMap<String, Action>;
fn render(
    app: &AppHandle,
    rows: &[Row],
    parent: Option<&Submenu<tauri::Wry>>,
    root: &Menu<tauri::Wry>,
    bindings: &mut Bindings,
) -> tauri::Result<()> {
    let append = |it: &dyn tauri::menu::IsMenuItem<tauri::Wry>| match parent {
        Some(s) => s.append(it),
        None => root.append(it),
    };
    for row in rows {
        match row {
            Line => append(&PredefinedMenuItem::separator(app)?)?,
            Label(text) => append(&MenuItem::new(app, text, false, None::<&str>)?)?,
            Group(name, children) => {
                let sub = Submenu::new(app, name, true)?;
                render(app, children, Some(&sub), root, bindings)?;
                append(&sub)?;
            }
            Item(text, action) | Check(text, _, action) => {
                let id = format!("bridge-{action:?}");
                bindings.insert(id.clone(), *action);
                if let Check(_, checked, _) = row {
                    append(&CheckMenuItem::with_id(
                        app,
                        id,
                        text,
                        true,
                        *checked,
                        None::<&str>,
                    )?)?
                } else {
                    append(&MenuItem::with_id(app, id, text, true, None::<&str>)?)?
                }
            }
        }
    }
    Ok(())
}
fn build(app: &AppHandle, rows: &[Row]) -> tauri::Result<(Menu<tauri::Wry>, Bindings)> {
    let menu = Menu::new(app)?;
    let mut bindings = Bindings::new();
    render(app, rows, None, &menu, &mut bindings)?;
    Ok((menu, bindings))
}

fn navigate(app: &AppHandle, page: u8, i: usize, failed: bool) {
    desktop::show(app);
    if let Some(w) = app.get_webview_window("main") {
        // Only numeric page and direction constants are passed into the webview.
        let _ = w.eval(format!(
            "window.dispatchEvent(new CustomEvent('bridge:navigate',{{detail:[{page},{i},{failed}]}}))"
        ));
    }
}

fn apply(rt: &Runtime, cmd: Action) -> Result<()> {
    let mut b = rt.inner.lock().map_err(|_| "请重启应用")?;
    match cmd {
        Control(i, op) => {
            let old = b.routes.each_ref().map(|r| r.paused);
            b.update(i, op, None)?;
            for (k, was) in old.into_iter().enumerate() {
                if was && b.routes[k].rule.enabled {
                    rt.stop[k].store(false, Ordering::Release);
                }
            }
            Ok(())
        }
        Snooze(i, t, before) if b.selected(i) && b.routes[i].rule.enabled => {
            b.routes[i].agenda.snooze(t, before, Utc::now().timestamp())
        }
        Change(i, s) => b.adjust(i, s),
        ModeSet(op, v) => b.mode(op, v),
        _ => Err("无效的快捷操作".into()),
    }
}
pub(crate) fn install(app: &AppHandle, rt: &Runtime) -> tauri::Result<()> {
    let startup = app.autolaunch().is_enabled().unwrap_or(false);
    let mut previous = rt.inner.lock().unwrap().menu_rows(startup, false);
    let (menu, map) = build(app, &previous)?;
    let bindings = Arc::new(Mutex::new(map));
    let lookup = bindings.clone();
    let (tx, rx) = mpsc::channel();
    #[cfg(target_os = "macos")]
    let icon = tauri::image::Image::new(include_bytes!("../icons/tray.rgba"), 44, 44);
    #[cfg(not(target_os = "macos"))]
    let icon = app.default_window_icon().unwrap().clone();
    let tray = TrayIconBuilder::with_id("bridge")
        .icon(icon)
        .icon_as_template(cfg!(target_os = "macos"))
        .tooltip("Larky")
        .menu(&menu)
        .show_menu_on_left_click(true)
        .on_menu_event(move |app, event| {
            let Some(cmd) = lookup
                .lock()
                .ok()
                .and_then(|map| map.get(event.id.as_ref() as &str).copied())
            else {
                return;
            };
            let rt = app.state::<Runtime>();
            match cmd {
                Open(page, i) => return navigate(app, page, i, false),
                ToggleWindow => {
                    if app.get_webview_window("main").is_some_and(|w| {
                        w.is_visible().unwrap_or(false) && !w.is_minimized().unwrap_or(false)
                    }) {
                        desktop::hide_window(app)
                    } else {
                        desktop::show(app)
                    }
                    return;
                }
                ModeSet("shield", 1) => desktop::hide_window(app),
                Quit => {
                    rt.halt();
                    return app.exit(0);
                }
                Control(_, "pause" | "suspend") => rt.halt(),
                Control(i, "stop" | "suspend_one") => rt.stop[i].store(true, Ordering::Release),
                _ => (),
            }
            let guard = matches!(cmd, ModeSet(_, _) | Change(_, Counts | HideTitles))
                .then(|| rt.transition());
            let _ = tx.send((cmd, guard));
        })
        .build(app)?;
    let app = app.clone();
    let rt = rt.clone();
    // Never block the native event loop on a Feishu request or credential store.
    std::thread::spawn(move || {
        let mut last_failure: Option<Instant> = None;
        let mut dirty = false;
        let mut alerted = [false; MAX];
        loop {
            match rx.recv_timeout(Duration::from_secs(1)) {
                Ok((cmd, _transition)) => {
                    let result = if let Startup(on) = cmd {
                        desktop::set_startup(&app, on)
                    } else {
                        apply(&rt, cmd)
                    };
                    last_failure = result.is_err().then(Instant::now);
                    dirty = true;
                    if last_failure.is_some() {
                        navigate(&app, 4, 0, true)
                    }
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
                Err(mpsc::RecvTimeoutError::Timeout) => (),
            }
            let startup = app.autolaunch().is_enabled().unwrap_or(false);
            let Ok(b) = rt.inner.try_lock() else { continue };
            let rows = b.menu_rows(
                startup,
                last_failure.is_some_and(|at| at.elapsed() < Duration::from_secs(20)),
            );
            let now = Utc::now().timestamp_millis();
            let mut notify = false;
            for (i, r) in b.routes.iter().enumerate() {
                let abnormal = b.selected(i)
                    && !r.rule.muted(now)
                    && ((r.rule.enabled
                        && (r.failures >= 3 || now - r.stats.checked.unwrap_or(r.start) > 300000))
                        || (!r.rule.enabled && r.stats.warning));
                if abnormal && !alerted[i] {
                    notify = true
                }
                alerted[i] = abnormal;
            }
            drop(b);
            if notify {
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.request_user_attention(Some(tauri::UserAttentionType::Informational));
                }
            }
            if !dirty && previous == rows {
                continue;
            }
            let (Ok((menu, map)), Some(Label(title))) = (build(&app, &rows), rows.first()) else {
                continue;
            };
            if tray.set_menu(Some(menu)).is_err() {
                continue;
            }
            *bindings.lock().unwrap() = map;
            if title.ends_with("有日程") && previous.first() != rows.first() {
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.request_user_attention(Some(tauri::UserAttentionType::Informational));
                }
            }
            let _ = tray.set_tooltip(Some(title));
            previous = rows;
            dirty = false;
        }
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn menu_reflects_real_state_and_excludes_diagnostic_content() {
        let mut b = Bridge::default();
        let hidden = format!("{:?}", b.menu_rows(false, false));
        assert!(!hidden.contains("resume") && !hidden.contains("Interval"));
        assert!(hidden.contains("账号连接") && hidden.contains("使用说明"));
        assert!(!hidden.contains("工作账号") && !hidden.contains("会议模式"));
        b.routes[0].rule.enabled = true;
        b.routes[0].rule.dm = true;
        b.routes[0].alias = "测试公司".into();
        b.routes[0].stats.message = "sensitive content".into();
        let active = format!("{:?}", b.menu_rows(true, false));
        assert!(active.contains("单向运行") && active.contains("suspend_one"));
        assert!(active.contains("Startup(false)") && !active.contains("sensitive content"));
        assert!(b.menu_rows(false, false).iter().any(|r| matches!(r, Row::Item(label, Action::Control(0, "suspend_one")) if label.contains("测试公司"))));
        b.protected = true;
        assert!(!format!("{:?}", b.menu_rows(false, false)).contains("测试公司"));
        b.routes[0].suspend();
        let paused = format!("{:?}", b.menu_rows(false, false));
        assert!(paused.contains("resume_one") && !paused.contains("suspend_one"));
    }
}
