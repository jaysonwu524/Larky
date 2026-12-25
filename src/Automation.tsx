import { useState, useEffect, useCallback, useRef } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  IconArrowRight,
  IconShieldLock,
  IconMessage2,
  IconCalendarTime,
  IconClock,
  IconPlayerPause,
  IconDeviceDesktop,
} from "@tabler/icons-react";
import type { Slots } from "./model";

type GroupFilter = "mention" | "all" | "off" | {keywords:string[]};
const filterLabel = (f:GroupFilter) => typeof f==="object" ? "含关键词（"+f.keywords.length+" 个）" : ({mention:"仅 @我",all:"全部支持的消息",off:"关闭"})[f];
const weekdays=["周一","周二","周三","周四","周五","周六","周日"];
const dayName=(mask:number)=>mask===127?"每天":mask===31?"周一至周五":mask===96?"周末":weekdays.filter((_,k)=>mask&(1<<k)).join("、");
type Mode = "count" | "preview" | "digest" | "summary";
type CalendarPlan = {
  minutes: number;
  titles: boolean;
  morning: number | null;
  tentative: boolean;
  changes?: boolean;
};
export type Rule = {
  until?: number | null;
  target?: number | null;
  also?: number;
  calendar: CalendarPlan | null;
  enabled: boolean;
  dm: boolean;
  group: boolean;
  external: boolean;
  mode: Mode;
  interval: number;
  quiet: [number, number] | null;
  days?:number;
  verify: boolean;
  separate: boolean;
};
type Scan = {
  pages: number;
  continued: number;
  queued: number;
  history: number;
  repeated: number;
  remaining: number;
  paging: boolean;
  overflow: boolean;
  history_limited: boolean;
  interrupted: boolean;
};
export function scanSummary(scan?: Scan | null) {
  if (!scan) return "";
  return [
    "搜索 " + scan.pages + " 页" + (scan.continued ? "（其中续查 " + scan.continued + " 页）" : ""),
    "新候选 " + scan.queued + " 条",
    scan.history && "历史新增候选 " + scan.history + " 条",
    scan.repeated && "跳过重复 " + scan.repeated + " 次",
    scan.remaining && "仍待处理 " + scan.remaining + " 条",
    scan.paging && "还有后续页",
    scan.overflow && "队列已满，可能漏查",
    scan.history_limited && "历史复核范围受限",
    scan.interrupted && "本轮中断",
  ].filter(Boolean).join(" · ");
}
type CoverageGap = [number, number];
export function coveragePeriod(period: CoverageGap, utc = false) {
  return period.map(t => utc ? new Date(t).toISOString() :
    new Date(t).toLocaleString("zh-CN", {hour12:false})).join(" 至 ");
}
type Stats = {
  uncovered?: CoverageGap | null;
  scan?: Scan | null;
  incomplete?: number;
  pending?: number;
  expired?: number;
  calendar_checked: number | null;
  calendar_sent: number;
  calendar_error: string;
  checked: number | null;
  last_success: number | null;
  last_issue: number | null;
  delivered: number | null;
  sent: number;
  recovered: number;
  limited: boolean;
  messages: number;
  filtered: number;
  errors: number;
  message: string;
  warning: boolean;
  gap: boolean;
};
export type Entry = {
  uncovered?: CoverageGap | null;
  scan?: Scan | null;
  incomplete?: number;
  target?: number | null;
  at: number;
  message: string;
  warning: boolean;
  messages: number;
  sent: number;
  filtered: number;
  recovered: number;
};
export type Prefs = {
  keywords: string[];
  people: string[];
  urgent_at: boolean;
};
type Daily = {
  target: number | null;
  first: number;
  last: number;
  messages: number;
  checks: number;
  cards: number;
  calendar: number;
  recovered: number;
  warnings: number;
  gaps: number;
};
type Panel = {
  work: number | null;
  meeting: number;
  protected: boolean;
  held: number[];
  local: number[];
  extras: Prefs[];
  contacts: string[][];
  trusted?: boolean[];
  awaiting_pin?: boolean[];
  preflight: boolean[];
  groups: [string,boolean][][];
  filters:GroupFilter[][];
  candidate_known: boolean[];
  candidate_external: boolean[];
  refresh?: [boolean, number | null][];
  overlap: [number, number] | null;
  aliases: string[];
  daily: Daily[][];
  log: Entry[][];
  paused: boolean[];
  next: (number | null)[];
  rules: Rule[];
  stats: Stats[];

  candidates: (string | null)[];
  saved: boolean;
  retryable?: boolean;
  incident_count?: number;
  can_restore?: boolean;
  error: string;
  autostart: boolean;
};
type Ask = (title: string, body: string, label: string, go: () => void) => void;
import { letter as id } from "./model";
export const primary = (i: number, r: Rule) => r.target ?? (i === 0 ? 1 : 0);
export const can = (i: number, r: Rule, j: number) =>
  i !== j && (primary(i, r) === j || !!((r.also || 0) & (1 << j)));
export const dest = (i: number, p: Panel) =>
  p.work != null && can(i, p.rules[i], p.work)
    ? p.work
    : primary(i, p.rules[i]);

const time = (n: number | null) =>
  n ? new Date(n).toLocaleTimeString("zh-CN", { hour12: false }) : "—";
