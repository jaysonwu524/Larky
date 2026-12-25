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
import { RuleChoices } from "./RuleChoices";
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
  delivery?: string;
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
export const options: Record<Mode, [string, string]> = {
  count: ["仅提醒", "只显示来源、类型、条数"],
  preview: ["消息预览", "同一会话本批最新的可预览文字，最多 80 字"],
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
  const [activating, setActivating] = useState(false);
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
    expected?: Rule,
  ) {
    if (working) return false;
    setProblem("");
    setWorking(true);
    setActivating(op === "enable" || op === "enable_day");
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
        expected,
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
      setActivating(false);
    }
  }
  return {
    refresh,
    panel: live,
    working,
    activating,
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
    <b>机器人 · {passed ? "最近的测试卡已受理" : missing ? "缺少发送权限" : "可选测试"}</b>
    <span className={missing ? "warn" : ""}>{missing ? "开通 im:message:send_as_bot 并发布新版本后再试。" :
      "开启转发时自动检查权限。想确认能收到卡片，可单独发送一张给本人。"}</span>
    <button className="link" onClick={()=>check(k)}>测试机器人 {id(k)}</button>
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
import { Updates, type useUpdates } from "./Updates";
export function Settings({ control, ask, slots, go, restored, updates }: Props & { updates: ReturnType<typeof useUpdates>; restored: () => Promise<void> }) {
  const { panel: p, edit, working } = control;
  const saved = p.saved || !!p.error;
  const canSave = slots.some(Boolean) && slots.every(x => !x || (x.confirmed && x.renewable));
  return (
    <div className="prefs">
      <section className="row">
        <IconShieldLock />
        <div className="grow">
          <h2>记住本机账号 <small className={p.error?"warn":p.saved?"stored":""}>{p.error?"保存异常":p.saved?"已保存":p.can_restore?"待恢复":"未保存"}</small></h2>
          <p>
            确认账号后，连接和规则会自动保存到系统钥匙串或凭据管理器。重启后可恢复。
          </p>
          {p.retryable && <p className="warn">本次保存未完成，转发已停止。请保持应用打开，检查系统授权后重试。保存成功后需手动开启提醒。</p>}
          {p.error && <button className="link" onClick={()=>go(6)}>前往运行记录导出诊断日志</button>}
          {p.error && !p.retryable && <p className="warn">请先检查系统凭据库权限。移除本机记忆会删除已存的连接和规则。</p>}
          {!saved && (
            <p>{canSave?"退出前请保存，否则下次需要重新连接。":"连接并确认账号后即可保存。"}</p>
          )}
        </div>
        <div className="prefButtons">
        {p.can_restore && <button className="primary" disabled={working}
          onClick={()=>ask("恢复已保存的账号？","首次恢复旧版数据时，Mac 可能逐项请求访问钥匙串。恢复成功后，原来启用且仍有效的规则会继续运行。","恢复连接",async()=>{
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
        )}</div>
      </section>
      <section className="row">
        <IconDeviceDesktop />
        <div className="grow">
          <h2>登录系统时启动 <small className={p.autostart?"stored":""}>{p.autostart?"已开启":"已关闭"}</small></h2>
          <p>
            请先将应用安装到固定位置。登录后会在后台恢复已保存并开启的规则，否则打开主窗口。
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
        <div className="grow">
          <h2>关闭窗口后继续运行</h2>
          <p>
            从 Mac 菜单栏或 Windows 托盘的双鸽图标暂停或恢复提醒。选择「退出 Larky」可停止后台检查。
          </p>
          <details><summary>后台检查与休眠说明</summary><p>
            可在双鸽菜单里调整检查间隔、消息合并和日历提前时间。按新消息时间检查，不同步已读或免打扰状态。每次唤醒最多回看 15
            分钟，重启或重新开启不会补发之前的消息。
          </p></details>
        </div>
      </section>
      <Updates state={updates} />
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
function describeRule(r: Rule) {
  const days = r.days ?? 127;
  const mode = options[r.mode];
  const clock = (m: number) =>
    String(Math.floor(m / 60)).padStart(2, "0") +
    ":" +
    String(m % 60).padStart(2, "0");
  const when = r.quiet ? dayName(days)+" "+clock(r.quiet[0])+" – "+(r.quiet[0]>r.quiet[1]?"次日 ":"")+clock(r.quiet[1]) : "";
  return {mode, clock, when};
}

export function startRule(r: Rule): Rule {
  return r.dm || r.group || r.calendar ? r : {...r, dm: true, mode: "count", interval: 30};
}

export function checkRule(p: Panel, slots: Slots, i: number, r: Rule, j = primary(i,r)) {
  const to=slots[j], rooms=p.groups[i], cal=r.calendar, chat=r.dm || r.group;
  const active=p.rules[i].enabled || p.paused[i];
  const connected = [slots[i], to].every((s) => s?.confirmed && s.renewable);
  const reason =
    p.work != null && !active
      ? "请在运行概览切回按各方向设置，再启用新规则"
      : !connected
        ? "请先连接并确认两个可续期的账号"
          : cal && !slots[i]?.calendar
            ? "请先为来源账号 " + id(i) + " 授权只读日历"
            : "";
  const invalidExtra = slots.findIndex(
    (x, k) => k !== j && can(i, r, k) && (!x?.confirmed || !x?.renewable),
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
            ? "请确认额外接收账号 " + id(invalidExtra) + "，或取消勾选。"
            : "";
  return { connected, reason, filters, broad, days, invalidScope };
}

export function confirmForwarding(
  { control, slots, ask }: Pick<Props, "control" | "slots" | "ask">,
  i: number, r: Rule, done?: () => void,
) {
  const {panel:p, edit} = control;
  const j = primary(i,r), to = slots[j], rooms = p.groups[i];
  const filters = rooms.map((_,k)=>p.filters[i]?.[k]??"mention");
  const broad = r.group && filters.some(f=>f==="all"||typeof f==="object");
  const cal = r.calendar, chat = r.dm || r.group;
  const {mode, clock, when} = describeRule(r);
  const scope = [
    r.dm ? "真人私聊（含跨企业）" : "",
    cal ? "主日历" : "",
    r.group
      ? "群消息 · " + rooms.flatMap(([suffix,outside],k)=>filters[k]==="off"?[]:[suffix+(outside && r.external ? "（含外部成员）" : "（仅内部）")+filterLabel(filters[k])]).join("、")
      : "",
  ]
    .filter(Boolean)
    .join("、");
  ask(
    "开启 " + id(i) + " → " + id(j) + "？",
    [
      "来源　" + (p.aliases[i] || slots[i]?.name) + " · " + slots[i]?.suffix + "（账号 " + id(i) + "）",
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
          : "",
      chat ? mode[0] + "　" + mode[1] : "",
      r.external
        ? "只有上方标明含外部成员的群会处理外部消息。请自行确认双方企业允许跨企业提醒。"
        : "",
      !chat
        ? "只发送日历卡片。"
        : r.mode === "count"
          ? ""
          : "将持续跨账号发送原文摘录。自动遮盖可能遗漏敏感信息，请确认两边均允许传递这些内容。",
      "持续运行，关闭窗口后仍在后台检查。只处理开启后的新消息。",
      p.saved
        ? "已保存连接，重启后自动恢复此方向。"
        : "只在本次运行期间生效。",
    ]
      .filter(Boolean)
      .join("\n"),
    "确认开启",
    async () => { if (await edit("enable", i, { ...r, enabled: true })) { done?.(); } },
  );
}

export function LiveControls({control, slots, ask, i}: Pick<Props, "control" | "slots" | "ask"> & {i:number}) {
  const {panel:p, working, edit} = control;
  const r = p.rules[i], j = dest(i,p);
  const [status,setStatus] = useState("");
  useEffect(() => setStatus(""), [i,j,r.enabled,r.mode,r.interval]);
  if (!r.enabled || p.protected || (p.work != null && !can(i,r,p.work))) return null;
  const chat = r.dm || r.group;
  const label = (k:number) => (p.aliases[k] || slots[k]?.name || "账号") + "（" + id(k) + " · " + (slots[k]?.suffix || "") + "）";
  const route = id(i) + " → " + id(j);
  const submit = async (op:string, next?:Rule) => {
    setStatus("");
    if(await edit(op,i,next,undefined,j,undefined,undefined,r) && op==="sample_card")
      setStatus("飞书已受理，请查看接收账号的机器人会话。");
  };
  function changeMode(mode:Mode) {
    const apply = () => submit("live_mode",{...r,mode});
    if(mode==="count") {void apply(); return;}
    const others = slots.flatMap((x,k)=> x && k!==j && can(i,r,k) ? [label(k)] : []);
    ask("切换到「"+options[mode][0]+"」？", [
      label(i)+" → "+label(j),
      others.length ? "切换工作账号后也可能发送给 "+others.join("、") : "",
      [r.dm && "真人私聊（含跨企业）",r.group && (r.external ? "已选群聊（含外部成员）" : "已选群聊")].filter(Boolean).join("、"),
      options[mode][1]+"。仅对确认后的新消息发送摘录，之前的消息只计数。",
      "摘录会跨账号发送，自动遮盖可能遗漏敏感信息。请确认两边均允许传递。"
    ].filter(Boolean).join("\n"),"确认切换",apply);
  }
  return <div className="liveControls">
    <div className="row">
      {chat && <label>内容
        <select aria-label={route+" 消息模式"} disabled={working || !!r.until}
          value={r.mode} onChange={e=>changeMode(e.target.value as Mode)}>
          {(Object.keys(options) as Mode[]).map(key=><option key={key} value={key}>{options[key][0]}</option>)}
        </select>
      </label>}
      <label>检查
        <select aria-label={route+" 检查间隔"} disabled={working || !!r.until} value={r.interval}
          onChange={e=>submit("live_interval",{...r,interval:Number(e.target.value)})}>
          {[15,30,60,120].map(n=><option key={n} value={n}>每 {n} 秒</option>)}
        </select>
      </label>
      {chat && <button className="link" disabled={working} onClick={()=>ask(
        "发送一张模拟测试卡？",
        "只向 "+label(j)+" 本人的飞书机器人会话发送一张「"+options[r.mode][0]+"」卡片。使用固定示例，不读取聊天内容，不计入转发统计。同一接收账号每分钟可测试一次。",
        "发送模拟卡",()=>submit("sample_card")
      )}>测试卡片</button>}
    </div>
    {r.until && <small>24 小时限时提醒固定为每 30 秒计数。</small>}
    {status && <small role="status">{status}</small>}
  </div>;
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
  testGroup,
  drafts,
}: Props & {
  drafts: Record<number, Rule>;
  testGroup: (external: boolean) => void;
  suggestion: number | null;
  i: number;
  select: (index: number) => void;
  account: (index: number, purpose?: "calendar") => void;
}) {
  const { panel: p, working, edit } = control;
  const current = p.rules[i],
    rooms = p.groups[i],
    pending = p.candidates[i],
    stat = p.stats[i];
  const seed = (): Rule => {
    if (
      !current.enabled &&
      !p.paused[i] &&
      drafts[i] &&
      (suggestion == null || primary(i, drafts[i]) === suggestion)
    )
      return drafts[i];
    const existing = current.dm || current.group || current.calendar;
    if (
      suggestion != null &&
      !current.enabled &&
      !p.paused[i] &&
      slots[suggestion]?.confirmed &&
      suggestion !== i
    )
      return {
        ...current,
        dm: existing ? current.dm : true,
        target: suggestion,
        also: primary(i, current) === suggestion ? current.also : 0,
      };
    return startRule(current);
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
    if (!cal) return;
    setDraft({ ...r, calendar: { ...cal, ...fields } });
    showCard(
      fields.morning != null || (tab === "daily" && fields.titles != null) ? "daily" : "event",
    );
  };
  const { connected, reason, filters, broad, days, invalidScope } = checkRule(p, slots, i, r, j);
  const { mode, clock, when } = describeRule(r);
  const pendingRule = !active && !!drafts[i];
  const name = (k: number) =>
    p.protected ? "账号 " + id(k) : p.aliases[k] || slots[k]?.name || "账号 " + id(k);
  return (
    <div className="ruleEditor">
      <div className="directions routes">
        {p.rules.slice(0, slots.length).map((v, k) => {
          const target =
            k === i
              ? j
              : drafts[k] && !v.enabled && !p.paused[k]
                ? primary(k, drafts[k])
                : dest(k, p);
          return (
            <button
              key={k}
              aria-pressed={k === i}
              onClick={() => select(k)}
              title={name(k) + " → " + name(target)}
            >
              <span className="routeName">
                <b>{id(k)}</b>
                {name(k)}
              </span>
              <IconArrowRight />
              <span className="routeName">
                <b>{id(target)}</b>
                {name(target)}
              </span>
              <span className={v.enabled ? "running" : ""}>
                {v.enabled
                  ? p.work != null && !can(k, v, p.work)
                    ? "待切换"
                    : "运行中"
                  : p.paused[k]
                    ? "已暂停"
                    : drafts[k]
                      ? "草稿"
                      : "未开启"}
              </span>
            </button>
          );
        })}
      </div>
      {slots.length > 2 && !active && (
        <div className="panel6 dest">
          <label>
            默认接收账号
            <select
              aria-label="默认接收账号"
              value={j}
              onChange={(e) => setDraft({ ...draft, target: Number(e.target.value), also: 0 })}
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
                        disabled={!x?.confirmed && !can(i, r, k)}
                        checked={can(i, r, k)}
                        onChange={() =>
                          setDraft({
                            ...draft,
                            also: (draft.also || 0) ^ (1 << k),
                          })
                        }
                      />
                      {id(k)} · {p.aliases[k] || x?.name || "未连接"}
                      {!x?.confirmed && "（待确认）"}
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
      {current.enabled && <LiveControls control={control} slots={slots} ask={ask} i={i} />}
      <div className="routegrid">
        <section className="ruleForm">
          <RuleChoices
            rule={r}
            modes={options}
            disabled={active || working}
            live={current.enabled}
            change={(next, view) => {
              setDraft(next);
              if (view === "message")
                showCard((tab === "group" && next.group) || !next.dm ? "group" : "chat");
              else if (view) showCard(view);
            }}
          >
            {cal && <h2 className="ruleSubhead">日历提醒</h2>}
            {cal && (
              <fieldset className="calOptions" disabled={active || working}>
                <label className="calTime">
                  提前提醒
                  <select
                    value={cal.minutes}
                    onChange={(e) => patchCal({ minutes: Number(e.target.value) })}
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
            {r.group && <h2 className="ruleSubhead">群聊范围</h2>}
            {r.group && (
              <label className="source nestedOption">
                <input
                  type="checkbox"
                  checked={r.external}
                  disabled={active || working}
                  onChange={(e) => {
                    setDraft({ ...r, external: e.target.checked });
                    showCard("group");
                  }}
                />
                包含外部群和外部成员
              </label>
            )}
            {r.group && r.external && (
              <small className="warn">
                仅对通过外部范围确认的群生效，普通消息按各群筛选处理。测试时勾选「包含外部群 /
                外部成员」。
              </small>
            )}
            {(r.group || pending || rooms.length > 0) && (
              <details
                className="savedRooms"
                key={String(r.group) + pending}
                open={r.group || (!!pending && !p.candidate_known[i])}
              >
                <summary>{r.group ? "管理提醒群" : "管理已测试的群"}</summary>
                <div className="room groupList">
                  <strong>已确认 {rooms.length} / 20 个群</strong>
                  {rooms.map(([suffix, outside], index) => (
                    <div className="groupItem" key={index + suffix}>
                      <div className="row">
                        <span className="grow">
                          群 {index + 1} · 尾号 {suffix}
                        </span>
                        <small>
                          {outside ? (r.external ? "已确认外部范围" : "外部范围已关") : "仅限内部"}
                        </small>
                        {!active && (
                          <button
                            className="link"
                            disabled={working}
                            onClick={() =>
                              ask(
                                "移除群 " + (index + 1) + "（尾号 " + suffix + "）？",
                                "再次添加时需要重新测试，其他群仍会保留。",
                                "确认移除",
                                () => edit("remove_room", i, undefined, suffix, index),
                              )
                            }
                          >
                            移除群
                          </button>
                        )}
                      </div>
                      {r.group && (
                        <RoomFilter
                          key={JSON.stringify(filters[index])}
                          saved={filters[index]}
                          suffix={suffix}
                          disabled={active || working}
                          save={(f) =>
                            edit("filter_room", i, undefined, suffix, index, undefined, f)
                          }
                        />
                      )}
                    </div>
                  ))}
                  {r.group && (
                    <small>
                      关键词命中任一项就提醒，忽略英文大小写。全部模式包含普通文字和支持的附件。选择这两种模式时会搜索普通群消息，仅核对已选群详情。
                    </small>
                  )}
                  {!active && pending && !p.candidate_known[i] && (
                    <button
                      className="link"
                      disabled={working}
                      onClick={() =>
                        ask(
                          p.candidate_external[i] ? "确认外部群和成员范围？" : "确认内部群范围？",
                          "本次测试匹配群尾号 " +
                            pending +
                            "。已添加的同一群会更新范围，其他群保持原设置。" +
                            (p.candidate_external[i]
                              ? "按所选筛选方式处理外部群和外部成员消息。请核对双方企业策略。"
                              : "仅处理内部群中同企业成员的消息。"),
                          "确认群",
                          () =>
                            edit(
                              p.candidate_external[i] ? "approve_external_room" : "approve_room",
                              i,
                            ),
                        )
                      }
                    >
                      确认群 {pending}
                    </button>
                  )}
                  {!active && (
                    <div className="row">
                      <button className="link" onClick={() => testGroup(r.external)}>
                        {rooms.length || pending ? "重新测试" : "去测试"}
                      </button>
                      {rooms.length > 0 && rooms.length < 20 && (
                        <button className="link" onClick={() => testGroup(r.external)}>
                          添加其他群
                        </button>
                      )}
                    </div>
                  )}
                  {!active && (
                    <small>
                      每个群单独生成短语并核对群尾号。外部范围只对通过外部测试的群生效。
                    </small>
                  )}
                </div>
              </details>
            )}
          </RuleChoices>
          {!active && (
            <div className="presets">
              {["仅私聊", "私聊和日历", "外部群提醒", "恢复推荐设置"].map((label, k) => (
                <button
                  key={label}
                  disabled={working}
                  onClick={() => {
                    setDraft({
                      ...r,
                      dm: k !== 2,
                      group: k === 2,
                      external: k === 2,
                      mode: k === 3 ? "count" : r.mode,
                      calendar:
                        k === 1
                          ? { minutes: 10, titles: false, morning: null, tentative: false }
                          : null,
                      days: k === 3 ? 127 : r.days,
                      verify: false,
                      separate: false,
                      interval: k === 3 ? 30 : r.interval,
                      quiet: k === 3 ? null : r.quiet,
                    });
                    showCard(k === 1 ? "event" : k === 2 ? "group" : "chat");
                  }}
                >
                  {label}
                </button>
              ))}
            </div>
          )}
        </section>
        <section className="preview">
          <h2>发给{p.aliases[j] && !p.protected ? p.aliases[j] : "账号 " + id(j)}</h2>
          <p className="receiverMeta">
            {to?.confirmed
              ? p.protected
                ? "身份已连接"
                : to.name + " · " + to.suffix
              : "尚未绑定"}
            　·　
            {to?.confirmed ? "已连接" : "待确认"}
          </p>
          <CardPreview
            broad={broad}
            group={r.group}
            tab={tab}
            show={showCard}
            chat={chat}
            cal={cal}
            i={i}
            alias={p.protected ? "" : p.aliases[i]}
            separate={r.separate}
            keywords={filters.some((f) => typeof f === "object") && !filters.includes("all")}
            dm={r.dm}
            mode={r.mode}
          />
          {chat && (
            <small className="cardPrivacy">
              {r.mode === "count"
                ? "消息只发来源、类型和条数。"
                : "会跨账号发送文字摘录，自动遮盖可能遗漏敏感信息。"}
            </small>
          )}
          {cal && (
            <small className="calPrivacy">
              日历仅发送时间{cal.titles ? "及非私密标题摘录" : ""}
              和冲突提示，不含地点、参会人或入会链接。
            </small>
          )}
          <div className="next row rule-actions">
            <p role="status" className={reason || invalidScope ? "warn" : ""}>
              {active
                ? paused
                  ? "已暂停，关闭此方向后可修改。"
                  : "运行中可直接调整内容和检查间隔。更改接收人或范围需先关闭。"
                : reason ||
                  invalidScope ||
                  (pendingRule
                    ? (chat ? mode[0] : "日历提醒") + " · 草稿尚未生效"
                    : "只提醒开启后的新消息。")}
            </p>
            {!active && p.error ? (
              <button className="outline" onClick={() => go(4)}>
                处理保存错误
              </button>
            ) : active ? (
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
            ) : reason ? (
              <button
                className="outline"
                onClick={() =>
                  p.work != null
                    ? go(5)
                    : account(
                        !slots[i]?.confirmed || !slots[i]?.renewable
                          ? i
                          : !to?.confirmed || !to.renewable
                            ? j
                            : i,
                        connected ? "calendar" : undefined,
                      )
                }
              >
                {p.work != null ? "切换工作账号" : !connected ? "管理账号" : "去授权日历"}
              </button>
            ) : (
              <button
                key="activate"
                className="primary"
                disabled={!!invalidScope || working}
                onClick={() =>
                  confirmForwarding({ control, slots, ask }, i, r, () => {
                    delete drafts[i];
                  })
                }
              >
                开启 {id(i)} → {id(j)}
              </button>
            )}
          </div>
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
            <small className="deliveryNote">
              “机器人投递”表示飞书接口已受理卡片，不保证客户端一定弹窗。
            </small>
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
                onChange={(e) => setDraft({ ...r, interval: Number(e.target.value) })}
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
                onChange={(e) => {
                  setDraft({ ...r, separate: e.target.value === "each" });
                  if (chat) showCard(r.dm ? "chat" : "group");
                }}
              >
                <option value="merge">按会话合并</option>
                <option value="each">逐条提醒</option>
              </select>
            </label>
          </div>
          <small>间隔越短，检查越频繁。按会话合并时，同一轮同一会话的多条消息只发一张卡片。</small>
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
                setDraft({ ...r, days: days || 127, quiet: e.target.checked ? [1320, 480] : null })
              }
            />
            免打扰
          </label>
          {r.quiet && (
            <>
              <div className="quietDays">
                <div className="row">
                  {[127, 31, 96].map((mask) => (
                    <button
                      type="button"
                      key={mask}
                      aria-pressed={days === mask}
                      onClick={() => setDraft({ ...r, days: mask })}
                    >
                      {dayName(mask)}
                    </button>
                  ))}
                </div>
                <div className="row">
                  {weekdays.map((day, k) => (
                    <button
                      type="button"
                      key={day}
                      aria-pressed={!!(days & (1 << k))}
                      onClick={() => setDraft({ ...r, days: days ^ (1 << k) })}
                    >
                      {day}
                    </button>
                  ))}
                </div>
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
    </div>
  );
}

function CardPreview({
  broad,
  group,
  tab,
  show,
  chat,
  cal,
  i,
  alias,
  separate,
  keywords,
  dm,
  mode,
}: {
  broad: boolean;
  group: boolean;
  tab: string;
  show: (s: string) => void;
  chat: boolean;
  cal: CalendarPlan | null;
  i: number;
  alias: string;
  separate: boolean;
  keywords: boolean;
  dm: boolean;
  mode: Mode;
}) {
  const tabs = [
    ...(chat && dm ? [["chat", "私聊"]] : []),
    ...(group ? [["group", "群消息"]] : []),
    ...(cal ? [["event", "日程"]] : []),
    ...(cal && cal.morning !== null ? [["daily", "简报"]] : []),
  ];
  const selected = tabs.find((t) => t[0] === tab)?.[0] || tabs[0]?.[0];
  if (!selected) return <p className="bubble">请选择消息来源</p>;
  const isGroup = selected === "group";
  const isChat = selected === "chat" || isGroup,
    daily = selected === "daily";
  const source = alias.trim() || "账号 " + id(i);
  const title = isChat
    ? isGroup
      ? broad
        ? "群消息提醒"
        : "群内提及"
      : "私聊提醒"
    : daily
      ? "今日日程"
      : "日程提醒";
  const kind = !isGroup ? "私聊" : !broad ? "群内 @我" : keywords ? "群消息（关键词）" : "群消息";
  const samples = separate ? ["请在午前确认。"] : ["评审改到周五 15:00。", "请在午前确认。"];
  const lines =
    mode === "count"
      ? []
      : mode === "preview"
        ? samples.slice(-1)
        : mode === "summary"
          ? ["重点摘录", ...samples.map((line) => "• " + line)]
          : samples.map((line, k) => k + 1 + " · " + line);
  const headline = isChat
    ? samples.length + " 条新" + kind
    : daily
      ? "今天还有 2 项定时日程  ·  全天 1 项"
      : cal?.minutes + " 分钟后开始  ·  12/24";
  const body = isChat
    ? lines
    : [
        "10:00 – 10:30" + (cal?.titles ? "   项目评审" : ""),
        ...(daily ? ["14:00 – 15:00" + (cal?.titles ? "   进度同步" : "")] : []),
      ];
  return (
    <>
      <div className="cardTabs">
        <small>飞书卡片示例</small>
        {tabs.length > 1 &&
          tabs.map(([k, v]) => (
            <button key={k} aria-pressed={selected === k} onClick={() => show(k)}>
              {v}
            </button>
          ))}
      </div>
      <article
        aria-live="polite"
        aria-atomic="true"
        className={"bubble pushCard " + (isChat ? (isGroup ? "group" : "dm") : selected)}
      >
        <div
          className="row"
          style={
            isChat
              ? {
                  background: [
                    "#dbf6ef",
                    "#deedff",
                    "#eee6ff",
                    "#fff0d7",
                    "#e4e8ff",
                    "#e3f6df",
                    "#dff6ff",
                    "#f3e6ff",
                    "#ffe4ee",
                    "#eef6cb",
                  ][i],
                  color: "#1c3346",
                }
              : undefined
          }
        >
          {isChat ? <IconMessage2 /> : <IconCalendarTime />}
          <span>
            {source} · {title}
          </span>
        </div>
        <strong>{headline}</strong>
        {body.map((line, k) => (
          <p key={k}>{line}</p>
        ))}
        <small>
          Larky　·　
          {isChat
            ? (mode === "count" ? "仅计数" : mode === "preview" ? "消息预览" : "本机摘录") +
              " · 12/24 09:41 发送"
            : "本机时间 UTC+08:00"}
        </small>
      </article>
    </>
  );
}
