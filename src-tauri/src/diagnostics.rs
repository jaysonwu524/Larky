use super::*;
use std::{fmt::Write as _, io::Write as _, path::Path};
use tauri::Manager;

// Never serialize Bridge, Panel, account data, arbitrary error messages or user input.
pub(crate) struct Incident {
    at: i64,
    source: Option<usize>,
    phase: &'static str,
    reason: &'static str,
}
fn category(s: &str) -> &'static str {
    for (needle, tag) in [
        ("（9499）", "9499 接口请求异常"),
        ("近期私聊复核受限", "近期私聊复核受限"),
        ("还有下一页", "搜索待续页"),
        ("候选较多", "队列待处理"),
        ("（20049）", "20049 授权校验"),
        ("（20071）", "20071 回调地址"),
        ("（20037）", "20037 续期失效"),
        ("（20064）", "20064 续期失效"),
        ("（20010）", "20010 企业身份"),
        ("（99991672）", "99991672 应用权限"),
        ("（99991679）", "99991679 应用权限"),
        ("（99991663）", "99991663 应用权限"),
        ("（230020）", "230020 请求频率"),
        ("（230001）", "230001 搜索条件"),
        ("凭据库", "系统凭据库访问或保存记录异常"),
        ("网络", "网络异常"),
        ("超时", "请求超时"),
        ("频率", "请求过于频繁"),
        ("权限", "权限不足"),
        ("授权", "授权异常"),
        ("续期", "续期异常"),
        ("验证", "验证异常"),
        ("投递", "投递异常"),
        ("日历", "日历异常"),
        ("搜索", "搜索异常"),
        ("取消", "操作取消"),
    ] {
        if s.contains(needle) {
            return tag;
        }
    }
    "其他异常"
}
fn stamp(t: i64) -> String {
    DateTime::<Utc>::from_timestamp_millis(t)
        .map(|t| t.to_rfc3339_opts(chrono::SecondsFormat::Secs, true))
        .unwrap_or_else(|| "-".into())
}
fn slot(i: Option<usize>) -> char {
    i.filter(|&i| i < MAX).map(letter).unwrap_or('-')
}
#[derive(Deserialize, Clone, Copy, Debug)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Kind {
    All,
    Sent,
    Error,
    Gap,
    Recovery,
}
impl Bridge {
    pub(crate) fn incident(&mut self, i: Option<usize>, phase: &'static str, error: &str) {
        self.incidents.push_front(Incident {
            source: i.filter(|&x| x < MAX),
            phase,
            reason: category(error),
            at: Utc::now().timestamp_millis(),
        });
        self.incidents.truncate(100);
    }
    fn report(&self, source: Option<usize>, kind: Kind) -> Result<String> {
        self.report_at(source, kind, Utc::now().timestamp_millis())
    }
    fn report_at(&self, source: Option<usize>, kind: Kind, now: i64) -> Result<String> {
        if self.protected {
            return Err("请先解除共享屏幕保护。".into());
        }
        if source.is_some_and(|i| i >= MAX) {
            return Err("来源无效。".into());
        }
        let mut out=format!("Larky {} · 本机诊断日志\n系统 {} / {} · 导出时间 {} · UTC\n来源 {} · 明细筛选 {}\n本次运行内的记录。汇总最多覆盖近 24 小时，投递按飞书受理计算。\n分时统计按检查所在的 UTC 小时和接收方分行，只列有记录的时段。类型筛选只影响明细。\n补入已计入消息。跳过重复指搜索重复命中，不代表重复发卡。超出回看按发现时刻累计新增时长。\n",
            env!("CARGO_PKG_VERSION"),std::env::consts::OS,std::env::consts::ARCH,stamp(now),
            source.map(|i|letter(i).to_string()).unwrap_or_else(||"全部".into()),match kind{Kind::All=>"全部",Kind::Sent=>"有投递",Kind::Error=>"异常",Kind::Gap=>"超出回看",Kind::Recovery=>"续查与补入"});
        let state = if self.vault.retryable {
            "保存失败，转发已停止"
        } else if self.vault.restore_pending {
            "读取失败，等待手动恢复"
        } else if !self.vault.error.is_empty() {
            "凭据库异常"
        } else if self.vault.enabled {
            "已保存"
        } else {
            "未保存"
        };
        writeln!(
            out,
            "本机连接 {state} · 会议模式 {}\n\n【账号和本机异常 · 最近 100 条】",
            self.meeting > now
        )
        .unwrap();
        let mut n = 0;
        for e in &self.incidents {
            if source.is_some() && e.source.is_some() && source != e.source {
                continue;
            }
            writeln!(
                out,
                "{} | {} | {} | {}",
                stamp(e.at),
                slot(e.source),
                e.phase,
                e.reason
            )
            .unwrap();
            n += 1;
        }
        if n == 0 {
            out.push_str("暂无记录\n")
        }
        for (i, r) in self.routes.iter().enumerate() {
            if source.is_some_and(|j| j != i) {
                continue;
            }
            let x = self.slots[i].as_ref();
            let summary = r.summary(now);
            if x.is_none() && r.log.is_empty() && summary.is_empty() && source.is_none() {
                continue;
            }
            writeln!(out, "\n【来源 {}】", letter(i)).unwrap();
            if let Some(x) = x {
                writeln!(out,"已确认 {} · 可续期 {} · 可接收 {} · 机器人权限 {} · 近期已测试发卡 {} · 已授权日历 {}",
                    x.confirmed,x.user.renewable(),x.trusted(),if x.scopes.is_none(){"未检查"}else if x.can_send(){"有"}else{"缺少"},x.preflight_ok(),x.calendar).unwrap();
            } else {
                out.push_str("未连接\n")
            }
            let q = r.rule;
            let state = if r.paused {
                "暂停"
            } else if !q.enabled {
                "关闭"
            } else if q.expired(now) {
                "到期"
            } else if !self.selected(i) {
                "工作账号不匹配"
            } else if q.muted(now) {
                "免打扰"
            } else {
                "开启"
            };
            writeln!(out,"方向 {} → {} · {} · 每 {} 秒 · {:?} · 私聊 {} · 复核 {} · 逐条 {} · 群聊 {} · 已选群 {} · 外部群 {} · 日历 {}",
                letter(i),if q.enabled||r.paused{slot(Some(self.target(i,q)))}else{'-'},state,q.interval,q.mode,q.dm,q.verify,q.separate,q.group,r.groups.len(),q.external,q.calendar.is_some()).unwrap();
            let s = &r.stats;
            let time = |t: Option<i64>| t.map(stamp).unwrap_or_else(|| "-".into());
            writeln!(out,"截止 {} · 最近检查 {} · 最近成功 {} · 最近异常 {} · 等待处理 {} · 连续失败 {} · 日历异常 {}",
                time(q.until),time(s.checked),time(s.last_success),time(s.last_issue),s.pending,r.failures,!s.calendar_error.is_empty()).unwrap();
            for d in summary {
                let t = d.counts;
                writeln!(out,"汇总 {} → {} | {} 至 {} | 检查 {} | 消息 {} | 补入 {} | 消息卡 {} | 日历卡 {} | 异常 {} | 超出回看 {}",
                    letter(i),slot(d.target),stamp(d.first),stamp(d.last),t.checks,t.messages,t.recovered,t.cards,t.calendar,t.warnings,t.gaps).unwrap();
            }
            let hours = r.hourly(now);
            if !hours.is_empty() {
                out.push_str("分时统计（UTC） | 接收 | 检查 | 计入 | 其中补入 | 消息卡 | 日历卡 | 过滤 | 跳过重复 | 复核受限轮次 | 异常 | 新增超出回看（秒）\n");
                for row in hours {
                    let t = row.counts;
                    let hour = row.first.div_euclid(3_600_000) * 3_600_000;
                    writeln!(
                        out,
                        "{} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {:.3}",
                        stamp(hour),
                        slot(row.target),
                        t.checks,
                        t.messages,
                        t.recovered,
                        t.cards,
                        t.calendar,
                        t.filtered,
                        t.repeated,
                        t.history_limited,
                        t.warnings,
                        t.uncovered_ms as f64 / 1000.0
                    )
                    .unwrap();
                }
            }
            out.push_str("检查明细（最近 100 条内筛选）\n");
            out.push_str(
                "时间 | 接收 | 状态 | 消息 | 消息卡 | 日历卡 | 补入 | 过滤 | 待核对 | 搜索与队列\n",
            );
            let mut n = 0;
            for e in r.log.iter().take(100) {
                if !match kind {
                    Kind::All => true,
                    Kind::Sent => e.sent > 0,
                    Kind::Error => e.warning,
                    Kind::Gap => e.uncovered.is_some(),
                    Kind::Recovery => {
                        e.recovered > 0 || e.scan.as_ref().is_some_and(monitor::Scan::has_recovery)
                    }
                } {
                    continue;
                }
                let status = if e.uncovered.is_some() {
                    "超出回看"
                } else if e.incomplete > 0 {
                    "待核对"
                } else if e.warning {
                    category(&e.message)
                } else if e.sent > 0 {
                    "飞书已受理"
                } else if e.scan.is_some() {
                    "已检查"
                } else {
                    "状态更新"
                };
                write!(
                    out,
                    "{} | {} | {} | {} | {} | {} | {} | {} | {} | {}",
                    stamp(e.at),
                    slot(e.target),
                    status,
                    e.messages,
                    e.sent.saturating_sub(e.calendar),
                    e.calendar,
                    e.recovered,
                    e.filtered,
                    e.incomplete,
                    e.scan
                        .as_ref()
                        .map(monitor::Scan::diagnostic)
                        .unwrap_or_default()
                )
                .unwrap();
                if !e.delivery.is_empty() {
                    write!(out, " | {}", e.delivery).unwrap();
                }
                if let Some([from, to]) = e.uncovered {
                    write!(out, " | 缺口 {} 至 {}", stamp(from), stamp(to)).unwrap()
                }
                out.push('\n');
                n += 1;
            }
            if n == 0 {
                out.push_str("无匹配明细\n")
            }
        }
        Ok(out)
    }
}
fn save(dir: &Path, body: &str) -> Result<String> {
    let name = format!(
        "Larky-诊断-{}-{}.txt",
        Utc::now().format("%Y%m%d-%H%M%SZ"),
        &feishu::uuid()[..8]
    );
    let path = dir.join(&name);
    let mut options = std::fs::OpenOptions::new();
    options.create_new(true).write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options
        .open(&path)
        .map_err(|_| "请检查系统下载文件夹和写入权限。")?;
    if file
        .write_all(b"\xef\xbb\xbf")
        .and_then(|_| file.write_all(body.as_bytes()))
        .and_then(|_| file.sync_all())
        .is_err()
    {
        drop(file);
        let _ = std::fs::remove_file(path);
        return Err("写入失败，请检查磁盘剩余空间。".into());
    }
    Ok(name)
}
#[tauri::command]
pub(crate) async fn export_diagnostics(
    app: tauri::AppHandle,
    runtime: State<'_, Runtime>,
    source: Option<usize>,
    kind: Kind,
) -> Result<String> {
    let dir = app
        .path()
        .download_dir()
        .map_err(|_| "找不到系统下载文件夹。")?;
    let rt = runtime.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let body = rt
            .inner
            .try_lock()
            .map_err(|_| "应用正在检查，请稍后再导出。")?
            .report(source, kind)?;
        save(&dir, &body)
    })
    .await
    .map_err(|_| "导出任务中断。")?
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hourly_export_keeps_totals_after_detail_rotation_without_mixing_targets() {
        let mut b = Bridge::default();
        let r = &mut b.routes[0];
        r.alias = "PRIVATE_ALIAS".into();
        r.destination = Some(1);
        r.stats.message = "PRIVATE_MESSAGE".into();
        r.stats.messages = 3;
        r.stats.filtered = 2;
        r.stats.recovered = 1;
        r.stats.sent = 1;
        r.record((0, 0, 0, 0, 0), 3_599_000, true, None);
        r.destination = Some(2);
        r.stats.messages += 1;
        r.stats.sent += 2;
        r.stats.calendar_sent = 1;
        r.record((3, 1, 2, 1, 0), 3_599_350, true, None);
        for i in 0..101 {
            r.record((4, 3, 2, 1, 1), 3_600_000 + 30_000 * i, true, None);
        }
        let end = 6_600_000;
        let first = "1970-01-01T00:00:00Z | B | 1 | 3 | 1 | 1 | 0 | 2 | 0 | 0 | 0 | 0.000";
        let second = "1970-01-01T00:00:00Z | C | 1 | 1 | 0 | 1 | 1 | 0 | 0 | 0 | 0 | 0.000";
        let text = b.report_at(Some(0), Kind::Sent, end).unwrap();
        assert!(text.contains(first) && text.contains(second));
        assert!(text.contains("1970-01-01T01:00:00Z | C | 101 | 0"));
        assert!(text.contains("无匹配明细") && !text.contains("PRIVATE_"));
        assert!(!b
            .report_at(Some(1), Kind::All, end)
            .unwrap()
            .contains(first));
        b.routes[0].forget_target(1);
        let text = b.report_at(Some(0), Kind::All, end).unwrap();
        assert!(!text.contains(first) && text.contains(second));
        assert!(!text.contains("PRIVATE_"));
        b.routes[0].clear_history();
        assert!(!b.report_at(None, Kind::All, end).unwrap().contains(second));
    }

    #[test]
    fn file_is_redacted_filtered_and_private() {
        let mut b = Bridge::default();
        let secret = "DO_NOT_EXPORT_321654_ou_private";
        b.vault.error = secret.into();
        b.vault.retryable = true;
        b.incident(None, "保存本机连接", "凭据库访问失败");
        b.incident(Some(1), "飞书授权", "失败（20049）。");
        for r in &mut b.routes[..2] {
            r.alias = secret.into();
            r.stats.message = format!("网络异常 {secret}");
            r.stats.calendar_error = secret.into();
            r.stats.warning = true;
            r.mark();
        }
        let text = b.report(Some(0), Kind::Error).unwrap();
        assert!(text.contains("网络异常") && text.contains("保存失败") && text.contains("来源 A"));
        assert!(!text.contains(secret) && !text.contains("来源 B") && !text.contains("20049"));
        assert!(b.report(None, Kind::All).unwrap().contains("20049"));
        assert!(!b.report(None, Kind::Sent).unwrap().contains("网络异常"));
        let dir = std::env::temp_dir().join(feishu::uuid());
        assert!(save(&dir, &text).is_err());
        std::fs::create_dir(&dir).unwrap();
        let name = save(&dir, &text).unwrap();
        let path = dir.join(&name);
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            format!("\u{feff}{text}")
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                std::fs::metadata(path).unwrap().permissions().mode() & 0o077,
                0
            );
        }
        assert_ne!(save(&dir, &text).unwrap(), name);
        std::fs::remove_dir_all(dir).unwrap();
        b.update(0, "clear", None).unwrap();
        assert!(!b.report(None, Kind::All).unwrap().contains("20049"));
        b.protected = true;
        assert!(b.report(None, Kind::All).is_err());
    }
}