const options: Record<Mode, [string, string]> = {
  count: ["仅提醒", "只显示来源、类型、条数"],
  preview: ["消息预览", "最新一条，最多 80 字"],
  summary: ["重点摘要", "本机提取待办和时间等重点原句"],
  digest: ["合并简报", "首条与最近两条，各 48 字"],
};
function initial(): Panel {
  return {
    aliases: Array(10).fill(""),
    work: null,
    meeting: 0,
    protected: false,
    held: Array(10).fill(0),
    local: Array(10).fill(0),
    contacts: Array.from({ length: 10 }, () => []),
    extras: Array.from({ length: 10 }, () => ({
      keywords: [],
      people: [],
      urgent_at: false,
    })),
    overlap: null,
    paused: Array(10).fill(false),
    daily: Array.from({ length: 10 }, () => []),
    log: Array.from({ length: 10 }, () => []),
    next: Array(10).fill(null),
    rules: Array.from({ length: 10 }, () => ({
      enabled: false,
      calendar: null,
      dm: true,
      interval: 30,
      quiet: null,
      verify: false,
      separate: false,
      group: false,
      external: false,
      mode: "count",
    })),
    stats: Array.from({ length: 10 }, () => ({
      checked: null,
      last_success: null,
      last_issue: null,
      calendar_checked: null,
      calendar_sent: 0,
      calendar_error: "",
      delivered: null,
      sent: 0,
      recovered: 0,
      limited: false,
      messages: 0,
      filtered: 0,
      errors: 0,
      message: "",
      warning: false,
      gap: false,
    })),
    preflight: Array(10).fill(false),
    groups: Array.from({length:10},()=>[]),
    filters:Array.from({length:10},()=>[]),
    candidate_known: Array(10).fill(false),
    candidate_external: Array(10).fill(false),

    candidates: [null, null],
    saved: false,
    autostart: false,
    error: "",
  };
}
export function usePanel(slots: Slots) {
  const [live, setLive] = useState(initial);
  const [working, setWorking] = useState(false),
    [problem, setProblem] = useState("");
  const seq = useRef(0);
  const refresh = useCallback(async () => {
    const tick = ++seq.current;
    try {
      const data = await invoke<Panel>("controls", { op: "status", index: 0 });
      if (tick === seq.current && data?.rules) setLive(data);
    } catch (e) {
      if (tick === seq.current && !String(e).includes("正在检查"))
        setProblem(String(e));
    }
  }, []);
  useEffect(() => {
    setProblem("");
    const timer = setInterval(() => void refresh(), 3000);
    return () => clearInterval(timer);
  }, [refresh]);
  useEffect(() => {
    void refresh();
  }, [slots, refresh]);
  async function edit(
    op: string,
    index = 0,
    rule?: Rule,
    alias?: string,
    value?: number,
    prefs?: Prefs,
    filter?:GroupFilter,
  ) {
    if (working) return false;
    setProblem("");
    setWorking(true);
    ++seq.current;
    try {
      const updated = await invoke<Panel>("controls", {
        op,
        index,
        rule,
        alias,
        value,
        prefs,
        filter,
      });
      ++seq.current;
      setLive(updated);
      return true;
    } catch (e) {
      setProblem(String(e));
      await refresh();
      return false;
    } finally {
      setWorking(false);
    }
  }
  return {
    refresh,
    panel: live,
    working,
    problem,
    edit,
  };
}
export type Props = {
  control: ReturnType<typeof usePanel>;

  ask: Ask;
  slots: Slots;
  go: (page: number) => void;
};
export function BotStatus({ x, k, passed, check }: {
  x: NonNullable<Slots[number]>; k: number; passed: boolean; check: (k: number) => void;
}) {
  const missing = x.scopes && !x.scopes.includes("im:message:send_as_bot");
  return <div className="botChecklist">
    <b>接收账号 {id(k)} · {passed ? "机器人预检通过" : missing ? "缺少发送权限" : x.pending ? "验证卡已受理" : x.verified ? "待检查机器人" : "验证时一并检查机器人"}</b>
    {passed ? <span>飞书已受理卡片。15 分钟内可开启新规则，运行中的规则不受此时限影响。</span> :
      <>
        <span className={missing ? "warn" : ""}>{missing ? "开通 im:message:send_as_bot 并发布新版本后再试。" :
          x.pending ? "输入验证码即可完成预检。" : "请启用机器人、发布应用，并将本人加入可用范围。"}</span>
        {x.verified && <button className="link" onClick={()=>check(k)}>预检机器人 {id(k)} · 无需验证码</button>}
      </>}
  </div>;
}
export function Health({ stat:s, enabled, go }: {stat: Stats; enabled: boolean; go: Props["go"]}) {
  const hint = !s.warning ? "" : !enabled
    ? "请先核对接收端与运行记录，再处理异常。"
    : s.calendar_error ? "请核对来源账号的日历授权。"
    : s.incomplete || s.limited ? "当前数据可能不全，请以飞书原会话为准。"
    : "请按下次计划查看结果。";
  return <div className="health" role="status">
    <p className={s.warning ? "warn" : ""}>{s.message} {hint}</p>
    {s.scan && (s.warning || s.scan.continued > 0) && <small>{scanSummary(s.scan)}</small>}
    {!!s.pending && !s.scan && <small>还需核对 {s.pending} 条，最长回看 15 分钟。</small>}
    {!!s.expired && <small className="warn">已有 {s.expired} 条超时，请核对飞书会话。</small>}
    {!!s.incomplete && <small>本轮有 {s.incomplete} 条详情待核对，尚未计入消息。</small>}
    {s.uncovered ? <small className="warn">最近一次超出 15 分钟回看范围。请到飞书核对 {coveragePeriod(s.uncovered)} 的消息。</small>
      : s.gap && <small className="warn">曾有检查未覆盖，请对照飞书原会话核查。</small>}
    {s.recovered > 0 && <small>复核或重试补入 {s.recovered} 条消息</small>}
    {s.last_issue && <small>最近异常 {time(s.last_issue)}{!s.warning && s.last_success && s.last_success >= s.last_issue ? " · 后续检查已恢复" : ""}</small>}
    {(s.warning || s.gap) && <div className="row">
      <button className="link" onClick={()=>go(6)}>查看运行记录</button>
      {(!enabled || s.calendar_error) && <button className="link" onClick={()=>go(0)}>检查账号</button>}
    </div>}
  </div>;
}
export function Settings({ control, ask, slots, go, restored }: Props & { restored: () => Promise<void> }) {
  const { panel: p, edit, working } = control;
  const saved = p.saved || !!p.error;
  const canSave = slots.some(Boolean) && slots.every(x => !x || (x.confirmed && x.renewable));
  return (
    <div className="prefs">
      <section className="row">
        <IconShieldLock />
        <div className="grow">
          <h2>记住本机账号</h2>
          <p>
            账号确认后会自动记忆。应用密钥、续期凭据、核验状态和规则写入系统钥匙串或凭据管理器，重启后无需重新配置。
          </p>
          {p.retryable && <p className="warn">本次保存未完成，转发已停止。请保持应用打开，检查系统授权后重试。保存成功后需手动开启提醒。</p>}
          {p.error && <button className="link" onClick={()=>go(6)}>前往运行记录导出诊断日志</button>}
          {p.error && !p.retryable && <p className="warn">请先检查系统凭据库权限。移除本机记忆会删除已存的连接和规则。</p>}
          {!saved && (
            <p>未保存时退出需重连。确认新账号或手动保存会记住当前全部已确认连接。</p>
          )}
        </div>
        {p.can_restore && <button className="primary" disabled={working}
          onClick={()=>ask("恢复已保存的账号？","系统可能逐项请求访问钥匙串。恢复成功后，原来启用且仍有效的规则会继续运行。","恢复连接",async()=>{
            if(await edit("restore_saved")) await restored();
          })}>手动恢复连接</button>}
        {p.retryable && <button className="primary" disabled={working || !canSave}
          onClick={()=>edit("save")}>重试保存</button>}
        {saved ? (
          <button className="outline" disabled={working} onClick={() =>
            ask("移除保存的连接？",
              "删除系统凭据库中的飞书连接和规则。本次运行继续生效，退出后需重新连接。模型密钥在 AI 助手中单独移除。",
              "移除", () => edit("forget"))}>移除本机记忆</button>
        ) : (
          <button className="outline" disabled={working || !canSave}
            onClick={()=>edit("save")}>保存本机连接</button>
        )}
      </section>
      <section className="row">
        <IconDeviceDesktop />
        <div className="grow">
          <h2>登录系统时启动</h2>
          <p>
            先把应用安装到固定位置。若已保存且启用了规则，登录后会在后台开始检查。否则打开主窗口。
          </p>
        </div>
        <button
          className="outline"
          disabled={working}
          onClick={() =>
            ask(
              p.autostart ? "关闭登录启动？" : "开启登录启动？",
              "修改当前系统用户的登录启动项。已开启的规则只有在保存连接后才能随启动恢复。",
              p.autostart ? "关闭登录启动" : "开启登录启动",
              () => edit(p.autostart ? "startup_off" : "startup_on"),
            )
          }
        >
          {p.autostart ? "关闭登录启动" : "开启登录启动"}
        </button>
      </section>
      <section className="row">
        <IconClock />
        <div>
          <h2>关闭窗口后继续运行</h2>
          <p>
            点击 Mac 菜单栏或 Windows
            托盘的双鸽图标，按方向暂停、恢复，调整检查间隔、消息合并和日历提前时间。选择「退出
            Lark Bridge」才会停止后台检查。
          </p>
          <p>
            按新消息时间检查，不同步已读或免打扰状态。每次唤醒最多回看 15
            分钟，重启或重新开启不会补发之前的消息。
          </p>
        </div>
      </section>
    </div>
  );
}
function RoomFilter({saved, suffix, disabled, save}:{
  saved:GroupFilter; suffix:string; disabled:boolean; save:(filter:GroupFilter)=>void;
}) {
  const [mode,setMode]=useState(typeof saved==="object"?"keywords":saved);
  const [input,setInput]=useState(typeof saved==="object"?saved.keywords.join("，"):"");
  const words=Array.from(new Set(input.split(/[,，、]/).map(v=>v.trim()).filter(Boolean)));
  const choice:GroupFilter=mode==="keywords"?{keywords:words}:mode as GroupFilter;
  const invalid=mode==="keywords" && (!words.length || words.length>6 || words.some(v=>Array.from(v).length>20));
  const changed=JSON.stringify(saved)!==JSON.stringify(choice);
  if(disabled)return <small>{filterLabel(saved)}</small>;
  return <div className="filterRow">
    <select aria-label={"群筛选 "+suffix} value={mode} onChange={e=>setMode(e.target.value)}>
      <option value="mention">仅 @我</option><option value="keywords">含关键词</option>
      <option value="all">全部支持的消息</option><option value="off">关闭此群</option>
    </select>
    {mode==="keywords" && <input aria-label={"群关键词 "+suffix} placeholder="例如 评审，发版" value={input} onChange={e=>setInput(e.target.value)} />}
    {changed && <button className="outline" disabled={invalid} onClick={()=>save(choice)}>保存筛选</button>}
    {invalid && <small className="warn">请输入 1–6 个关键词，用逗号分隔，每个最多 20 字。</small>}
    {changed && <small>当前仍为{filterLabel(saved)}，请先保存筛选。</small>}
  </div>
}
export function Automation({
  control,
  ask,
  slots,
  go,
  i,
  select,
  account,
  suggestion,
  preflight,
  testGroup,
  drafts,
}: Props & {
  preflight: (index: number) => void;
  drafts: Record<number, Rule>;
  testGroup: (external: boolean) => void;
  suggestion: number | null;
  i: number;
  select: (index: number) => void;
  account: (index: number, purpose?: "calendar" | "verify") => void;
}) {
  const { panel: p, working, edit } = control;
  const current = p.rules[i],
    rooms = p.groups[i],
    pending = p.candidates[i],
    stat = p.stats[i];
  const seed = (): Rule => {
    if (!current.enabled && !p.paused[i] && drafts[i] && (suggestion == null || primary(i,drafts[i]) === suggestion)) return drafts[i];
    const existing = current.dm || current.group || current.calendar;
    if (
      suggestion != null &&
      !current.enabled &&
      !p.paused[i] &&
      slots[suggestion]?.verified &&
      suggestion !== i
    )
      return {
        ...current,
        dm: existing ? current.dm : true,
        target: suggestion,
        also: 0,
      };
    return existing ? current : { ...current, dm: true };
  };
  const [draft, updateDraft] = useState<Rule>(seed);
  function setDraft(next: Rule) {
    drafts[i] = next;
    updateDraft(next);
  }
  const paused = p.paused[i];
  const active = current.enabled || paused;
  useEffect(() => {
    if (active) delete drafts[i];
    updateDraft(seed());
  }, [
    i,
    suggestion,
    current.target,
    current.also,
    current.dm,
    current.group,
    current.external,
    current.mode,
    current.enabled,
    JSON.stringify(current.calendar),
    current.interval,
    current.verify,
    current.separate,
    current.quiet?.join(),
    current.days,
    JSON.stringify(rooms),
  ]);
  const r = active ? current : draft;
  const j = active ? dest(i, p) : primary(i, r),
    to = slots[j];
  const cal = r.calendar;
  const chat = r.dm || r.group;
  const [tab, showCard] = useState("chat");
  const patchCal = (fields: Partial<CalendarPlan>) => {
    if (cal) setDraft({ ...r, calendar: { ...cal, ...fields } });
  };
  const connected = [slots[i], to].every((s) => s?.confirmed && s.renewable);
  const missingCheck = slots.findIndex((x,k) => can(i,r,k) && x?.verified && x.renewable && !p.preflight[k]);
  const reason =
    p.work != null && !active
      ? "请在运行概览切回按各方向设置，再启用新规则"
      : !connected
        ? "请先连接并确认两个可续期的账号"
        : !to?.verified
          ? "请先验证接收账号 " + id(j)
          : !active && missingCheck >= 0
            ? "启用新规则前，请检查接收账号 " + id(missingCheck) + " 的机器人。"
          : cal && !slots[i]?.calendar
            ? "请先为来源账号 " + id(i) + " 授权只读日历"
            : "";
  const invalidExtra = slots.findIndex(
    (x, k) => k !== j && can(i, r, k) && (!x?.verified || !x?.renewable),
  );
  const filters=rooms.map((_,k)=>p.filters[i]?.[k]??"mention");
  const broad=r.group && filters.some(f=>f==="all"||typeof f==="object");
  const days=r.days??127;
  const invalidScope =
    !chat && !cal
      ? "至少选择一种提醒，例如真人私聊（含跨企业）。"
      : r.group && (!filters.some(f=>f!=="off") || (r.external && !rooms.some(([,outside],k)=>outside && filters[k]!=="off")))
        ? "请先按所选范围测试并确认群聊。"
        : r.quiet && !days ? "请至少选择一天免打扰。"
        : r.quiet && r.quiet[0] === r.quiet[1]
          ? "请在检查与提醒偏好中设置不同的开始和结束时间。"
          : invalidExtra >= 0
            ? "请验证额外接收账号 " + id(invalidExtra) + "，或取消勾选。"
            : "";
  const scope = [
    r.dm ? "真人私聊" : "",
    cal ? "主日历" : "",
    r.group
      ? "群消息 · " + rooms.flatMap(([suffix,outside],k)=>filters[k]==="off"?[]:[suffix+(outside && r.external ? "（含外部成员）" : "（仅内部）")+filterLabel(filters[k])]).join("、")
      : "",
  ]
    .filter(Boolean)
    .join("、");
  const mode = options[r.mode];
  const clock = (m: number) =>
    String(Math.floor(m / 60)).padStart(2, "0") +
    ":" +
    String(m % 60).padStart(2, "0");
  const when = r.quiet ? dayName(days)+" "+clock(r.quiet[0])+" – "+(r.quiet[0]>r.quiet[1]?"次日 ":"")+clock(r.quiet[1]) : "";
  const example =
    "Lark Bridge · 账号 " +
    id(i) +
    (r.separate ? "\n1 条新" : "\n2 条新") +
    (r.dm ? "私聊" : broad ? "群消息" : "群内 @我") +
    (r.mode === "count"
      ? ""
      : r.mode === "preview"
        ? "\n请在午前确认。"
        : r.mode === "summary"
          ? "\n重点摘录\n• 请在午前确认。"
          : r.separate
            ? "\n1 · 请在午前确认。"
            : "\n1 · 评审改到周五 15:00。\n2 · 请在午前确认。");
  function enable() {
    ask(
      "开启 " + id(i) + " → " + id(j) + "？",
      [
        "来源　" + (p.aliases[i] || "账号 " + id(i)) + " · " + slots[i]?.suffix,
        "接收人　" + (p.aliases[j] || to?.name) + " · " + to?.suffix + "（账号 " + id(j) + "）",
        ...slots.flatMap((x, k) =>
          k !== j && can(i, r, k)
            ? [
                "切换时也允许发送相同范围至 " +
                  id(k) +
                  " · " +
                  x?.name +
                  " · " +
                  x?.suffix,
              ]
            : [],
        ),
        "范围　" + scope,
        broad ? "将搜索普通群消息，仅核对已选群的详情。关键词只匹配文字，全部模式也包含未 @你的消息。" : "",
        "每 " +
          r.interval +
          " 秒检查" +
          (chat ? (r.separate ? "，逐条提醒" : "，按会话合并") : "") +
          (when ? "，免打扰 " + when : ""),
        cal
          ? [
              "日历提前 " + cal.minutes + " 分钟，发送时间与同一日历冲突提示",
              cal.titles ? "包含非私密日程标题摘录" : "不发送标题",
              "可在共同空档页本机比对忙碌时间",
              cal.changes ? "已提醒日程变更时发送时间更正" : "不发送更正",
              cal.tentative ? "含待确认日程" : "仅已确认日程",
              cal.morning !== null
                ? "每日 " + clock(cal.morning) + " 发送日程简报"
                : "",
            ]
              .filter(Boolean)
              .join(" · ")
          : "",
        !chat
          ? ""
          : r.verify
            ? "额外读取最近 5 分钟内最多 3 个已识别的私聊，复核遗漏。"
            : "仅使用常规搜索。",
        chat ? mode[0] + "　" + mode[1] : "",
        r.external
          ? "只有上方标明含外部成员的群会处理外部消息。请自行确认双方企业允许跨企业提醒。"
          : "",
        !chat
          ? "只发送日历卡片。"
          : r.mode === "count"
            ? "该账号的机器人将持续私发新消息计数，不含正文。"
            : "将持续跨账号发送原文摘录。自动遮盖可能遗漏敏感信息，请确认两边均允许传递这些内容。",
        "关闭窗口后仍在后台检查，可从菜单栏或托盘退出。",
        p.saved
          ? "已保存连接，重启后自动恢复此方向。"
          : "只在本次运行期间生效。",
      ]
        .filter(Boolean)
        .join("\n"),
      "确认开启",
      async () => { if (await edit("enable", i, { ...r, enabled: true })) { delete drafts[i]; } },
    );
  }
  return (
    <>
      <h2 className="stepLabel">
        选择转发方向 <small>箭头左侧是消息来源，右侧是接收提醒的账号</small>
      </h2>
      <div className="reliabilityHint" role="note">
        <strong>提醒时效说明</strong>
        <span>每 {r.interval} 秒检查一次。飞书索引延迟、网络中断或电脑睡眠可能导致延迟或漏报，适合作为提醒，不等同于消息同步。</span>
      </div>
      <div className="directions routes">
        {p.rules.slice(0, slots.length).map((v, k) => (
          <button key={k} aria-pressed={k === i} onClick={() => select(k)}>
            <span className="row">
              <span className={"badge " + (k ? "b" : "a")}>{id(k)}</span>
              <IconArrowRight />
              <span
                className={
                  "badge " +
                  ((k === i && !active ? j : dest(k, p)) === 0 ? "a" : "b")
                }
              >
                {id(k === i && !active ? j : dest(k, p))}
              </span>
            </span>
            <span className={v.enabled ? "running" : ""}>
              {p.aliases[k] && p.aliases[k] + " · "}
              {v.enabled
                ? p.work != null && !can(k, v, p.work)
                  ? "待切换"
                  : "运行中"
                : p.paused[k]
                  ? "已暂停"
                  : "未开启"}
            </span>
          </button>
        ))}
      </div>
      {slots.length > 2 && !active && (
        <div className="panel6 dest">
          <label>
            默认接收账号
            <select
              aria-label="默认接收账号"
              value={j}
              onChange={(e) =>
                setDraft({ ...draft, target: Number(e.target.value), also: 0 })
              }
            >
              {slots.map(
                (x, k) =>
                  k !== i && (
                    <option key={k} value={k}>
                      {id(k)} · {p.aliases[k] || x?.name || "未连接"}
                    </option>
                  ),
              )}
            </select>
          </label>
          {slots.length > 2 && (
            <div className="chooser">
              <small>切换工作账号时也允许发给</small>
              {slots.map(
                (x, k) =>
                  k !== j &&
                  k !== i && (
                    <label key={k}>
                      <input
                        type="checkbox"
                        disabled={!x?.verified && !can(i, r, k)}
                        checked={can(i, r, k)}
                        onChange={() =>
                          setDraft({
                            ...draft,
                            also: (draft.also || 0) ^ (1 << k),
                          })
                        }
                      />
                      {id(k)} · {p.aliases[k] || x?.name || "未连接"}
                      {!x?.verified && "（待验证）"}
                    </label>
                  ),
              )}
            </div>
          )}
          {slots.length > 2 && (
            <small className="destNote">
              额外接收方仅在切换工作账号后使用，每次只发给一个账号。更改默认接收方会清空额外选择。
            </small>
          )}
        </div>
      )}
      {active && (
        <p className="lockedNote">
          本方向{paused ? "已暂停" : "已开启"}
          ，下方显示当前规则。需更改范围时，请先在底部关闭此方向。
        </p>
      )}
      {!active && <div className="presets">
        <strong>快速设置</strong>
        {["仅私聊", "私聊和日历", "外部群提醒", "恢复推荐设置"].map((label,k) =>
          <button key={label} disabled={working} onClick={()=>{
            setDraft({ ...r, dm:k!==2, group:k===2, external:k===2, mode:"count",
              calendar:k===1 ? { minutes:10, titles:false, morning:null, tentative:false } : null,
              days:k===3?127:r.days,verify:false, separate:false, interval:k===3 ? 30 : r.interval, quiet:k===3 ? null : r.quiet });
            showCard(k===1 ? "event" : "chat");
          }}>{label}</button>)}
        <small>仅修改草稿，默认不发正文。确认开启后生效。</small>
      </div>}
      <div className="routegrid">
        <section>
          <h2>从账号 {id(i)} 接收</h2>
          <p>
            {slots[i]?.confirmed
              ? slots[i]?.name + " · " + slots[i]?.suffix
              : "尚未绑定"}
          </p>
          {!active && slots.map((x,k) => can(i,r,k) && x?.confirmed &&
            <BotStatus key={k} k={k} x={x} passed={p.preflight[k]} check={preflight} />)}
          <label className="source">
            <input
              type="checkbox"
              checked={r.dm}
              disabled={active || working}
              onChange={(e) =>
                setDraft({
                  ...r,
                  dm: e.target.checked,
                  verify: e.target.checked && r.verify,
                })
              }
            />
            真人私聊（含跨企业）
          </label>
          <label className="source">
            <input
              type="checkbox"
              checked={r.group}
              disabled={active || working}
              onChange={(e) =>
                setDraft({
                  ...r,
                  group: e.target.checked,
                  external: e.target.checked && r.external,
                })
              }
            />
            群消息（默认仅 @我）
          </label>
          {r.group && (
            <label className="source nestedOption">
              <input
                type="checkbox"
                checked={r.external}
                disabled={active || working}
                onChange={(e) => setDraft({ ...r, external: e.target.checked })}
              />
              包含外部群和外部成员
            </label>
          )}
          {r.group && r.external && (
            <small className="warn">
              仅对通过外部范围确认的群生效，普通消息按各群筛选处理。测试时勾选「包含外部群 / 外部成员」。
            </small>
          )}
          {(r.group || pending || rooms.length>0) && <div className="room groupList">
            <strong>已确认 {rooms.length} / 20 个群</strong>
            {rooms.map(([suffix,outside],index)=>
              <div className="groupItem" key={index+suffix}>
              <div className="row">
                <span className="grow">群 {index+1} · 尾号 {suffix}</span>
                <small>{outside ? (r.external ? "已确认外部范围" : "外部范围已关") : "仅限内部"}</small>
                {!active && <button className="link" disabled={working} onClick={()=>ask(
                  "移除群 "+(index+1)+"（尾号 "+suffix+"）？","再次添加时需要重新测试，其他群仍会保留。","确认移除",
                  ()=>edit("remove_room",i,undefined,suffix,index))}>移除群</button>}
              </div>
              {r.group && <RoomFilter key={JSON.stringify(filters[index])} saved={filters[index]} suffix={suffix} disabled={active||working}
                save={f=>edit("filter_room",i,undefined,suffix,index,undefined,f)} />}
              </div>)}
            {r.group && <small>关键词命中任一项就提醒，忽略英文大小写。全部模式包含普通文字和支持的附件。选择这两种模式时会搜索普通群消息，仅核对已选群详情。</small>}
            {!active && pending && !p.candidate_known[i] && (
              <button className="link" disabled={working} onClick={()=>ask(
                p.candidate_external[i] ? "确认外部群和成员范围？" : "确认内部群范围？",
                "本次测试匹配群尾号 "+pending+"。已添加的同一群会更新范围，其他群保持原设置。"+
                (p.candidate_external[i] ? "按所选筛选方式处理外部群和外部成员消息。请核对双方企业策略。" : "仅处理内部群中同企业成员的消息。"),
                "确认群",()=>edit(p.candidate_external[i]?"approve_external_room":"approve_room",i))}>
                确认群 {pending}
              </button>)}
            {!active && <div className="row">
              <button className="link" onClick={()=>testGroup(r.external)}>{rooms.length || pending ? "重新测试" : "去测试"}</button>
              {rooms.length>0 && rooms.length<20 && <button className="link" onClick={()=>testGroup(r.external)}>添加其他群</button>}
            </div>}
            {!active && <small>每个群单独生成短语并核对群尾号。外部范围只对通过外部测试的群生效。</small>}
          </div>}
          <label className="source calendarCheck">
            <input
              type="checkbox"
              disabled={active || working}
              checked={!!cal}
              onChange={(e) => {
                const on = e.target.checked;
                setDraft({
                  ...r,
                  calendar: on
                    ? {
                        minutes: 10,
                        titles: false,
                        morning: null,
                        tentative: false,
                      }
                    : null,
                });
                showCard(on ? "event" : "chat");
              }}
            />
            日历提醒
          </label>
          {!cal && (
            <small className="calHint">会前提醒、日程变更和每日简报</small>
          )}
          {cal && (
            <fieldset className="calOptions" disabled={active || working}>
              <label className="calTime">
                提前提醒
                <select
                  value={cal.minutes}
                  onChange={(e) =>
                    patchCal({ minutes: Number(e.target.value) })
                  }
                >
                  {[5, 10, 15, 30, 60].map((n) => (
                    <option key={n} value={n}>
                      {n} 分钟
                    </option>
                  ))}
                </select>
              </label>
              <label className="source">
                <input
                  type="checkbox"
                  checked={cal.tentative}
                  onChange={(e) => patchCal({ tentative: e.target.checked })}
                />
                包含待确认日程
              </label>
              <label className="source">
                <input
                  type="checkbox"
                  checked={cal.titles}
                  onChange={(e) => patchCal({ titles: e.target.checked })}
                />
                附上日程标题摘录
              </label>
              <label className="source">
                <input
                  type="checkbox"
                  checked={!!cal.changes}
                  onChange={(e) => patchCal({ changes: e.target.checked })}
                />
                已提醒的日程改期或取消时更正
              </label>
              <div className="calTime">
                <label className="source">
                  <input
                    type="checkbox"
                    checked={cal.morning !== null}
                    onChange={(e) => {
                      patchCal({ morning: e.target.checked ? 510 : null });
                      showCard(e.target.checked ? "daily" : "event");
                    }}
                  />
                  每日简报
                </label>
                {cal.morning !== null && (
                  <input
                    aria-label="每日简报时间"
                    type="time"
                    value={clock(cal.morning)}
                    onChange={(e) => {
                      const [h, m] = e.target.value.split(":").map(Number);
                      if (Number.isFinite(m)) patchCal({ morning: h * 60 + m });
                    }}
                  />
                )}
              </div>
              <small>
                仅主日历，使用本机时间。全天日程仅计入简报。
                {cal.titles ? "私密日程仍隐藏标题。" : "不发送日程标题。"}
              </small>
              {cal.morning !== null &&
                r.quiet &&
                (r.quiet[0] < r.quiet[1]
                  ? cal.morning >= r.quiet[0] && cal.morning < r.quiet[1]
                  : cal.morning >= r.quiet[0] || cal.morning < r.quiet[1]) && (
                  <p className="warn">简报与免打扰重合的日期会跳过推送。</p>
                )}
            </fieldset>
          )}
          {chat && (
            <>
              <label className="formatChoice">
                消息提醒内容
                <select
                  value={r.mode}
                  disabled={active || working}
                  onChange={(e) =>
                    setDraft({ ...r, mode: e.target.value as Mode })
                  }
                >
                  {(Object.keys(options) as Mode[]).map((k) => (
                    <option key={k} value={k}>
                      {options[k][0]}
                    </option>
                  ))}
                </select>
              </label>
              <small>{mode[1]}</small>
            </>
          )}
        </section>
        <section className="preview">
          <h2>发给{p.aliases[j] && !p.protected ? p.aliases[j] : "账号 " + id(j)}</h2>
          <p>
            {to?.confirmed ? (p.protected ? "身份已连接" : to.name + " · " + to.suffix) : "尚未绑定"}　·　
            {to?.verified ? "接收已验证" : "待验证"}
          </p>
          <CardPreview
            broad={broad}
            group={r.group}
            tab={tab}
            show={showCard}
            chat={chat}
            cal={cal}
            i={i}
            alias={p.aliases[i]}
            example={example}
            dm={r.dm}
            count={r.mode === "count"}
          />
          {chat && (
            <small>
              {r.mode === "count"
                ? "消息只发来源、类型和条数。"
                : "将跨账号发送摘录，自动遮盖可能遗漏敏感信息。"}
            </small>
          )}
          {cal && (
            <small className="calPrivacy">
              日历仅发送时间{cal.titles ? "及非私密标题摘录" : ""}
              和冲突提示，不含地点、参会人或入会链接。
            </small>
          )}
          {(active || stat.checked || stat.calendar_checked) && (
            <div className="telemetry">
              <div>
                完整检查 <b>{time(stat.last_success)}</b>
              </div>
              <div>
                上次投递 <b>{time(stat.delivered)}</b>
              </div>
              <div>
                已计入消息 <b>{stat.messages} 条</b>
              </div>
              <div>
                机器人投递 <b>{stat.sent} 次</b>
              </div>
              {cal && (
                <>
                  <div>
                    其中日历卡片 <b>{stat.calendar_sent} 次</b>
                  </div>
                  <div>
                    日历上次检查 <b>{time(stat.calendar_checked)}</b>
                  </div>
                </>
              )}
            </div>
          )}
          {(active || stat.checked) && (
            <small className="deliveryNote">“机器人投递”表示飞书接口已受理卡片，不保证客户端一定弹窗。</small>
          )}
          {(stat.filtered > 0 || stat.errors > 0) && (
            <small>
              本次运行已过滤 {stat.filtered} 条候选，检查异常 {stat.errors} 次
            </small>
          )}
          {stat.message && <Health stat={stat} enabled={current.enabled} go={go} />}
        </section>
      </div>
      <details className="moreRules">
        <summary>
          检查与提醒偏好{" "}
          <span>
            每 {r.interval} 秒 · {r.separate ? "逐条提醒" : "按会话合并"}
            {when ? " · 免打扰 " + when : ""}
            {r.verify ? " · 私聊复核" : ""}
          </span>
        </summary>
        <fieldset disabled={active || working}>
          <div className="row timing">
            <label>
              检查间隔
              <select
                value={r.interval}
                onChange={(e) =>
                  setDraft({ ...r, interval: Number(e.target.value) })
                }
              >
                {[15, 30, 60, 120].map((n) => (
                  <option key={n} value={n}>
                    {n} 秒
                  </option>
                ))}
              </select>
            </label>
            <label>
              发送方式
              <select
                value={r.separate ? "each" : "merge"}
                onChange={(e) =>
                  setDraft({ ...r, separate: e.target.value === "each" })
                }
              >
                <option value="merge">按会话合并</option>
                <option value="each">逐条提醒</option>
              </select>
            </label>
          </div>
          <small>
            间隔越短，检查越频繁。按会话合并时，同一轮同一会话的多条消息只发一张卡片。
          </small>
          <label className="source">
            <input
              type="checkbox"
              checked={r.verify}
              disabled={!r.dm || active}
              onChange={(e) => setDraft({ ...r, verify: e.target.checked })}
            />
            复核近期私聊
          </label>
          <small>
            {!r.dm && "先勾选真人私聊（含跨企业）。"}额外读取最近 5 分钟内最多 3
            个已识别的私聊。只处理本次开启后的消息。
          </small>
          <label className="source">
            <input
              type="checkbox"
              checked={!!r.quiet}
              onChange={(e) =>
                setDraft({ ...r, days:days||127, quiet: e.target.checked ? [1320, 480] : null })
              }
            />
            免打扰
          </label>
          {r.quiet && (
            <>
              <div className="quietDays">
                <div className="row">{[127,31,96].map(mask=><button type="button" key={mask} aria-pressed={days===mask} onClick={()=>setDraft({...r,days:mask})}>{dayName(mask)}</button>)}</div>
                <div className="row">{weekdays.map((day,k)=><button type="button" key={day} aria-pressed={!!(days&(1<<k))} onClick={()=>setDraft({...r,days:days^(1<<k)})}>{day}</button>)}</div>
                <small>按本机时间计算，跨午夜时以开始日为准。</small>
              </div>
              <div className="row timing">
                {r.quiet.map((v, k) => (
                  <label key={k}>
                    {k ? "结束" : "开始"}
                    <input
                      type="time"
                      required
                      value={clock(v)}
                      onChange={(e) => {
                        const parts = e.target.value.split(":").map(Number);
                        if (parts.length !== 2 || !r.quiet) return;
                        const q: [number, number] = [...r.quiet];
                        q[k] = parts[0] * 60 + parts[1];
                        setDraft({ ...r, quiet: q });
                      }}
                    />
                  </label>
                ))}
              </div>
              <small>
                {r.quiet[0] === r.quiet[1]
                  ? "开始和结束不能相同。"
                  : "按本机时间，期间不投递，跳过该时段的消息。"}
              </small>
            </>
          )}
        </fieldset>
      </details>
      <div className="next row rule-actions">
        <p className="grow">
          {active
            ? paused
              ? "已暂停，关闭此方向后可修改。"
              : "关闭后可编辑。已提交给飞书的提醒无法撤回。"
            : reason || invalidScope || "从开启时开始检查，不补发历史消息。"}
        </p>
        {active ? (
          <button
            className="outline"
            disabled={working}
            onClick={() =>
              ask(
                "关闭 " + id(i) + " → " + id(j) + "？",
                "此方向将停止检查。修改规则后需要手动重新开启，关闭期间的消息不会补发。若只想暂时停止，可在运行概览暂停。",
                "确认关闭",
                () => edit("stop", i),
              )
            }
          >
            <IconPlayerPause />
            关闭此方向
          </button>
        ) : reason && missingCheck >= 0 && connected && to?.verified && p.work == null ? (
          <button className="outline" disabled={working} onClick={()=>preflight(missingCheck)}>预检机器人 {id(missingCheck)}</button>
        ) : reason ? (
          <button
            className="outline"
            onClick={() =>
              p.work != null
                ? go(5)
                : account(
                    !slots[i]?.confirmed || !slots[i]?.renewable
                      ? i
                      : !to?.confirmed || !to.verified || !to.renewable
                        ? j
                        : i,
                    !connected
                      ? undefined
                      : !to?.verified
                        ? "verify"
                        : "calendar",
                  )
            }
          >
            {p.work != null
              ? "切换工作账号"
              : !connected
                ? "管理账号"
                : !to?.verified
                  ? "去验证账号 " + id(j)
                  : "去授权日历"}
          </button>
        ) : (
          <button
            className="primary"
            disabled={!!invalidScope || working}
            onClick={enable}
          >
            开启 {id(i)} → {id(j)}
          </button>
        )}
      </div>
    </>
  );
}

