import { useState, useReducer } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  IconChevronDown,
  IconPlus,
  IconArrowsShuffle,
  IconMountain,
  IconPlanet,
  IconLayersIntersect,
  IconWind,
  IconTriangleSquareCircle,
  IconLeaf,
  IconAtom,
  IconBuilding,
  IconBox,
  IconSun,
  IconChevronRight,
  IconShieldHalf,
  IconDeviceDesktop,
  IconCircleCheck,
  IconInbox,
  IconTimeline,
  IconShieldLock,
  IconArrowsRightLeft,
  IconX,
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
import {
  LiveControls,
  checkRule,
  can,
  primary,
  confirmForwarding,
  startRule,
  dest,
  Health,
  scanSummary,
  coveragePeriod,
} from "./Automation";
import { InlineRule } from "./InlineRule";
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
type HomeProps = Props & {
  drafts: Record<number, Rule>;
  choose: (i: number) => void;
  account: (i: number, purpose?: "calendar") => void;
  add: () => void;
  summarize: (index: number) => void;
};

const marks = [
  IconMountain,
  IconPlanet,
  IconLayersIntersect,
  IconWind,
  IconLeaf,
  IconAtom,
  IconBox,
  IconBuilding,
  IconSun,
  IconTriangleSquareCircle,
];
export function Avatar({ i }: { i: number }) {
  const Mark = marks[i] ?? IconBuilding;
  return (
    <span className="flowAvatar" data-tone={i} aria-hidden="true">
      <Mark />
    </span>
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
  add,
  summarize,
}: HomeProps) {
  const { panel: p, working, edit } = control;
  const [, redraw] = useReducer((revision: number) => revision + 1, 0);
  const [detail, inspect] = useState<number | null>(null);
  const [candidate, pick] = useState<number | null>(null);
  const [showMore, reveal] = useState(false);
  const labels = slots.map(
    (x, k) => p.aliases[k] || x?.name || "账号 " + letter(k),
  );
  function name(k: number) {
    const label = labels[k] || "账号 " + letter(k);
    return slots[k] && labels.indexOf(label) !== labels.lastIndexOf(label)
      ? label + " · " + slots[k]?.suffix
      : label;
  }
  const ready = (k: number) => slots[k]?.confirmed && slots[k]?.renewable;
  const indexes = slots.map((_, k) => k);
  const known = indexes.filter((k) => p.rules[k].enabled || p.paused[k]);
  const receivers = indexes.filter(
    (k) => ready(k) && p.rules.some((r, i) => r.enabled && can(i, r, k)),
  );
  const focus = known.length ? p.work : candidate;
  const [setup, setSetup] = useState<number | null>(null);
  const planning =
    known.length && setup !== null && !receivers.includes(setup) && ready(setup)
      ? setup
      : null;
  const routeData = indexes.map((i) => {
    const saved = p.rules[i],
      paused = p.paused[i],
      live = saved.enabled;
    const pending = !live && !paused && drafts[i];
    const rule = pending || startRule(saved);
    const intended = known.length ? planning : focus;
    const proposed =
      intended != null && intended !== i && !pending && !live && !paused;
    const r =
      proposed && primary(i, rule) !== intended
        ? { ...rule, target: intended, also: 0 }
        : rule;
    const j = live || paused ? dest(i, p) : primary(i, r);
    const waiting = (live || paused) && p.work != null && !can(i, r, p.work);
    const s = p.stats[i];
    const status = paused
      ? "已暂停"
      : s.warning
        ? live
          ? "需要关注"
          : "异常停止"
        : waiting
          ? "待切换"
          : live
            ? s.message.startsWith("免打扰")
              ? "免打扰"
              : "运行中"
            : pending
              ? "草稿待确认"
              : "未开启";
    const scope = [
      r.dm && "私聊",
      r.group && (r.external ? "群聊含外部" : "群聊"),
      r.calendar && "日历",
    ]
      .filter(Boolean)
      .join(" · ");
    return {
      i,
      j,
      r,
      s,
      scope: scope || "未选范围",
      status,
      pending,
      live,
      paused,
      waiting,
      route: letter(i) + " → " + letter(j),
    };
  });
  type Flow = (typeof routeData)[number];
  function configure({ i, r, live, paused }: Flow) {
    if (!live && !paused && primary(i, r) !== primary(i, p.rules[i]))
      drafts[i] = r;
    choose(i);
    go(3);
  }
  const switchTo = (k: number | null) => {
    inspect(null);
    reveal(false);
    setSetup(null);
    if (!known.length) {
      pick(k);
      return;
    }
    pick(null);
    void edit("work", 0, undefined, undefined, k ?? 10);
  };
  function activate(f: Flow) {
    const { i, r, route, live, paused, pending } = f;
    const { invalidScope } = checkRule(p, slots, i, r, f.j);
    const offline = slots.findIndex(
      (_, k) => (k === i || can(i, r, k)) && !ready(k),
    );
    const label = (v: string) => v + (known.length > 1 ? " " + route : "转发");
    if (live)
      return (
        <button
          className="flowPause"
          aria-label={label("暂停")}
          disabled={working}
          onClick={() => edit("suspend_one", i)}
        >
          <IconPlayerPause />
          暂停
        </button>
      );
    if (p.error)
      return (
        <button className="outline" onClick={() => go(4)}>
          处理保存错误
        </button>
      );
    if (paused)
      return (
        <button
          className="primary"
          aria-label={label("恢复")}
          disabled={working}
          onClick={() => edit("resume_one", i)}
        >
          <IconPlayerPlay />
          恢复
        </button>
      );
    if (p.work != null)
      return (
        <button
          className="outline"
          disabled={working}
          onClick={() =>
            ask(
              "切回各方向设置？",
              "已开启的方向会改回各自默认的接收账号，之后可以新增转发。",
              "切回默认方向",
              () => switchTo(null),
            )
          }
        >
          切回默认方向
        </button>
      );
    if (offline >= 0)
      return (
        <button className="outline" onClick={() => account(offline)}>
          连接账号 {letter(offline)}
        </button>
      );
    if (r.calendar && !slots[i]?.calendar)
      return (
        <button className="outline" onClick={() => account(i, "calendar")}>
          授权日历
        </button>
      );
    if (invalidScope)
      return (
        <button
          className="outline"
          disabled={working}
          onClick={() => {
            inspect(i);
            if (detail === i) configure(f);
          }}
        >
          {detail === i ? "完整规则" : "检查范围"}
        </button>
      );
    return (
      <button
        className="primary"
        disabled={working}
        aria-label={(pending ? "核对并开启 " : "开启 ") + route}
        onClick={() =>
          confirmForwarding({ control, slots, ask }, i, r, () => {
            pick(null);
            inspect(null);
            reveal(false);
            setSetup(null);
            delete drafts[i];
          })
        }
      >
        <IconPlayerPlay />
        {pending ? "核对并开启" : "开启转发"}
      </button>
    );
  }
  function details(f: Flow) {
    const { i, j, r, route, live, paused, s, waiting, scope } = f;
    const { reason, invalidScope } = checkRule(p, slots, i, r, j);
    const update = (next: Rule) => {
      drafts[i] = next;
      redraw();
    };
    const stopped = !live && !paused;
    return (
      <div className="flowDetail" id={"detail-" + i}>
        <div className="row">
          <h3 className="grow">
            {name(i)} → {name(j)}
          </h3>
          <button className="link" onClick={() => configure(f)}>
            完整转发规则 <IconChevronRight />
          </button>
          <button aria-label="收起连线设置" onClick={() => inspect(null)}>
            <IconX />
          </button>
        </div>
        {stopped && (
          <InlineRule
            rule={r}
            busy={working}
            update={update}
            warning={reason || invalidScope}
            pending={!!f.pending}
            reset={() => {
              delete drafts[i];
              redraw();
            }}
            configure={() => configure(f)}
            groups={p.groups[i].length}
          />
        )}
        {!stopped && (
          <p>
            {scope} · 每 {r.interval} 秒{r.verify ? " · 私聊复核" : ""}
            {r.quiet ? " · 已设免打扰" : ""}
            {r.calendar ? " · 日历提前 " + r.calendar.minutes + " 分钟" : ""}
            {r.until && (live || paused)
              ? " · " + new Date(r.until).toLocaleString("zh-CN") + " 自动关闭"
              : ""}
          </p>
        )}
        {waiting && (
          <p>
            此方向未获准发给当前工作账号。切回「按各方向设置」后按默认方向处理。
          </p>
        )}
        {paused && <p>恢复后只提醒新消息。</p>}
        {live && (
          <LiveControls control={control} slots={slots} ask={ask} i={i} />
        )}
        {!stopped && (r.dm || r.group) && (
          <small>
            {r.mode === "summary"
              ? "重点摘要在本机摘取原句。"
              : r.mode === "preview"
                ? "预览最多 80 字，实际卡片内容可在运行记录核对。"
                : ""}
            需要 AI 分析时，
            <button className="link" onClick={() => summarize(i)}>
              用 AI 提炼摘要
            </button>
            ，核对材料后再提交。
          </small>
        )}
        {(live || paused || s.warning) && (
          <>
            <details
              className="flowStats"
              key={String(s.warning)}
              open={s.warning}
            >
              <summary>检查与投递详情</summary>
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
              <p>
                上次投递 {time(s.delivered)}　下次计划 {time(p.next[i])}
              </p>
              <Health stat={s} enabled={live} go={go} />
            </details>
            {(live || paused) && (
              <div className="changeScope">
                <small>更改范围或接收方前，先关闭此方向。</small>
                <button
                  className="link gray"
                  disabled={working}
                  onClick={() =>
                    ask(
                      "关闭 " + route + "？",
                      "会保留当前规则。重新开启后只提醒新消息。",
                      "确认关闭",
                      async () => {
                        if (await edit("stop", i)) inspect(i);
                      },
                    )
                  }
                >
                  关闭 {route}
                </button>
              </div>
            )}
          </>
        )}
      </div>
    );
  }
  const visible = routeData.filter(
    (f) =>
      (planning !== null && f.i !== planning && ready(f.i)) ||
      f.i === detail ||
      f.live ||
      f.paused ||
      f.pending ||
      f.s.warning ||
      f.s.gap ||
      f.s.uncovered ||
      p.local[f.i] ||
      p.held[f.i] ||
      (!known.length && f.i !== focus),
  );
  const hidden = routeData.filter((f) => !visible.includes(f));
  function mapFlows(flows: Flow[]) {
    return [...new Set(flows.map((f) => f.j))].map((j) => {
      const group = flows.filter((f) => f.j === j),
        n = group.length;
      const opened = group.find((f) => f.i === detail);
      return (
        <section key={j} className="flowGroup">
          <div className={n === 1 ? "flowMap singleFlow" : "flowMap"}>
            <div>
              {group.map((f) => {
                const { i, live, paused, waiting, route, r, s, scope, status } =
                  f;
                const connected = live && !waiting && status !== "免打扰";
                return (
                  <div
                    key={i}
                    className={
                      "lane flowLane" + (connected ? " connected" : "")
                    }
                  >
                    <div
                      className="flowNode"
                      title={name(i) + " · 账号 " + letter(i)}
                    >
                      <Avatar i={i} />
                      <div className="flowIdentity">
                        <b>{name(i)}</b>
                        <small
                          className={
                            s.warning ? "warn" : connected ? "good" : ""
                          }
                        >
                          <i />
                          {status}
                        </small>
                      </div>
                    </div>
                    <div className="flowWire">
                      <button
                        className="wireHit"
                        aria-label={route + " 连线设置"}
                        aria-expanded={detail === i}
                        aria-controls={detail === i ? "detail-" + i : undefined}
                        onClick={() => {
                          inspect(detail === i ? null : i);
                          if (detail !== i)
                            requestAnimationFrame(() =>
                              document
                                .getElementById("detail-" + i)
                                ?.scrollIntoView({ block: "nearest" }),
                            );
                        }}
                      >
                        <span>
                          {r.dm || r.group
                            ? mode[r.mode]
                            : r.calendar
                              ? "日历提醒"
                              : "选择范围"}
                          <IconChevronDown />
                        </span>
                        <small>{scope}</small>
                      </button>
                      <div className="wireAction">{activate(f)}</div>
                    </div>
                  </div>
                );
              })}
            </div>
            <svg
              className="flowJoin"
              style={{ height: n * 120 }}
              viewBox={"0 0 100 " + n * 120}
              preserveAspectRatio="none"
              fill="none"
              aria-hidden="true"
            >
              {group.map((f, k) => {
                const y = k * 120 + 60,
                  end = n * 60 + (k - (n - 1) / 2) * Math.min(18, 54 / n);
                const on = f.live && !f.waiting && f.status !== "免打扰";
                return (
                  <g
                    key={f.i}
                    stroke={on ? "var(--route)" : "var(--rest)"}
                    strokeWidth="2"
                    strokeLinecap="round"
                    strokeLinejoin="round"
                  >
                    <path
                      vectorEffect="non-scaling-stroke"
                      d={`M0 ${y} C56 ${y} 44 ${end} 96 ${end}`}
                      strokeDasharray={on ? undefined : "4 6"}
                    />
                    <path
                      vectorEffect="non-scaling-stroke"
                      d={`M89 ${end - 5} L96 ${end} 89 ${end + 5}`}
                    />
                  </g>
                );
              })}
            </svg>
            <div
              className={
                "flowNode target" +
                (group.some((f) => f.live && !f.waiting) ? " receiving" : "")
              }
              title={name(j) + " · 账号 " + letter(j)}
            >
              <Avatar i={j} />
              <div className="flowIdentity">
                <b>{name(j)}</b>
                <small>
                  <IconInbox />
                  接收提醒
                </small>
              </div>
            </div>
          </div>
          {opened && details(opened)}
          {group.map(({ i, s, live }) => (
            <div key={i}>
              {detail !== i &&
                !!(
                  s.warning ||
                  s.gap ||
                  s.incomplete ||
                  s.expired ||
                  s.pending ||
                  s.uncovered
                ) && (
                  <div className="flowAlert">
                    <b>{name(i)}</b>
                    <Health stat={s} enabled={live} go={go} />
                  </div>
                )}
              {!!(p.held[i] || p.local[i]) && (
                <p>
                  {name(i)}　暂缓 {p.held[i]} 条 · 本机待核对 {p.local[i]} 条{" "}
                  {p.local[i] > 0 && (
                    <button className="link" onClick={() => edit("dismiss", i)}>
                      已核对
                    </button>
                  )}
                </p>
              )}
            </div>
          ))}
        </section>
      );
    });
  }
  const n = slots.filter((s) => s?.confirmed).length;
  const activeCount = visible.filter((f) => f.live && !f.waiting).length;
  const pausedCount = known.filter((i) => p.paused[i]).length;
  const more = hidden.length > 0 && known.length > 0;
  const multi = known.length > 1;
  const hasTools = known.length > 0 || p.work != null || p.meeting > Date.now();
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

      <div className="flowTools">
        <div className="flowCaption">
          <h2>接收账号</h2>
          {(slots.length < 10 || slots.includes(null)) && (
            <button className="flowAdd" onClick={add}>
              <IconPlus />
              添加账号
            </button>
          )}
        </div>
        <div className="flowChoices" role="group" aria-label="选择接收账号">
          <button
            aria-pressed={focus == null}
            disabled={working}
            onClick={() => switchTo(null)}
          >
            <IconArrowsShuffle />
            按各方向设置
          </button>
          {indexes.filter(ready).map((k) => {
            const allowed =
              !known.length || receivers.includes(k) || focus === k;
            return (
              <button
                key={k}
                aria-pressed={focus === k}
                title={
                  allowed ? name(k) : name(k) + " · 查看如何设置此接收账号"
                }
                aria-label={"用" + name(k) + "接收"}
                disabled={working}
                onClick={() => {
                  if (allowed) switchTo(k);
                  else {
                    inspect(null);
                    reveal(false);
                    setSetup(planning === k ? null : k);
                  }
                }}
              >
                <Avatar i={k} />
                <span>{name(k)}</span>
                {focus === k && <IconCheck />}
                {!allowed && <small>待设置</small>}
              </button>
            );
          })}
        </div>
      </div>
      {planning !== null && (
        <div className="flowSetup" role="status">
          <p>
            目前没有已开启的方向允许发给 {name(planning)}。
            {p.work !== null
              ? "先切回「按各方向设置」。"
              : known.some((i) => p.paused[i] && can(i, p.rules[i], planning))
                ? "请先恢复已暂停的方向。"
                : "可在下方开启新方向，或关闭已有方向后修改接收账号。"}
          </p>
          <button className="link" onClick={() => setSetup(null)}>
            取消设置
          </button>
        </div>
      )}
      {planning === null && focus != null && !known.length && (
        <p className="flowSetup" role="status">
          已预选 {name(focus)} 接收。核对并开启后生效，已有草稿保留原方向。
        </p>
      )}
      <div className="flowBoard">
        <div className="flowHead">
          <h2>
            <IconArrowsRightLeft />
            消息流向
          </h2>
          <span role="status">
            {known.length
              ? [
                  activeCount && activeCount + " 个来源已开启",
                  pausedCount && pausedCount + " 个已暂停",
                  known.some((i) => routeData[i].waiting && !p.paused[i]) &&
                    "待切换",
                ]
                  .filter(Boolean)
                  .join(" · ")
              : "选择方向，开启转发"}
          </span>
          {multi && (
            <div className="flowBulk">
              {p.paused.some(Boolean) && (
                <button
                  className="outline"
                  disabled={working}
                  onClick={() => edit("resume")}
                >
                  <IconPlayerPlay />
                  恢复全部暂停方向
                </button>
              )}
              {p.rules.some((r) => r.enabled) && (
                <button
                  className="outline"
                  disabled={working}
                  onClick={() => edit("suspend")}
                >
                  <IconPlayerPause />
                  暂停全部转发
                </button>
              )}
            </div>
          )}
        </div>
        <div className="flowCanvas">{mapFlows(visible)}</div>
        {more && (
          <div className="flowExtra">
            <button
              aria-expanded={showMore}
              onClick={() => {
                inspect(null);
                reveal(!showMore);
              }}
            >
              <IconChevronDown />
              {showMore ? "收起其他方向" : "开启其他方向"}
              <span>{hidden.length}</span>
            </button>
            {showMore && <div className="flowCanvas">{mapFlows(hidden)}</div>}
          </div>
        )}
      </div>
      <div className="flowUtilities">
        {hasTools && (
          <details className="moreControls" open={p.meeting > Date.now()}>
            <summary>
              <IconShieldHalf />
              会议模式与共享屏幕保护{p.meeting > Date.now() ? " · 会议中" : ""}
              <IconChevronRight />
            </summary>
            <WorkBar control={control} />
          </details>
        )}
      </div>
      <div className="flowFoot">
        {p.saved ? <IconCircleCheck /> : <IconDeviceDesktop />}
        {n < 2
          ? "先连接两个飞书账号。"
          : p.saved
            ? "连接已保存在本机，重启后自动恢复已开启的方向。"
            : "关闭窗口后继续在后台运行，退出应用即停止检查。"}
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
      setFile(
        await invoke<string>("export_diagnostics", {
          source: direction === "all" ? null : Number(direction),
          kind,
        }),
      );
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
        (kind === "all" ||
          (kind === "sent"
            ? e.sent > 0
            : kind === "gap"
              ? !!e.uncovered
              : kind === "recovery"
                ? e.recovered > 0 ||
                  e.scan?.paging ||
                  !!e.scan?.continued ||
                  !!e.scan?.history ||
                  !!e.scan?.remaining
                : e.warning)),
    );
  const routeLabel = (i: number, j?: number | null) =>
    j == null ? "来源 " + letter(i) : letter(i) + " → " + letter(j);
  const name = (k: number) =>
    p.protected ? letter(k) : p.aliases[k] || letter(k);
  const daily = p.daily.flatMap((group, i) =>
    direction === "all" || direction === String(i)
      ? group.map((d) => ({ ...d, i }))
      : [],
  );
  const stamp = (at: number) =>
    new Date(at).toLocaleString("zh-CN", {
      month: "numeric",
      day: "numeric",
      hour: "2-digit",
      minute: "2-digit",
      hour12: false,
    });
  const copyDaily = () =>
    copy(
      [
        "Larky · 近 24 小时汇总 · 本次运行内有记录的时段（UTC）",
        "方向 | 最早 | 最近 | 检查轮次 | 计入消息 | 其中补入 | 消息卡 | 日历卡 | 异常记录 | 超出回看范围",
        ...daily.map((d) =>
          [
            routeLabel(d.i, d.target),
            new Date(d.first).toISOString(),
            new Date(d.last).toISOString(),
            d.checks,
            d.messages,
            d.recovered,
            d.cards,
            d.calendar,
            d.warnings,
            d.gaps,
          ].join(" | "),
        ),
      ].join("\n"),
    );
  const report = () =>
    copy(
      [
        "Larky · 本机诊断",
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
            e.uncovered
              ? "超出回看"
              : e.warning
                ? "异常"
                : e.sent
                  ? "飞书已受理"
                  : "状态更新",
            e.delivery || "—",
          ].join(" | "),
        ),
      ].join("\n"),
    );
  const hasLog = p.log.some((events) => events.length);
  return (
    <div className="activityPage">
      <div className="row reportBar">
        <IconShieldLock aria-hidden="true" />
        <div className="grow">
          <h2>本机诊断</h2>
          <p>
            导出到「下载」文件夹。仅用账号字母，不含聊天内容、姓名、别名和密钥。
          </p>
        </div>
        <button
          className="primary"
          disabled={saving || p.protected}
          onClick={download}
        >
          <IconDownload />
          {saving ? "正在导出…" : "导出诊断日志"}
        </button>
      </div>
      <div className="exportHint">
        {!!p.incident_count && (
          <p className="warn">
            本次运行记录了 {p.incident_count}{" "}
            条账号或本机异常，导出后可查看原因。
          </p>
        )}
        {file && (
          <p role="status" className="good">
            已保存到「下载」文件夹 · {file}
          </p>
        )}
        {failure && (
          <p role="alert" className="warn">
            导出失败。{failure}
          </p>
        )}
      </div>
      {(hasLog || p.daily.some((d) => d.length > 0) || !!p.incident_count) && (
        <div className="row tools">
          <select
            style={{ maxWidth: 178 }}
            aria-label="记录方向"
            value={direction}
            onChange={(e) => set(e.target.value)}
          >
            <option value="all">全部方向</option>
            {p.log.map(
              (l, i) =>
                (l.length > 0 || p.daily[i].length > 0) && (
                  <option key={i} value={i}>
                    来源 {letter(i)}
                    {!p.protected && p.aliases[i] ? " · " + p.aliases[i] : ""}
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
          <button
            className="link gray"
            disabled={
              (!p.log.some((l) => l.length) &&
                !p.incident_count &&
                !p.daily.some((d) => d.length)) ||
              working
            }
            onClick={() =>
              ask(
                "清空所有方向的记录？",
                "清空本次运行的异常、明细和近 24 小时汇总，保留已导出的文件、运行概览计数和去重状态。",
                "清空",
                () => {
                  set("all");
                  filter("all");
                  return edit("clear");
                },
              )
            }
          >
            清空记录
          </button>
        </div>
      )}
      {daily.length > 0 && (
        <section className="panel6 daily" aria-label="近 24 小时汇总">
          <div className="row">
            <h2>近 24 小时汇总</h2>
            <div className="grow" />
            <button className="link" onClick={copyDaily}>
              <IconCopy />
              复制汇总
            </button>
          </div>
          {daily.map((d) => (
            <div className="dayLine" key={d.i + "/" + d.target}>
              <div>
                <b>
                  {d.target == null
                    ? "来源 " + name(d.i)
                    : name(d.i) + " → " + name(d.target)}
                </b>
                <small>
                  {stamp(d.first)}
                  {d.last !== d.first && " 至 " + stamp(d.last)}
                </small>
              </div>
              <div>
                <b>{d.messages} 条消息</b>
                <small>含补入 {d.recovered} 条</small>
              </div>
              <div>
                <b>消息卡 {d.cards} 张</b>
                <small>日历卡 {d.calendar} 张</small>
              </div>
              <div>
                <b>检查 {d.checks} 轮</b>
                <small className={d.warnings ? "warn" : ""}>
                  异常 {d.warnings} 次 · 超出回看 {d.gaps} 次
                </small>
              </div>
            </div>
          ))}
          <small>
            仅统计本次运行。卡片按飞书受理数统计，暂停或休眠期间可能有空缺。
          </small>
        </section>
      )}
      {hasLog && (
        <div className="row detailTitle">
          <h2>检查明细</h2>
          <small className="grow">
            {rows.length} 条 · 每个来源保留最近 100 条
          </small>
          <button className="link" onClick={report} disabled={!rows.length}>
            <IconCopy />
            复制诊断
          </button>
        </div>
      )}
      <div className="history">
        {!rows.length ? (
          <div className="quietState">
            <IconTimeline aria-hidden="true" />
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
                  有新消息或检查异常时，明细会出现在这里。连接失败时也可以导出诊断。
                </p>
              </>
            )}
          </div>
        ) : (
          rows.map((e, k) => (
            <div
              className={"evt" + (e.warning || e.uncovered ? " hasIssue" : "")}
              key={k}
            >
              <time dateTime={new Date(e.at).toISOString()}>{time(e.at)}</time>
              <b>
                {e.target == null
                  ? "来源 " + name(e.i)
                  : name(e.i) + " → " + name(e.target)}
              </b>
              <div>
                <div className={e.warning ? "warn" : ""}>{e.message}</div>
                <small>
                  计入 {e.messages} 条 · 投递 {e.sent} 次 · 复核或重试补入{" "}
                  {e.recovered} 条 · 过滤 {e.filtered} 条
                  {!!e.incomplete && <> · 详情待核对 {e.incomplete} 条</>}
                </small>
                {e.delivery && (
                  <div className="deliveryResult">{e.delivery}</div>
                )}
                {e.scan && (
                  <div>
                    <small>{scanSummary(e.scan)}</small>
                  </div>
                )}
                {e.uncovered && (
                  <div className="warn">
                    请在飞书核对 {coveragePeriod(e.uncovered)}{" "}
                    的消息，已超出回看范围。
                  </div>
                )}
              </div>
              {e.warning || e.uncovered ? (
                <IconAlertTriangle className="warn" />
              ) : (
                <IconCheck />
              )}
            </div>
          ))
        )}
      </div>
      {(hasLog || !!daily.length) && (
        <div className="reportNotes">
          <details className="reportHelp">
            <summary>收到 3 条消息，为什么只有 2 张卡片？</summary>
            <p>
              先按来源筛选，查看相邻几轮的「计入」。如果共计入 3
              条，同一会话的多条消息可能合并成一张卡片。投递次数还包括日历卡片。
            </p>
            <p>
              如果只计入 2
              条，查看「续查与补入」。还有后续页或仍待处理时，请等下一轮。新候选需要核对详情，重复次数可能跨轮出现，补入已包含在计入条数内。
            </p>
            <p>
              仍有差异时，请核对飞书原会话、过滤规则、会议模式和免打扰。已开启近期私聊复核的方向，可在「重点与复核」只读检查最近
              5 分钟。搜索从未返回的会话可能漏查。
            </p>
          </details>
          <small>
            记录类型只筛选每来源最近 100 条明细。下载日志另含本次运行近 24 小时按 UTC 小时、接收方分列的计数，可查看详情滚动后、跨窗口的总数。补入已计入消息，跳过重复不表示重复发卡，超出回看记录新增时长。日志用账号字母，不含正文和密钥。
          </small>
        </div>
      )}
    </div>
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
