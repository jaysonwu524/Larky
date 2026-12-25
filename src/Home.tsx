import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  IconArrowRight,
  IconChevronRight,
  IconPlayerPause,
  IconPlayerPlay,
  IconCheck,
  IconAlertTriangle,
  IconCopy,
  IconDownload,
  IconFlask,
} from "@tabler/icons-react";
import type { Props, Rule } from "./Automation";
import { letter } from "./model";
import { LiveControls, can, primary, confirmForwarding, startRule, dest, Health, scanSummary, coveragePeriod } from "./Automation";
import { WorkBar } from "./Workspace";
const time = (n: number | null) =>
  n ? new Date(n).toLocaleTimeString("zh-CN", { hour12: false }) : "—";
const mode = {
  count: "仅提醒",
  preview: "消息预览",
  digest: "合并简报",
  summary: "重点摘要",
};
export function Alias({
  i,
  control,
}: {
  i: number;
  control: Props["control"];
}) {
  const original = control.panel.aliases[i];
  const [val, set] = useState(original);
  return (
    <form
      className="alias row"
      onSubmit={(e) => {
        e.preventDefault();
        void control.edit("alias", i, undefined, val);
      }}
    >
      <input
        aria-label={"账号 " + letter(i) + " 的本机别名"}
        value={val}
        placeholder="本机别名（可选）"
        maxLength={16}
        onChange={(e) => set(e.target.value)}
      />
      <button
        className="link"
        disabled={original === val.trim() || control.working}
      >
        应用别名
      </button>
      <small>名称会显示在飞书提醒卡片和菜单中。</small>
    </form>
  );
}
export function Home({
  control,
  slots,
  ask,
  go,
  choose,
  drafts,
  account,
}: Props & { drafts: Record<number, Rule>; choose: (i: number) => void; account: (i: number, purpose?: "calendar") => void }) {
  const { panel: p, working, edit } = control;
  const active = p.rules.some((r) => r.enabled);
  const paused = p.paused.some(Boolean);
  const multiple = p.rules.filter((r,i) => r.enabled || p.paused[i]).length > 1;
  const name = (k: number) => p.protected ? "账号 " + letter(k) : p.aliases[k] || "账号 " + letter(k);
  const n = slots.filter((s) => s?.confirmed).length;
  const endpoint = (k: number) => {
    const x = slots[k];
    const label = p.aliases[k] || x?.name || name(k);
    const sameName = slots.some((other, idx) => idx !== k && (p.aliases[idx] || other?.name) === label);
    return <span className="endpoint" title={x ? label + " · 尾号 " + x.suffix : label}>
      <b className={"badge " + (k === 0 ? "a" : "b")}>{letter(k)}</b>
      <span>{label}{x && sameName ? " · " + x.suffix : ""}</span>
    </span>;
  };
  return (
    <div className="desk">
      {p.overlap && (
        <div className="cross" role="status">
          <IconAlertTriangle />
          <div>
            <strong>
              A、B 日历有重叠　
              {p.overlap
                .map((s) =>
                  new Date(s * 1000).toLocaleString("zh-CN", {
                    month: "2-digit",
                    day: "2-digit",
                    hour: "2-digit",
                    minute: "2-digit",
                    hour12: false,
                  }),
                )
                .join(" – ")}
            </strong>
            <p>未来 24 小时内最早的重叠时段，可能是同一场会议。仅本机可见。</p>
          </div>
        </div>
      )}
      {multiple && <div className="row overviewHead">
        <h2 className="grow">转发方向</h2>
        {paused && (
          <button
            className="outline"
            disabled={working}
            onClick={() =>
              ask(
                "恢复已暂停的方向？",
                p.rules
                  .map((r, k) =>
                    p.paused[k]
                      ? [
                          name(k) + " → " + name(dest(k, p)),
                          r.dm || r.group ? mode[r.mode] : "",
                          r.calendar
                            ? "日历提前 " +
                              r.calendar.minutes +
                              " 分钟" +
                              (r.calendar.titles ? "（含标题摘录）" : "") +
                              (r.calendar.morning !== null ? " · 每日简报" : "")
                            : "",
                          r.dm ? "私聊" : "",
                          r.group ? "群消息" + (r.external ? "（含外部成员）" : "") : "",
                        ]
                          .filter(Boolean)
                          .join(" · ")
                      : "",
                  )
                  .filter(Boolean)
                  .join("\n") + "\n仅处理恢复后的消息。",
                "确认恢复",
                () => edit("resume"),
              )
            }
          >
            <IconPlayerPlay />
            {multiple ? "恢复全部暂停方向" : "恢复转发"}
          </button>
        )}
        {active && (
          <button
            className="outline"
            disabled={working}
            onClick={() => edit("suspend")}
          >
            <IconPlayerPause />
            {multiple ? "暂停全部转发" : "暂停转发"}
          </button>
        )}
      </div>}
      {p.rules.slice(0, slots.length).map((saved, i) => {
        const pending = !saved.enabled && !p.paused[i] && drafts[i];
        const r = pending || saved;
        const s = p.stats[i];
        const j = pending ? primary(i,r) : dest(i, p);
        const offline = slots.findIndex((x,k) => (k === i || can(i,r,k)) && (!x?.confirmed || !x.renewable));
        const configure = () => { choose(i); go(3); };
        const route = letter(i) + " → " + letter(j);
        const status =
          r.enabled && p.work != null && !can(i, r, p.work)
            ? "待切换"
            : p.paused[i]
              ? "已暂停"
              : s.warning
                ? r.enabled
                  ? "需要关注"
                  : "异常停止"
                : r.enabled
                  ? s.message.startsWith("免打扰")
                    ? "免打扰"
                    : "运行中"
                  : "未开启";
        return (
          <section className={"lane" + (r.enabled ? " liveLane" : "")} key={i}>
            <div className="row laneHead">
              <h2 className="row">
                {endpoint(i)}
                <IconArrowRight />
                {endpoint(j)}
              </h2>
              <span
                className={
                  "state " + (s.warning ? "warn" : r.enabled ? "good" : "")
                }
              >
                {pending ? "草稿待确认" : status}
              </span>
              <div className="grow" />
              {(r.enabled || p.paused[i]) && (
                <button className={p.paused[i] ? "primary" : "outline"} disabled={working} onClick={() =>
                  p.paused[i] ? ask("恢复 " + route + "？", name(i) + " → " + name(j) + "，按当前规则提醒恢复后的新消息。", "确认恢复", () => edit("resume_one", i))
                    : edit("suspend_one", i)
                }>{p.paused[i] ? <IconPlayerPlay /> : <IconPlayerPause />}{p.paused[i] ? "恢复" : "暂停"}{multiple ? " " + route : "转发"}</button>
              )}
              {r.enabled || p.paused[i] ? (
                <button className="link gray" disabled={working} onClick={() =>
                  ask("关闭 " + route + "？", "会保留当前规则。重新开启后只提醒新消息。", "确认关闭", () => edit("stop", i))
                }>关闭 {route}</button>
              ) : p.error ? (
                <button className="outline" onClick={() => go(4)}>处理保存错误</button>
              ) : pending ? (
                <button className="primary" disabled={working} onClick={configure}>
                  核对并开启 {route}
                </button>
              ) : offline >= 0 ? (
                <button className="outline" onClick={() => account(offline)}>连接账号 {letter(offline)}</button>
              ) : p.work != null ? (
                <button className="outline" disabled={working} onClick={() =>
                  ask("切回按各方向设置？", "已开启的方向会改回各自默认的接收账号。切换后可以开启 " + route + "。", "切回默认方向", () => edit("work",0,undefined,undefined,10))
                }>切回各方向设置</button>
              ) : r.calendar && !slots[i]?.calendar ? (
                <button className="outline" onClick={() => account(i, "calendar")}>授权日历</button>
              ) : (
                <button key="activate" className="primary" disabled={working}
                  onClick={() => confirmForwarding({control, slots, ask}, i, startRule(r))}>
                  <IconPlayerPlay />开启 {route}
                </button>
              )}
            </div>
            <div className="row laneScope"><p className="grow">
              {pending && "尚未生效 · "}
              {r.dm || r.group || r.calendar
                ? [
                    r.dm ? "真人私聊" : "",
                    r.group ? "群消息" + (r.external ? "（含外部成员）" : "") : "",
                    !r.enabled || (p.work != null && !can(i,r,p.work)) ? (r.dm || r.group ? mode[r.mode] : "") : "",
                    r.calendar
                      ? "日历提前 " + r.calendar.minutes + " 分钟"
                      : "",
                    r.calendar?.morning != null ? "每日简报" : "",
                    !r.enabled || (p.work != null && !can(i,r,p.work)) ? "每 " + r.interval + " 秒" : "",
                    r.verify ? "私聊复核" : "",
                    r.until && (r.enabled || p.paused[i])
                      ? new Date(r.until).toLocaleString("zh-CN", {month:"numeric",day:"numeric",hour:"2-digit",minute:"2-digit",hour12:false}) + " 自动关闭" : "",
                    r.quiet ? "已设免打扰" : "",
                  ]
                    .filter(Boolean)
                    .join(" · ")
                : "真人私聊 · 仅提醒 · 每 30 秒"}
            </p>
              <button className="link" onClick={configure}>
                {r.enabled || p.paused[i] ? "查看规则" : "修改规则"}
                <IconChevronRight />
              </button>
            </div>
            {r.enabled && <LiveControls control={control} slots={slots} ask={ask} i={i} />}
            {(p.held[i] > 0 || p.local[i] > 0) && (
              <div className="row">
                暂缓 {p.held[i]} 条 · 本机待核对 {p.local[i]} 条
                {p.local[i] > 0 && (
                  <button className="link" onClick={() => edit("dismiss", i)}>
                    已核对
                  </button>
                )}
              </div>
            )}
            {(r.enabled || s.warning || p.paused[i]) && (
              <>
                <div className="numbers">
                  {[
                    ["已计入消息", s.messages + " 条"],
                    ["机器人投递", s.sent + " 次"],
                    ["上次完整检查", time(s.last_success)],
                  ].map(([k, v]) => (
                    <div key={k}>
                      <small>{k}</small>
                      <b>{v}</b>
                    </div>
                  ))}
                </div>
                {r.calendar && (
                  <p>
                    日历检查 {time(s.calendar_checked)}　已发日历卡片{" "}
                    {s.calendar_sent} 次
                  </p>
                )}
                {(s.warning || s.gap || s.incomplete || s.expired || s.pending || s.uncovered) ? <Health stat={s} enabled={r.enabled} go={go} /> : (
                  <details className="healthDetails">
                    <summary>检查详情</summary>
                    <p>上次投递 {time(s.delivered)}　下次计划 {time(p.next[i])}</p>
                    <Health stat={s} enabled={r.enabled} go={go} />
                  </details>
                )}
              </>
            )}
          </section>
        );
      })}
      {(active || paused || p.work != null || p.meeting > Date.now()) && (
        <details className="moreControls" key={String(p.work != null || p.meeting > Date.now())} open={p.work != null || p.meeting > Date.now()}>
          <summary>工作账号、会议模式与共享屏幕保护</summary>
          <WorkBar control={control} slots={slots} />
        </details>
      )}
      <div className="row homeEnd">
        <p className="grow">
          {n < 2
            ? "先连接两个飞书账号。"
            : p.saved
              ? "已保存本机连接，重启后恢复已开启的方向。"
              : "退出即停止检查，关闭窗口后仍在后台运行。"}
        </p>
        <button className="link" onClick={() => go(n < 2 ? 0 : 6)}>
          {n < 2 ? "去连接" : "查看运行记录"}
          <IconArrowRight />
        </button>
      </div>
    </div>
  );
}
export function Activity({
  control,
  ask,
  copy,
}: Props & { copy: (s: string) => void }) {
  const { panel: p, working, edit } = control;
  const [direction, set] = useState("all"),
    [kind, filter] = useState("all");
  const [saving, setSaving] = useState(false);
  const [file, setFile] = useState("");
  const [failure, setFailure] = useState("");
  async function download() {
    if (saving || p.protected) return;
    setSaving(true);
    setFile("");
    setFailure("");
    try {
      setFile(await invoke<string>("export_diagnostics", {
        source: direction === "all" ? null : Number(direction), kind,
      }));
    } catch (e) {
      setFailure(String(e));
    } finally {
      setSaving(false);
    }
  }
  const rows = p.log
    .flatMap((logs, i) => logs.map((e) => ({ ...e, i })))
    .sort((a, b) => b.at - a.at)
    .filter(
      (e) =>
        (direction === "all" || String(e.i) === direction) &&
        (kind === "all" || (kind === "sent" ? e.sent > 0 :
          kind === "gap" ? !!e.uncovered : kind === "recovery" ? e.recovered > 0 || e.scan?.paging || !!e.scan?.continued
            || !!e.scan?.history || !!e.scan?.remaining : e.warning)),
    );
  const routeLabel = (i: number, j?: number | null) =>
    j == null ? "来源 " + letter(i) : letter(i) + " → " + letter(j);
  const name = (k: number) => p.protected ? letter(k) : p.aliases[k] || letter(k);
  const daily = p.daily.flatMap((group, i) =>
    direction === "all" || direction === String(i)
      ? group.map((d) => ({ ...d, i })) : []);
  const stamp = (at: number) => new Date(at).toLocaleString("zh-CN", {
    month: "numeric", day: "numeric", hour: "2-digit", minute: "2-digit", hour12: false,
  });
  const copyDaily = () => copy([
    "Larky · 近 24 小时汇总 · 本次运行内有记录的时段（UTC）",
    "方向 | 最早 | 最近 | 检查轮次 | 计入消息 | 其中补入 | 消息卡 | 日历卡 | 异常记录 | 超出回看范围",
    ...daily.map(d => [routeLabel(d.i,d.target), new Date(d.first).toISOString(),
      new Date(d.last).toISOString(), d.checks, d.messages, d.recovered, d.cards,
      d.calendar, d.warnings, d.gaps].join(" | ")),
  ].join("\n"));
  const report = () =>
    copy(
      [
        "Larky 0.9.11 · 本机诊断",
        "时间 | 方向 | 消息 | 投递 | 复核或重试补入 | 过滤 | 本轮详情待核对 | 搜索与队列 | 超出回看范围的时段 | 状态 | 卡片内容",
        ...rows.map((e) =>
          [
            new Date(e.at).toISOString(),
            routeLabel(e.i, e.target),
            e.messages,
            e.sent,
            e.recovered,
            e.filtered,
            e.incomplete ?? 0,
            scanSummary(e.scan) || "—",
            e.uncovered ? coveragePeriod(e.uncovered, true) : "—",
            e.uncovered ? "超出回看" : e.warning ? "异常" : e.sent ? "飞书已受理" : "状态更新",
            e.delivery || "—",
          ].join(" | "),
        ),
      ].join("\n"),
    );
  return (
    <>
      <div className="row tools">
        <select
          style={{maxWidth: 178}}
          aria-label="记录方向"
          value={direction}
          onChange={(e) => set(e.target.value)}
        >
          <option value="all">全部方向</option>
          {p.log.map(
            (l, i) =>
              (l.length > 0 || p.daily[i].length > 0) && (
                <option key={i} value={i}>
                  来源 {letter(i)}{!p.protected && p.aliases[i] ? " · " + p.aliases[i] : ""}
                </option>
              ),
          )}
        </select>
        <select
          aria-label="记录类型"
          value={kind}
          onChange={(e) => filter(e.target.value)}
        >
          <option value="all">全部记录</option>
          <option value="sent">仅有投递</option>
          <option value="error">仅看异常</option>
          <option value="recovery">续查与补入</option>
          <option value="gap">超出回看范围</option>
        </select>
        <div className="grow" />
        <button className="primary" disabled={saving || p.protected} onClick={download}>
          <IconDownload />{saving ? "正在导出…" : "导出诊断日志"}
        </button>
        <button className="outline" onClick={report} disabled={!rows.length}>
          <IconCopy />
          复制诊断
        </button>
        <button
          className="link"
          disabled={(!p.log.some((l) => l.length) && !p.incident_count && !p.daily.some(d=>d.length)) || working}
          onClick={() =>
            ask(
              "清空所有方向的记录？",
              "清空本次运行的异常、明细和近 24 小时汇总，保留已导出的文件、运行概览计数和去重状态。",
              "清空",
              () => { set("all"); filter("all"); return edit("clear"); },
            )
          }
        >
          清空记录
        </button>
      </div>
      <div className="exportHint">
        <p>导出到「下载」文件夹，包含本机状态、异常、所选来源的汇总和筛选后的明细。仅用账号字母，不含聊天内容、姓名、别名和密钥。</p>
        {!!p.incident_count && <p className="warn">本次运行记录了 {p.incident_count} 条账号或本机异常，导出后可查看原因。</p>}
        {file && <p role="status" className="good">已保存到「下载」文件夹 · {file}</p>}
        {failure && <p role="alert" className="warn">导出失败。{failure}</p>}
      </div>
      {daily.length > 0 && <section className="panel6 daily" aria-label="近 24 小时汇总">
        <div className="row">
          <h2>近 24 小时汇总</h2><div className="grow" />
          <button className="link" onClick={copyDaily}><IconCopy />复制汇总</button>
        </div>
        {daily.map(d => (
          <div className="dayLine" key={d.i + "/" + d.target}>
            <div>
              <b>{d.target == null ? "来源 " + name(d.i) : name(d.i) + " → " + name(d.target)}</b>
              <small>{stamp(d.first)}{d.last !== d.first && " 至 " + stamp(d.last)}</small>
            </div>
            <div><b>{d.messages} 条消息</b><small>含补入 {d.recovered} 条</small></div>
            <div><b>消息卡 {d.cards} 张</b><small>日历卡 {d.calendar} 张</small></div>
            <div><b>检查 {d.checks} 轮</b>
              <small className={d.warnings ? "warn" : ""}>异常 {d.warnings} 次 · 超出回看 {d.gaps} 次</small>
            </div>
          </div>
        ))}
        <small>仅统计本次运行中有记录的时段，暂停或休眠期间可能有空缺。卡片按飞书受理数统计。</small>
      </section>}
      <p>每个来源保留最近 100 条明细。记录类型仅筛选明细，复制时使用账号字母和 UTC 时间。</p>
      <details className="panel6">
        <summary>收到 3 条消息，为什么只有 2 张卡片？</summary>
        <p>先按来源筛选，查看相邻几轮的「计入」。如果共计入 3 条，同一会话的多条消息可能合并成一张卡片。投递次数还包括日历卡片。</p>
        <p>如果只计入 2 条，查看「续查与补入」。还有后续页或仍待处理时，请等下一轮。新候选需要核对详情，重复次数可能跨轮出现，补入已包含在计入条数内。</p>
        <p>仍有差异时，请核对飞书原会话、过滤规则、会议模式和免打扰。已开启近期私聊复核的方向，可在「重点与复核」只读检查最近 5 分钟。搜索从未返回的会话可能漏查。</p>
      </details>
      <div className="history">
        {!rows.length ? (
          <div className="panel6">
            {p.log.some((events) => events.length) ? (
              <>
                <h2>当前筛选没有匹配记录</h2>
                <button
                  className="link"
                  onClick={() => {
                    set("all");
                    filter("all");
                  }}
                >
                  清除筛选
                </button>
              </>
            ) : (
              <>
                <h2>本次运行还没有转发明细</h2>
                <p>
                  连接或保存失败也能导出诊断。退出应用后记录会清空，请在退出前导出。
                </p>
              </>
            )}
          </div>
        ) : (
          rows.map((e, k) => (
            <div className="evt" key={k}>
              <time dateTime={new Date(e.at).toISOString()}>{time(e.at)}</time>
              <b>{e.target == null ? "来源 " + name(e.i) : name(e.i) + " → " + name(e.target)}</b>
              <div>
                <div className={e.warning ? "warn" : ""}>{e.message}</div>
                <small>
                  计入 {e.messages} 条 · 投递 {e.sent} 次 · 复核或重试补入{" "}
                  {e.recovered} 条 · 过滤 {e.filtered} 条
                  {!!e.incomplete && <> · 详情待核对 {e.incomplete} 条</>}
                </small>
                {e.delivery && <div className="deliveryResult">{e.delivery}</div>}
                {e.scan && <div><small>{scanSummary(e.scan)}</small></div>}
                {e.uncovered && <div className="warn">请在飞书核对 {coveragePeriod(e.uncovered)} 的消息，已超出回看范围。</div>}
              </div>
              {e.warning ? (
                <IconAlertTriangle className="warn" />
              ) : (
                <IconCheck />
              )}
            </div>
          ))
        )}
      </div>
    </>
  );
}
type Check = { name: string; ok: boolean };
export function LocalCheck({ native }: { native: boolean }) {
  const [tests, set] = useState<Check[]>([]),
    [err, fail] = useState(""),
    [busy, working] = useState(false);
  async function run() {
    working(true);
    fail("");
    set([]);
    try {
      set(await invoke<Check[]>("self_check"));
    } catch {
      fail("自检未完成，请确认已使用新版桌面应用。");
    } finally {
      working(false);
    }
  }
  return (
    <section className="local">
      <div className="row">
        <IconFlask />
        <h2 className="grow">本机自检</h2>
        <button className="outline" disabled={!native || busy} onClick={run}>
          {busy ? "自检中…" : "运行自检"}
        </button>
      </div>
      <p>
        {native
          ? "用模拟数据检查过滤、重试、休眠恢复、复核、去重、摘要、日历和卡片。自检不连接飞书，不影响已开启的转发。"
          : "请在桌面应用中运行自检。"}
      </p>
      {err && <p role="alert">{err}</p>}
      {tests.length > 0 && (
        <div role="status">
          <h3>
            通过 {tests.filter((c) => c.ok).length} / {tests.length} 项
          </h3>
          {tests.map((t) => (
            <p key={t.name} className={t.ok ? "" : "warn"}>
              {t.ok ? "通过" : "未通过"}　{t.name}
            </p>
          ))}
          <small>自检结果只反映本机逻辑，无法检测平台权限或实际送达。</small>
        </div>
      )}
    </section>
  );
}
