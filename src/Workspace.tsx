import { Help } from "./Guide";
import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  IconShieldHalf,
  IconCalendarTime,
  IconCopy,
  IconCheck,
  IconArrowRight,
  IconSparkles,
} from "@tabler/icons-react";
import { type Props, type Prefs, can } from "./Automation";
import { letter, type Account, type Action } from "./model";
import { Brief, type Entry } from "./Brief";
import { Assistant } from "./Assistant";
const calendar = ["calendar:calendar:read", "calendar:calendar.event:read"];
const bot = "im:message:send_as_bot";
type Copy = (s: string) => void;
const localTime = (n: number) =>
  new Date(n).toLocaleTimeString("zh-CN", {
    hour: "2-digit",
    minute: "2-digit",
    hour12: false,
  });
export function WorkBar({ control, slots }: Pick<Props, "control" | "slots">) {
  const { panel: p, edit, working } = control;
  const on = p.meeting > Date.now();
  const [, update] = useState(0);
  useEffect(() => {
    if (on) {
      const id = setInterval(() => update((x) => x + 1), 10000);
      return () => clearInterval(id);
    }
  }, [on]);
  return (
    <div className="panel6 tools6">
      <label>
        工作账号
        <select
          disabled={working}
          aria-label="工作账号"
          value={p.work ?? 10}
          onChange={(e) =>
            edit("work", 0, undefined, undefined, +e.target.value)
          }
        >
          <option value={10}>按各方向设置</option>
          {slots.map((s, k) => (
            <option
              key={k}
              value={k}
              disabled={
                !s?.verified ||
                !p.rules.some((r, i) => r.enabled && can(i, r, k))
              }
            >
              我在用 {letter(k)} · {p.aliases[k] || s?.name || "未连接"}
            </option>
          ))}
        </select>
      </label>
      <label>
        {on ? "会议至 " + localTime(p.meeting) : "会议模式"}
        <select
          aria-label="会议模式"
          value={on ? "on" : "0"}
          disabled={working}
          onChange={(e) =>
            edit("meeting", 0, undefined, undefined, +e.target.value)
          }
        >
          {on && <option value="on">普通消息暂缓</option>}
          <option value="0">{on ? "结束并汇总" : "关闭"}</option>
          {[15, 30, 60].map((n) => (
            <option key={n} value={n}>
              {n} 分钟
            </option>
          ))}
        </select>
      </label>
      <button
        className="outline"
        onClick={() => edit("shield", 0, undefined, undefined, 1)}
        disabled={working}
      >
        <IconShieldHalf />
        共享屏幕保护
      </button>
      <small>
        {on
          ? "会中仅即时推送重点消息和日历。会后复核后汇总。"
          : "工作账号只接收已允许的方向。会议模式暂缓普通消息，屏幕保护隐藏界面和新提醒的正文。"}
      </small>
    </div>
  );
}
export function Setup({ scopes, copy }: { scopes: string[]; copy: Copy }) {
  const [cal, set] = useState(false);
  const raw = JSON.stringify(
    {
      scopes: { tenant: [bot], user: cal ? [...scopes, ...calendar] : scopes },
    },
    null,
    2,
  );
  return (
    <div className="wizard6">
      <h2>3　导入权限并发布</h2>
      <p>
        到「权限管理 → 批量导入/导出」粘贴
        JSON。核对权限并发布，管理员批准后即可连接。
      </p>
      <div className="chooser">
        <label>
          <input
            type="checkbox"
            checked={cal}
            onChange={(e) => set(e.target.checked)}
          />
          包含只读日历
        </label>
        <button className="primary" onClick={() => copy(raw)}>
          <IconCopy />
          复制权限 JSON
        </button>
      </div>
      <details>
        <summary>查看 {cal ? 8 : 6} 项权限</summary>
        <pre>{raw}</pre>
      </details>
    </div>
  );
}
export function Trust({
  x,
  k,
  run,
  ask,
  scopes,
}: {
  x: Account;
  k: number;
  run: (q: Action, msg: string) => Promise<void>;
  ask: Props["ask"];
  scopes: string[];
}) {
  const days = x.trust?.days ?? 0;
  const [n, set] = useState([0, -1, 7, 30, 90].includes(days) ? days : -2),
    [custom, v] = useState(days > 0 ? days : 180);
  const val = n === -2 ? custom : n;
  const missing = [...scopes, bot, ...(x.calendar ? calendar : [])].filter(
    (t) => !x.scopes?.includes(t),
  );
  const policy = (d: number) =>
    d === -1 ? "每次启动" : d === 0 ? "仅首次验证" : "每 " + d + " 天";
  return (
    <details className="trust">
      <summary>接收验证 · {policy(days)}　与权限检查</summary>
      <div className="chooser">
        <select
          value={n}
          aria-label={"验证频率 " + letter(k)}
          onChange={(e) => set(+e.target.value)}
        >
          {[0, -1, 7, 30, 90].map((d) => (
            <option value={d} key={d}>
              {policy(d)}
            </option>
          ))}
          <option value={-2}>自定义天数</option>
        </select>
        {n === -2 && (
          <input
            aria-label="自定义天数"
            type="number"
            min={1}
            max={3650}
            value={custom}
            onChange={(e) => v(+e.target.value)}
          />
        )}
        <button
          className="outline"
          disabled={
            val === days ||
            !Number.isInteger(val) ||
            val > 3650 ||
            (n === -2 && val < 1)
          }
          onClick={() =>
            ask(
              "修改账号 " + letter(k) + " 的接收验证？",
              policy(val) +
                "。仅影响机器人的 6 位码。已过期或被撤销的信任不会恢复。",
              "应用周期",
              () =>
                run({ op: "trust", index: k, days: val }, "已更新验证周期。"),
            )
          }
        >
          应用周期
        </button>
        {x.verified && (
          <button
            className="link"
            onClick={() =>
              ask(
                "撤销本机接收信任？",
                "仅暂停当前发往该账号的方向。重新验证后手动恢复。",
                "撤销信任",
                () => run({ op: "revoke", index: k }, "已撤销本机接收信任。"),
              )
            }
          >
            撤销信任
          </button>
        )}
      </div>
      <p>
        此周期只管机器人 6 位码。按天时从上次验证开始计算。
        {n === -2 && "请输入 1–3650 的整数天数。"}
        账号确认后自动记住，飞书仍可能要求重新授权。
      </p>
      {x.refresh_until && (
        <p
          className={
            x.refresh_until * 1000 - Date.now() < 86400000 ? "warn" : ""
          }
        >
          当前刷新凭据到期时间　
          {new Date(x.refresh_until * 1000).toLocaleString()}
        </p>
      )}
      <div className="chooser">
        <button
          className="link"
          onClick={() =>
            run({ op: "audit", index: k }, "已查询当前租户的应用授权。")
          }
        >
          检查应用权限
        </button>
        <button
          className="link"
          onClick={() =>
            run({ op: "reauth", index: k }, "已核对身份并更新授权。")
          }
        >
          重新授权此身份
        </button>
        {x.scopes && missing.length > 0 && (
          <button
            className="link"
            onClick={() =>
              ask(
                "向本企业管理员申请授权？",
                "飞书会提交当前应用待审核的权限。请先在开发者后台检查全部申请项。",
                "提交申请",
                () => run({ op: "apply", index: k }, "飞书已受理申请。"),
              )
            }
          >
            向管理员申请授权
          </button>
        )}
      </div>
      {x.scopes && (
        <p>
          {missing.length
            ? "租户授权清单未包含 " + missing.join("、")
            : "基础清单已匹配。"}{" "}
          仍需核验个人授权与数据范围。
        </p>
      )}
    </details>
  );
}
type Area = Props & { copy: Copy; page: number; choose: (i: number) => void };
export function Workspace(props: Area) {
  const { slots, control, page } = props;
  const [entries, update] = useState<Entry[]>([]);
  const [i, set] = useState(() =>
    Math.max(
      0,
      slots.findIndex((s) => s?.confirmed),
    ),
  );
  if (page === 10) return <Help go={props.go} />;
  if (page === 8) return <Planner {...props} />;
  if (!slots.some((s) => s?.confirmed))
    return (
      <button className="outline" onClick={() => props.go(0)}>
        先连接并确认账号 <IconArrowRight />
      </button>
    );
  return (
    <div className="suite">
      <div className="chooser">
        {slots.map(
          (s, k) =>
            s?.confirmed && (
              <button key={k} aria-pressed={k === i} onClick={() => set(k)}>
                {letter(k)}　{control.panel.aliases[k] || s.name}
              </button>
            ),
        )}
      </div>
      {page === 7 ? (
        <>
          <Brief entries={entries} update={update} copy={props.copy} />
          <Assistant key={i} {...props} index={i} entries={entries} update={update} />
        </>
      ) : (
        <Review key={i} {...props} i={i} />
      )}
    </div>
  );
}
function Review({ control, i, ask, choose, go }: Area & { i: number }) {
  const { panel: p, edit } = control,
    s = p.stats[i],
    r = p.rules[i];
  const pref = p.extras[i];
  const [keys, set] = useState(pref.keywords.join("，")),
    [people, select] = useState(pref.people),
    [urgent, at] = useState(pref.urgent_at);
  const [msg, note] = useState("");
  const [audit, report] = useState(""),
    [checking, check] = useState(false);
  async function reconcile(confirm?: string) {
    check(true);
    report("");
    try {
      const res = await invoke<{
        sent: number;
        tag: string;
        rooms: number;
        target: number;
        count: number;
        limited: boolean;
      }>("reconcile", { index: i, confirm });
      if (confirm) {
        report(
          res.sent
            ? "已受理 " + res.sent + " 条补入计数。"
            : "没有仍需补发的消息。",
        );
        void control.refresh();
        return;
      }
      const status =
        "核对了 " +
        res.rooms +
        " 个已知会话，发现 " +
        res.count +
        " 条待复核私聊。" +
        (res.limited ? "部分记录未覆盖。" : "");
      report(status);
      if (res.count)
        ask(
          "向账号 " + letter(res.target) + " 补发计数？",
          status +
            "仅向接收方本人发送一张计数卡。60 秒内确认，已处理或撤回项将跳过。",
          "复核并补发",
          () => reconcile(res.tag),
        );
    } catch (e) {
      report(String(e));
    } finally {
      check(false);
    }
  }
  const ids = [...new Set([...people, ...p.contacts[i]])];
  const now = new Date(),
    minute = now.getHours() * 60 + now.getMinutes();
  const quiet =
    r.quiet &&
    (r.quiet[0] < r.quiet[1]
      ? minute >= r.quiet[0] && minute < r.quiet[1]
      : minute >= r.quiet[0] || minute < r.quiet[1]);
  const blocked =
    p.paused[i] && r.verify
      ? "此方向已暂停。请到运行概览恢复转发。"
      : !r.enabled || !r.verify
        ? (r.enabled || p.paused[i] ? "请先关闭此方向以修改规则。" : "") +
          "在「自动转发」选择账号 " +
          letter(i) +
          "，展开「检查与提醒偏好」，勾选「复核近期私聊」并开启。"
        : p.work != null && !can(i, r, p.work)
          ? "当前工作账号未接收这个来源，请切回「按各方向设置」。"
          : p.meeting > Date.now()
            ? "请在会议结束后复核。"
            : quiet
              ? "请在免打扰时段结束后复核。"
              : "";
  async function save() {
    const prefs: Prefs = {
      keywords: Array.from(
        new Set(
          keys
            .split(/[,，\n]/)
            .map((x) => x.trim())
            .filter(Boolean),
        ),
      ),
      people,
      urgent_at: urgent,
    };
    note("");
    if (await edit("prefs", i, undefined, undefined, undefined, prefs))
      note("账号 " + letter(i) + " 的重点规则已应用。");
  }
  return (
    <>
      <div className="panel6">
        <div className="row">
          <h2 className="grow">投递核对</h2>
          <button
            className="outline"
            disabled={checking || !!blocked || control.working}
            onClick={() => reconcile()}
          >
            {checking ? "正在核对…" : "只读复核 5 分钟"}
          </button>
          <button
            className="outline"
            disabled={checking || !!blocked || control.working}
            onClick={async () => {
              report("");
              if (await edit("check_now", i))
                report("已请求提前检查，命中时按原规则推送。");
            }}
          >
            立即检查并按规则提醒
          </button>
        </div>
        {blocked && (
          <div className="reviewReason">
            <span>{blocked}</span>
            {p.paused[i] && r.verify ? (
              <button className="link" onClick={() => go(5)}>
                运行概览 <IconArrowRight />
              </button>
            ) : !r.enabled || !r.verify ? (
              <button
                className="link"
                onClick={() => {
                  choose(i);
                  go(3);
                }}
              >
                设置复核 <IconArrowRight />
              </button>
            ) : p.work != null && !can(i, r, p.work) ? (
              <button className="link" onClick={() => go(5)}>
                运行概览 <IconArrowRight />
              </button>
            ) : null}
          </div>
        )}
        <div className="numbers">
          {[
            ["已计入消息", s.messages],
            ["复核或重试补入", s.recovered],
            ["已受理卡片", s.sent],
            ["已过滤", s.filtered],
            ["检查异常", s.errors],
          ].map(([k, v]) => (
            <div key={k}>
              <small>{k}</small>
              <b>{v}</b>
            </div>
          ))}
        </div>
        <p className={s.warning ? "warn" : ""}>
          {s.message} {s.gap ? "曾有未覆盖的时间段。" : ""}
        </p>
        <p>
          只读复核最多查看 3
          个已识别会话，确认后才补发计数。立即检查会按规则发出提醒。两者均需先开启近期私聊复核。实际总数未知，搜索未返回的会话仍可能漏报。
          {audit && <strong role="status"> {audit}</strong>}
        </p>
      </div>
      <div className="panel6">
        <h2>重点提醒</h2>
        {!r.enabled && (
          <p>可以先设置重点条件，开启这个来源的转发方向后生效。</p>
        )}
        <p>
          在本机匹配。命中时用红色卡片标记，会议期间即时推送。暂停与免打扰仍然优先。
        </p>
        <label>
          关键词
          <input
            value={keys}
            onChange={(e) => {
              set(e.target.value);
              note("");
            }}
            placeholder="例如　紧急，审批，今天截止"
          />
        </label>
        <small>逗号分隔，最多 20 项。不把关键词清单传给模型。</small>
        <div className="chooser">
          <label>
            <input
              type="checkbox"
              checked={urgent}
              onChange={(e) => {
                at(e.target.checked);
                note("");
              }}
            />
            已确认群内的直接 @我
          </label>
        </div>
        <h3>已识别的私聊联系人</h3>
        {!ids.length ? (
          <p>本次运行首次识别真人私聊后可选。按发送者标识尾号显示。</p>
        ) : (
          <div className="chooser">
            {ids.map((id) => (
              <label key={id}>
                <input
                  type="checkbox"
                  checked={people.includes(id)}
                  onChange={(e) => {
                    note("");
                    select(
                      e.target.checked
                        ? [...people, id]
                        : people.filter((x) => x !== id),
                    );
                  }}
                />
                尾号 {id.slice(-8)}
              </label>
            ))}
          </div>
        )}
        <button className="primary" onClick={save} disabled={control.working}>
          应用重点规则
        </button>{" "}
        <small role="status">{!control.problem && msg}</small>
      </div>
    </>
  );
}
type Block = [number, number, number];
export function free(
  rows: Block[],
  lo: number,
  hi: number,
  length: number,
  buffer: number,
) {
  let t = lo;
  const result: number[][] = [];
  for (const [, start, end] of [...rows]
    .sort((a, b) => a[1] - b[1])
    .concat([[0, hi + buffer, hi]])) {
    if (start - buffer - t >= length) result.push([t, start - buffer]);
    t = Math.max(t, end + buffer);
  }
  return result.slice(0, 3);
}
function Planner({ slots, control, copy, go }: Area) {
  const [indices, pick] = useState(() =>
    slots.flatMap((s, k) => (s?.calendar ? [k] : [])),
  );
  const [length, minutes] = useState(30),
    [gap, buffer] = useState(false),
    [day, tomorrow] = useState(0);
  const [res, set] = useState<{
      rows: Block[];
      lo: number;
      hi: number;
      at: number;
    } | null>(null),
    [busy, load] = useState(false),
    [err, error] = useState("");
  const [, redraw] = useState(0);
  useEffect(() => {
    const id = setInterval(() => redraw((n) => n + 1), 10000);
    return () => clearInterval(id);
  }, []);
  async function query() {
    load(true);
    error("");
    set(null);
    const start = new Date();
    start.setDate(start.getDate() + day);
    start.setHours(9, 0, 0, 0);
    const end = new Date(start);
    end.setHours(18);
    const lo = start.getTime() / 1000,
      hi = end.getTime() / 1000;
    try {
      const rows = await invoke<Block[]>("availability", { indices, lo, hi });
      set({ lo, hi, rows, at: Date.now() });
    } catch (e) {
      error(String(e));
    } finally {
      load(false);
    }
  }
  const stale = !!res && Date.now() - res.at >= 180000;
  const times =
    res && !stale
      ? free(
          res.rows,
          Math.max(res.lo, Math.ceil(Date.now() / 300000) * 300),
          res.hi,
          length * 60,
          gap ? 600 : 0,
        )
      : [];
  const fmt = (n: number) => localTime(n * 1000);
  const names = (i: number) => control.panel.aliases[i] || slots[i]?.name;
  return (
    <div className="suite">
      <div className="panel6">
        <h2>选择主日历</h2>
        <p>
          点「查找空档」读取一次忙闲时间，包含待确认的忙碌日程。结果只在本机显示，不开启转发。
        </p>
        <fieldset disabled={busy}>
          <div className="chooser">
            {slots.map((x, k) => (
              <label key={k}>
                <input
                  type="checkbox"
                  disabled={!x?.calendar}
                  checked={indices.includes(k)}
                  onChange={(e) => {
                    set(null);
                    pick(
                      e.target.checked
                        ? [...indices, k]
                        : indices.filter((i) => i !== k),
                    );
                  }}
                />
                {letter(k)} · {names(k) || "未连接"}
                {!x?.calendar && "（未授权）"}
              </label>
            ))}
          </div>
          <div className="chooser">
            <select
              aria-label="工作日"
              value={day}
              onChange={(e) => {
                tomorrow(+e.target.value);
                set(null);
              }}
            >
              <option value={0}>今天 09:00–18:00</option>
              <option value={1}>明天 09:00–18:00</option>
            </select>
            <select
              aria-label="空档长度"
              value={length}
              onChange={(e) => minutes(+e.target.value)}
            >
              {[30, 45, 60].map((n) => (
                <option key={n} value={n}>
                  至少 {n} 分钟
                </option>
              ))}
            </select>
            <label>
              <input
                type="checkbox"
                checked={gap}
                onChange={(e) => buffer(e.target.checked)}
              />
              会前后留 10 分钟
            </label>
            <button
              className="primary"
              disabled={!indices.length}
              onClick={query}
            >
              <IconCalendarTime />
              {busy ? "正在读取…" : "查找空档"}
            </button>
          </div>
        </fieldset>
        {!indices.length &&
          (slots.some((x) => x?.calendar) ? (
            <p role="status">
              请至少勾选一个日历。选择多个账号可找出共同空档。
            </p>
          ) : (
            <p>
              请先在账号连接中授权要比较的主日历。
              <button className="link" onClick={() => go(0)}>
                授权只读日历
              </button>
            </p>
          ))}
        {err && <p className="warn">{err} 空档未确认。</p>}
      </div>
      {res && (
        <div className="panel6">
          <h2>忙闲对照</h2>
          <p>
            {new Date(res.lo * 1000).toLocaleDateString()} ·
            色块为忙碌时段，空白为空闲。按本机时间展示，结果保留 3 分钟。
          </p>
          <div className="timeline">
            <div></div>
            <div className="ticks">
              {[9, 12, 15, 18].map((h) => (
                <small key={h}>{h}:00</small>
              ))}
            </div>
            {indices.map((i) => (
              <div className="calrow" key={i}>
                <span>
                  {letter(i)} · {names(i)}
                </span>
                <div
                  className="track"
                  role="img"
                  aria-label={
                    letter(i) +
                    " 的忙碌时段 " +
                    (res.rows
                      .filter(([k]) => i === k)
                      .map(([, s, e]) => fmt(s) + " 至 " + fmt(e))
                      .join("、") || "无")
                  }
                >
                  {res.rows
                    .filter((x) => x[0] === i)
                    .map(([, s, e], k) => (
                      <div
                        className={"block6 c" + (i % 3)}
                        key={k}
                        title={fmt(s) + " – " + fmt(e)}
                        style={{
                          left: (100 * (s - res.lo)) / (res.hi - res.lo) + "%",
                          width: (100 * (e - s)) / (res.hi - res.lo) + "%",
                        }}
                      />
                    ))}
                </div>
              </div>
            ))}
          </div>
          <p>
            {res.rows.some(([i, s, e]) =>
              res.rows.some(([j, a, b]) => i !== j && a < e && s < b),
            )
              ? "存在跨账号重叠，可能为同一场会议。"
              : "未发现跨账号重叠。"}
          </p>
          <h3>可用时段 · 本机时间</h3>
          {stale ? (
            <p className="warn">结果已超过 3 分钟，请重新查询。</p>
          ) : times.length ? (
            times.map(([s, e]) => (
              <div className="row free6" key={s}>
                <b className="grow">
                  {fmt(s)} – {fmt(e)}
                </b>
                <small>{Math.floor((e - s) / 60)} 分钟</small>
                <button
                  className="link"
                  onClick={() =>
                    copy(
                      new Date(s * 1000).toLocaleDateString() +
                        " " +
                        fmt(s) +
                        " – " +
                        fmt(e) +
                        " " +
                        Intl.DateTimeFormat().resolvedOptions().timeZone,
                    )
                  }
                >
                  <IconCopy />
                  复制时间
                </button>
              </div>
            ))
          ) : (
            <p>所选工作时段内没有足够长的空档。</p>
          )}
        </div>
      )}
    </div>
  );
}