function CardPreview({
  broad, group,
  tab,
  show,
  chat,
  cal,
  i,
  alias,
  example,
  dm,
  count,
}: {
  broad:boolean;
  group:boolean;
  tab: string;
  show: (s: string) => void;
  chat: boolean;
  cal: CalendarPlan | null;
  i: number;
  alias: string;
  example: string;
  dm: boolean;
  count: boolean;
}) {
  const tabs = [
    ...(chat && dm ? [["chat", "私聊"]] : []),
    ...(group ? [["group", "群消息"]] : []),
    ...(cal ? [["event", "日程"]] : []),
    ...(cal && cal.morning !== null ? [["daily", "简报"]] : []),
  ];
  const selected = tabs.find((t) => t[0] === tab)?.[0] || tabs[0]?.[0];
  if (!selected) return <p className="bubble">请选择消息来源</p>;
  const isGroup=selected==="group";
  const isChat = selected === "chat" || isGroup,
    daily = selected === "daily";
  const source = alias.trim() || "账号 " + id(i);
  const title = isChat
    ? isGroup ? (broad ? "群消息提醒" : "群内提及") : "私聊提醒"
    : daily
      ? "今日日程"
      : "日程提醒";
  const [, first, ...lines] = example.split("\n");
  const headline = isChat
    ? isGroup ? first.replace("私聊",broad?"群消息":"群内 @我") : first
    : daily
      ? "今天还有 2 项定时日程  ·  全天 1 项"
      : cal?.minutes + " 分钟后开始  ·  12/24";
  const body = isChat
    ? lines
    : [
        "10:00 – 10:30" + (cal?.titles ? "   项目评审" : ""),
        ...(daily
          ? ["14:00 – 15:00" + (cal?.titles ? "   进度同步" : "")]
          : []),
      ];
  return (
    <>
      <div className="cardTabs">
        <small>卡片示例</small>
        {tabs.length > 1 &&
          tabs.map(([k, v]) => (
            <button
              key={k}
              aria-pressed={selected === k}
              onClick={() => show(k)}
            >
              {v}
            </button>
          ))}
      </div>
      <article
        className={
          "bubble pushCard " + (isChat ? (isGroup ? "group" : "dm") : selected)
        }
      >
        <div className="row" style={isChat?{background:["#dbf6ef","#deedff","#eee6ff","#fff0d7","#e4e8ff","#e3f6df","#dff6ff","#f3e6ff","#ffe4ee","#eef6cb"][i],color:"#1c3346"}:undefined}>
          {isChat ? <IconMessage2 /> : <IconCalendarTime />}{source}　·　
          {title}
        </div>
        <strong>{headline}</strong>
        {body.map((line, k) => (
          <p key={k}>{line}</p>
        ))}
        <small>
          Lark Bridge　·　
          {isChat ? (count ? "仅计数" : "本机摘录")+" · 12/24 09:41 发送" : "本机时间 UTC+08:00"}
        </small>
      </article>
    </>
  );
}
