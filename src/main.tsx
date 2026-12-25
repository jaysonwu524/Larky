import React, { useState, useEffect, useRef } from "react";
import { createRoot } from "react-dom/client";
import { invoke, isTauri } from "@tauri-apps/api/core";
import {
  IconUsers,
  IconPlayerStop,
  IconArrowsRightLeft,
  IconListCheck,
  IconArrowLeft,
  IconArrowRight,
  IconCopy,
  IconCircleCheck,
  IconArrowUpRight,
  IconX,
  IconSend,
  IconAlertCircle,
  IconMessage2,
  IconDeviceDesktop,
  IconShieldCheck,
  IconLoader2,
} from "@tabler/icons-react";
import { type Action, type Slots } from "./model";
import "./style.css";
import { Automation, Settings, usePanel, can, type Rule } from "./Automation";
import { Home, Activity, LocalCheck } from "./Home";
import {
  IconAdjustments,
  IconSettings,
  IconLayoutDashboard,
  IconHistory,
} from "@tabler/icons-react";
import { labels, descriptions, PageGuide } from "./Guide";
import "./experience.css";
import { Accounts } from "./Accounts";
import "./simple.css";
import "./flow.css";
import "./connection.css";
import "./rules.css";
import "./tools.css";
import "./finish.css";
// Keep desktop and tray page identifiers stable when regrouping navigation.
const mainPages = [5, 0, 8, 7];
const supportPages = [6, 4, 10];
const relatedPages: Partial<Record<number, number[]>> = {
  5: [3],
  0: [2, 1],
  1: [2],
  3: [9],
  6: [9],
};
const sectionFor = (page: number) => page === 1 || page === 2 ? 0 : page === 3 || page === 9 ? 5 : page;
const icons = [
  IconUsers,
  IconArrowsRightLeft,
  IconListCheck,
  IconAdjustments,
  IconSettings,
  IconLayoutDashboard,
  IconHistory,
  IconSparkles,
  IconCalendarTime,
  IconListDetails,
  IconBook,
];
const redirect = "http://127.0.0.1:17653/oauth/callback";
const scopes = [
  "offline_access",
  "search:message",
  "im:message:readonly",
  "im:message.p2p_msg:get_as_user",
  "im:message.group_msg:get_as_user",
];
const native = isTauri();
import { letter } from "./model";
import { useUpdates } from "./Updates";
import { Inspect, validAppId, validateConnection } from "./Inspect";
import { Workspace, Setup, bot } from "./Workspace";
import {
  IconSparkles,
  IconCalendarTime,
  IconBook,
  IconListDetails,
} from "@tabler/icons-react";
function Badge({ i }: { i: number }) {
  return <span className={"badge " + (i ? "b" : "a")}>{letter(i)}</span>;
}
type Modal = { title: string; body: string; label: string; go: () => void };
function App() {
  const [slots, setSlots] = useState<Slots>([null, null]);
  const [summarySource, setSummarySource] = useState<number | null>(null);
  const [chosen, setChosen] = useState<number | null>(null);
  const [page, setPage] = useState(0),
    [i, select] = useState(0),
    [busy, setBusy] = useState(""),
    [note, setNote] = useState(""),
    [error, setError] = useState("");
  const [prepared, setPrepared] = useState<(string | null)[]>([null, null]);
  const [connecting, connect] = useState<number | null>(null),
    [modal, setModal] = useState<Modal | null>(null);
  const [group, setGroup] = useState(false),
    [keyword, setKeyword] = useState(false),
    [external, setExternal] = useState(false);
  const dialog = useRef<HTMLDialogElement>(null),
    lock = useRef(false);
  const drafts = useRef<Record<number, Rule>>({});
  const [suggestion, suggest] = useState<number | null>(null);
  const groupIntent = useRef<boolean | null>(null);
  const [testDest, setTestDest] = useState<number | null>(null);
  const target =
    testDest != null && testDest !== i && testDest < slots.length
      ? testDest
      : i === 0
        ? 1
        : 0;
  const from = slots[i],
    to = slots[target],
    trial = from?.trial,
    res = trial?.result;
  const ctl = usePanel(slots);
  const updates = useUpdates();
  const returnAccount = useRef<number | null>(null);
  // Only valid application IDs survive a failed login or a trip to the guide.
  const appDrafts = useRef<Record<number, string>>({});
  useEffect(() => {
    if (ctl.panel.trusted)
      setSlots((old) =>
        old.map((x, k) =>
          x
            ? {
                ...x,
                verified: !!ctl.panel.trusted?.[k],
                renewable: ctl.panel.refresh?.[k]?.[0] ?? x.renewable,
                refresh_until: ctl.panel.refresh?.[k]
                  ? ctl.panel.refresh[k][1]
                  : x.refresh_until,
              }
            : null,
        ),
      );
  }, [ctl.panel.trusted?.join(), ctl.panel.refresh?.join()]);
  const running = ctl.panel.rules.some((r) => r.enabled);
  const waitingForSwitch = running && ctl.panel.work != null && !ctl.panel.rules.some((r,k)=>r.enabled && can(k,r,ctl.panel.work!));
  const ready = slots.filter((s) => s?.confirmed && s.renewable).length >= 2;
  const started = running || ctl.panel.paused.some(Boolean);
  const initialView = useRef(true);
  const [accountsLoaded, setAccountsLoaded] = useState(false);
  useEffect(() => {
    if (!initialView.current || !accountsLoaded || !ctl.panel.trusted) return;
    initialView.current = false;
    if (started || ready) setPage(5);
  }, [started, ready, accountsLoaded, ctl.panel.trusted]);
  const needsAccounts = !started && !ready;
  const needsAttention = !!(
    ctl.problem ||
    ctl.panel.error ||
    ctl.panel.stats.some((s) => s.warning)
  );
  const notice = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (error || ctl.problem)
      notice.current?.scrollIntoView({ block: "nearest" });
  }, [error, ctl.problem]);
  useEffect(() => {
    if (!note) return;
    const timer = setTimeout(() => setNote(""), 5200);
    return () => clearTimeout(timer);
  }, [note]);
  function jumpToAccount(k: number, purpose?: "calendar") {
    const options = purpose === "calendar";
    change(0);
    if (options)
      requestAnimationFrame(() => {
        const d = document.querySelector<HTMLDetailsElement>(
          "#account-" + k + " .accountOptions",
        );
        if (d) d.open = true;
      });
    requestAnimationFrame(() =>
      document.getElementById("account-" + k)?.focus(),
    );
  }
  function clear() {
    setError("");
    setNote("");
  }
  function change(p: number) {
    clear();
    if (p !== 7) setSummarySource(null);
    if (p !== 3) suggest(null);
    if (p !== 2) returnAccount.current = null;
    if (p !== 1) groupIntent.current = null;
    setPage(p);
    initialView.current = false;
    requestAnimationFrame(() =>
      document
        .querySelector<HTMLElement>("main h1")
        ?.focus({ preventScroll: true }),
    );
    window.scrollTo(0, 0);
  }
  function direction(k: number) {
    clear();
    groupIntent.current = null;
    setTestDest(null);
    suggest(null);
    select(k);
    setGroup(slots[k]?.trial?.group || false);
    setKeyword(slots[k]?.trial?.keyword || false);
    setExternal(slots[k]?.trial?.external || false);
  }
  function acceptSlots(next: Slots) {
    setSlots(next);
    if (i >= next.length || (slots[i] && !next[i])) {
      const k = i >= next.length ? 0 : i;
      select(k);
      setGroup(!!next[k]?.trial?.group);
      setKeyword(!!next[k]?.trial?.keyword);
      setExternal(!!next[k]?.trial?.external);
      setTestDest(null);
    } else if (testDest != null && !next[testDest]) setTestDest(null);
  }
  async function run(q: Action, msg: string) {
    if (lock.current) return;
    lock.current = true;
    clear();
    setBusy(q.op);
    try {
      const next = await invoke<Slots>("operate", { input: q });
      if (q.op === "disconnect" || q.op === "connect") {
        drafts.current = {};
        delete appDrafts.current[q.index];
      }
      acceptSlots(next);
      if (q.op === "status") setAccountsLoaded(true);
      void ctl.refresh();
      if (q.op === "connect" || q.op === "disconnect")
        setPrepared((prev) => prev.map((v, k) => (q.index === k ? null : v)));
      if (msg) setNote(msg);
      if (q.op === "connect" || q.op === "confirm")
        requestAnimationFrame(() => {
          if (q.op === "confirm" && next.length === 2 && next.every(x => x?.confirmed && x.renewable)) {
            window.scrollTo(0, 0);
            document.querySelector<HTMLButtonElement>(".quickStart .primary")?.focus({preventScroll: true});
            return;
          }
          const card = document.getElementById("account-" + q.index);
          card?.scrollIntoView({ block: "nearest" });
        });
    } catch (e) {
      setError(String(e));
      void ctl.refresh();
      try {
        acceptSlots(
          await invoke<Slots>("operate", {
            input: { op: "status", index: 0 },
          }),
        );
      } catch {
        /* Keep current view if the backend is busy. */
      }
    } finally {
      setBusy("");
      lock.current = false;
    }
  }
  useEffect(() => {
    if (native)
      void invoke<(string | null)[]>("prepared_apps")
        .then((pair) => {
          if (
            Array.isArray(pair) &&
            pair.length === 2 &&
            pair.every((x) => x === null || typeof x === "string")
          )
            setPrepared(pair);
        })
        .then(() => run({ op: "status", index: 0 }, ""))
        .catch((e) => setError(String(e)));
  }, []);
  useEffect(() => {
    if (connecting !== null || modal) {
      if (!dialog.current?.open) dialog.current?.showModal();
    } else dialog.current?.close();
  }, [connecting, modal]);
  useEffect(() => {
    if (!native) return;
    function navigate(event: Event) {
      const [page, k, failed] = (
        event as CustomEvent<[number, number, boolean]>
      ).detail;
      if (
        busy ||
        modal ||
        connecting !== null ||
        ctl.working ||
        document.querySelector("dialog[open]")
      )
        return;
      if (page === 3) direction(k);
      change(page);
      if (failed)
        setError("快捷操作未完成，请检查登录启动、账号授权和保存状态。");
      void ctl.refresh();
    }
    window.addEventListener("bridge:navigate", navigate);
    return () => window.removeEventListener("bridge:navigate", navigate);
  });
  useEffect(() => {
    if (ctl.panel.protected) {
      appDrafts.current = {};
      close();
      clear();
    }
  }, [ctl.panel.protected]);
  function close() {
    connect(null);
    setModal(null);
  }
  function copy(text: string) {
    if (!navigator.clipboard) {
      setError("请选中文字后手动复制。");
      return;
    }
    clear();
    navigator.clipboard
      .writeText(text)
      .then(() => setNote("已复制到剪贴板。"))
      .catch(() => setError("请选中文字后手动复制。"));
  }
  function confirm(title: string, body: string, label: string, go: () => void) {
    setModal({ title, body, label, go });
  }
  function preflight(k: number) {
    const x = slots[k];
    if (!x?.confirmed || !x.renewable) return;
    confirm(
      "检查接收账号 " + letter(k) + " 的机器人？",
      "查询发送权限，通过后只向 " + (ctl.panel.aliases[k] || x.name) +
        "（尾号 " + x.suffix + "）本人私发一张测试卡。卡片不含聊天内容，不会开启转发。",
      "发送一张测试卡",
      () => run({ op: "preflight", index: k }, "飞书已受理测试卡，请查看对应账号的机器人会话。"),
    );
  }
  function relay() {
    if (!trial || !res || !to) return;
    confirm(
      "确认发送一条测试提醒",
      [
        letter(i) + " → " + letter(target) + "　" + to.name + " · " + to.suffix,
        "Larky 联调 · 账号 " + letter(i),
        "匹配 " +
          (res.at + res.dm) +
          " 条" +
          (trial.group ? "群内 @我" : "私聊") +
          "测试消息。",
        "只发送以上计数，不含聊天正文。",
      ].join("\n"),
      "确认发送",
      () =>
        run(
          { op: "relay", index: i, target, marker: trial.marker },
          "目标机器人已受理，请在接收账号核对。",
        ),
    );
  }
  function returnToAccounts() {
    const account = returnAccount.current;
    change(0);
    if (account !== null && !slots[account]) connect(account);
  }
  function auth(e: React.FormEvent<HTMLFormElement>) {
    e.preventDefault();
    if (connecting === null || !validateConnection(e.currentTarget)) return;
    const form = new FormData(e.currentTarget);
    appDrafts.current[connecting] = String(form.get("app")).trim();
    e.currentTarget.reset();
    close();
    void run(
      {
        op: "connect",
        index: connecting,
        app: String(form.get("app")).trim(),
        secret: String(form.get("secret")).trim(),
      },
      "已返回登录身份，请先核对姓名和标识。",
    );
  }
  const section = sectionFor(page);
  const backPage = page === 9 ? 3 : section;
  const navItem = (k: number) => {
    const I = icons[k];
    return (
      <button
        key={k}
        disabled={!!busy}
        aria-current={page === k ? "page" : section === k ? "location" : undefined}
        className={section === k ? "active" : ""}
        onClick={() => change(k)}
      >
        <I />
        {labels[k]}
      </button>
    );
  };
  return (
    <div className="window">
      <aside>
        <div className="brand">
          <img className="logo" src="/larky.svg" alt="" />
          Larky
        </div>
        <nav aria-label="主导航">
          {mainPages.map(navItem)}
        </nav>
        <div className="foot">
          {started ? (
            <button
              className="stopAll"
              disabled={ctl.working || !!busy}
              onClick={() =>
                confirm(
                  "关闭全部转发方向？",
                  "保留所有规则，关闭后可在「运行概览」重新开启。临时停用可选「暂停转发」。",
                  "全部关闭",
                  async () => { if (await ctl.edit("pause")) change(5); },
                )
              }
            >
              <IconPlayerStop />停止全部转发
            </button>
          ) : ready && page !== 5 && page !== 3 && (page !== 0 || slots.length > 2) && !ctl.panel.protected && (
            <button className="outline startAll" onClick={() => change(5)}>开启转发 <IconArrowRight /></button>
          )}
          <nav aria-label="记录、设置与帮助">{supportPages.map(navItem)}</nav>
          <div className="version">
            <IconDeviceDesktop />
            {updates.tag ? <button className="link" disabled={!!busy} onClick={() => change(4)}>新版 {updates.tag}</button> : "桌面版 · 0.9.13"}
          </div>
        </div>
      </aside>
      <main className={page === 5 ? "overviewPage" : undefined}>
        <header>
          <div>
            <div className="pageHeading">
              <h1 tabIndex={-1}>{labels[page]}</h1>
              {!ctl.panel.protected && relatedPages[page]?.map(k => {
                if (page === 0 && slots.every(x => !x) && !prepared.every(Boolean)) return null;
                const Icon = icons[k];
                return <button key={k} className="pageAction" disabled={!!busy} onClick={() => change(k)}>
                  <Icon />{labels[k]}
                </button>;
              })}
              {!ctl.panel.protected && section !== page && (
                <button className="pageAction" disabled={!!busy} onClick={page === 2 ? returnToAccounts : () => change(backPage)}>
                  <IconArrowLeft />返回{labels[backPage]}
                </button>
              )}
            </div>
            {page !== 5 && <p>{descriptions[page]}</p>}
          </div>
          <div className="headerTools">
            {page !== 10 && !ctl.panel.protected && (
              <PageGuide key={page} page={page} />
            )}
            <span
              role="status"
              className={
                "mode " + (needsAttention ? "amber" : running && !waitingForSwitch ? "" : "idle")
              }
            >
              <i />
              {needsAttention
                ? "需要关注"
                : waitingForSwitch ? "待切换" : running
                  ? "转发中"
                  : ctl.panel.paused.some(Boolean)
                    ? "已暂停"
                    : "转发已关闭"}
            </span>
          </div>
        </header>
        <div ref={notice}>
          {(ctl.problem || ctl.panel.error) && (
            <div className="banner bad" role="alert">
              {ctl.problem || ctl.panel.error}
              {ctl.panel.error && page !== 4 && <button className="link" onClick={()=>change(4)}>处理本机连接</button>}
            </div>
          )}
          {ctl.activating && <div role="status" className="banner progressNotice">
            <IconLoader2 className="spin" />正在检查机器人发送权限…
          </div>}
          {busy && (
            <div role="status" className="banner progressNotice">
              <IconLoader2 className="spin" />
              {busy === "connect" || busy === "calendar" || busy === "reauth"
                ? "请在系统浏览器完成飞书授权，5 分钟内有效。"
                : "正在处理，请稍候…"}
              {(busy === "connect" ||
                busy === "calendar" ||
                busy === "reauth") && (
                <button onClick={() => invoke("cancel_login")}>取消授权</button>
              )}
            </div>
          )}
          {!ctl.panel.protected && (error || note) && (
            <div
              role={error ? "alert" : "status"}
              className={"banner " + (error ? "bad" : "success feedback")}
            >
              {error ? <IconAlertCircle /> : <IconCircleCheck />}
              {error || note}
              <button aria-label="关闭提示" onClick={clear}>
                <IconX />
              </button>
            </div>
          )}
        </div>
        {ctl.panel.protected && (
          <div className="banner row">
            共享屏幕保护中 · 新提醒仅计数和时间
            <button
              className="outline"
              onClick={() => ctl.edit("shield", 0, undefined, undefined, 0)}
            >
              解除保护
            </button>
          </div>
        )}
        <fieldset disabled={!!busy}>
          {!ctl.panel.protected && (
            <>
              {page >= 7 && (
                <Workspace
                  authorizeCalendar={k=>jumpToAccount(k,"calendar")}
                  summarySource={summarySource}
                  key={page === 7 ? JSON.stringify(slots.map(s =>
                    s?.confirmed ? [s.tenant, s.suffix, s.name] : null)) : page}
                  page={page}
                  choose={direction}
                  slots={slots}
                  ask={confirm}
                  go={change}
                  control={ctl}
                  copy={copy}
                />
              )}
              {needsAccounts && (page === 3 || page === 5) && (
                <section className="firstEmpty">
                  <div className="emptyRoute" aria-hidden="true">
                    <span> A </span><i/><img src="/larky.svg" alt="" width={56}/><i/><span> B </span>
                  </div>
                  <h2>{slots.some(x=>x?.confirmed) ? "还需确认另一个飞书账号" : "先连接两个飞书账号"}</h2>
                  <p>用常用账号接收另一个账号的新消息提醒。核对方向后再开启。</p>
                  <button className="primary" onClick={() => change(0)}>
                    去连接账号 <IconArrowRight />
                  </button>
                </section>
              )}
              {page === 5 && !needsAccounts && (
                <Home
                  summarize={(k) => { setSummarySource(k); change(7); }}
                  drafts={drafts.current}
                  control={ctl}
                  slots={slots}
                  ask={confirm}
                  go={change}
                  choose={direction}
                  account={jumpToAccount}
                  add={() => {
                    const free=slots.indexOf(null);
                    const k=free<0?slots.length:free;
                    if(free<0)setSlots([...slots,null]);
                    jumpToAccount(k);
                    connect(k);
                  }}
                />
              )}
              {page === 6 && (
                <Activity
                  control={ctl}
                  slots={slots}
                  ask={confirm}
                  go={change}
                  copy={copy}
                />
              )}
              {page === 1 && <LocalCheck native={native} />}
              {page === 3 && !needsAccounts && (
                <Automation
                  key={i}
                  i={i}
                  drafts={drafts.current}
                  testGroup={(outside) => {
                    groupIntent.current = outside;
                    setGroup(true);
                    setExternal(outside);
                    change(1);
                  }}
                  suggestion={suggestion}
                  select={direction}
                  account={jumpToAccount}
                  control={ctl}
                  slots={slots}
                  ask={confirm}
                  go={change}
                />
              )}
              {page === 4 && (
                <Settings
                  updates={updates}
                  restored={async () => { await run({ op:"status", index:0 }, "已读取本机连接。"); change(5); }}
                  control={ctl}
                  slots={slots}
                  ask={confirm}
                  go={change}
                />
              )}
              {page === 0 && (
                <Accounts
                  drafts={drafts.current}
                  chosen={chosen}
                  setChosen={setChosen}
                  slots={slots}
                  control={ctl}
                  ask={confirm}
                  go={change}
                  prepared={prepared}
                  scopes={scopes}
                  run={run}
                  connect={connect}
                  preflight={preflight}
                  add={() => {
                    const next = slots.length;
                    setSlots([...slots, null]);
                    jumpToAccount(next);
                  }}
                  customize={(source, target) => {
                    direction(source);
                    suggest(target);
                    change(3);
                  }}
                />
              )}
              {page === 1 && (
                <>
                  <div className="directions">
                    {slots.map((_, k) => (
                      <button
                        key={k}
                        aria-pressed={i === k}
                        onClick={() => direction(k)}
                      >
                        <Badge i={k} />
                        {ctl.panel.aliases[k] || "账号 " + letter(k)} <IconArrowRight />
                        <Badge i={k === i ? target : k === 0 ? 1 : 0} />
                        {ctl.panel.aliases[k === i ? target : k === 0 ? 1 : 0] || "账号 " + letter(k === i ? target : k === 0 ? 1 : 0)}
                      </button>
                    ))}
                  </div>
                  {slots.length > 2 && (
                    <label>
                      测试接收方
                      <select
                        value={target}
                        onChange={(e) => setTestDest(Number(e.target.value))}
                      >
                        {slots.map(
                          (x, k) =>
                            k !== i && (
                              <option key={k} value={k}>
                                {letter(k)} · {ctl.panel.aliases[k] || x?.name}
                              </option>
                            ),
                        )}
                      </select>
                    </label>
                  )}
                  {!from?.confirmed ? (
                    <div className="empty">
                      <IconUsers />
                      <h2>先连接来源账号 {letter(i)}</h2>
                      <p>只读检查只需一个已确认身份。</p>
                      <button className="outline" onClick={() => change(0)}>
                        管理连接
                      </button>
                    </div>
                  ) : (
                    <>
                      <div className="row section-heading">
                        <h2>1　准备测试消息</h2>
                        <button
                          className="outline"
                          onClick={() => {
                            setGroup(groupIntent.current !== null);
                            setKeyword(false);
                            setExternal(groupIntent.current === true);
                            void run({ op: "start", index: i }, "");
                          }}
                        >
                          {trial ? "重新生成" : "生成测试短语"}
                        </button>
                      </div>
                      {trial ? (
                        <>
                          <div className="phrase row">
                            <code>{trial.marker}</code>
                            <button onClick={() => copy(trial.marker)}>
                              <IconCopy />
                              复制
                            </button>
                            <small>
                              从{" "}
                              {new Date(trial.since).toLocaleTimeString(
                                "zh-CN",
                                {
                                  hour12: false,
                                },
                              )}{" "}
                              起 15 分钟有效
                            </small>
                          </div>
                          <p className="info">
                            请让来源或接收企业的另一位用户私聊发来短语。测群时，请在目标群直接 @你，空一格再发一次短语。外部群或外部成员需勾选下方外部范围，只匹配新发的纯文本。
                          </p>
                          <hr />
                          <h2>2　从账号 {letter(i)} 读取测试结果</h2>
                          <div className="row filters">
                            <select
                              aria-label="会话类型"
                              value={group ? "group" : "dm"}
                              onChange={(e) => {
                                const nextGroup = e.target.value === "group";
                                setGroup(nextGroup);
                                if (!nextGroup) setExternal(false);
                              }}
                            >
                              <option value="dm">真人私聊</option>
                              <option value="group">群内直接 @我</option>
                            </select>
                            <select
                              aria-label="搜索方式"
                              value={keyword ? "yes" : "no"}
                              onChange={(e) =>
                                setKeyword(e.target.value === "yes")
                              }
                            >
                              <option value="no">仅按时间搜索</option>
                              <option value="yes">按测试短语搜索</option>
                            </select>
                            {group && (
                              <label className="source inlineOption">
                                <input
                                  type="checkbox"
                                  checked={external}
                                  onChange={(e) => setExternal(e.target.checked)}
                                />
                                包含外部群 / 外部成员
                              </label>
                            )}
                            <button
                              className="primary"
                              disabled={trial.sent}
                              onClick={() =>
                                run(
                                  { op: "probe", index: i, target, group, keyword, external },
                                  "",
                                )
                              }
                            >
                              只读检查
                            </button>
                          </div>
                          <small>
                            本机最多核对 20
                            条候选详情。时间搜索用于验证新消息发现能力，短语搜索用于对照。
                          </small>
                          {res &&
                            trial.group === group &&
                            trial.keyword === keyword &&
                            !!trial.external === external && (
                              <>
                                <div className="result">
                                  <IconMessage2 />
                                  <div>
                                    <h3>
                                      检查 {res.checked} 条　·　匹配{" "}
                                      {res.at + res.dm} 条
                                      {res.partial ? "　·　结果不完整" : ""}
                                    </h3>
                                    <p>
                                      {res.partial
                                        ? "请缩短测试时间或改用短语搜索。"
                                        : res.at + res.dm
                                          ? "本次测试仅发送条数，不转发原文。"
                                          : "尚未匹配。可等待索引更新或改用另一搜索方式。"}
                                    </p>
                                  </div>
                                </div>
                                {group && res.at === 1 && !res.partial && (
                                  <button
                                    className="link"
                                    onClick={() => change(3)}
                                  >
                                    前往转发规则，确认账号 {letter(i)} 的{external ? "外部群" : "群"}范围
                                  </button>
                                )}
                                <div className="row">
                                  <div className="grow">
                                    <h2>
                                      3　由账号 {letter(target)}{" "}
                                      的机器人私发给本人
                                    </h2>
                                    <p>
                                      {to?.confirmed && to.renewable
                                        ? "只发送测试条数，不发送消息原文。"
                                        : "请先连接并确认接收身份。"}
                                    </p>
                                  </div>
                                  {to?.confirmed && to.renewable ? (
                                    <button
                                      className="primary"
                                      disabled={
                                        res.partial ||
                                        (!res.at && !res.dm) ||
                                        trial.sent
                                      }
                                      onClick={relay}
                                    >
                                      <IconSend />
                                      {trial.uncertain
                                        ? "请核对接收端"
                                        : trial.sent
                                          ? "已完成"
                                          : "预览提醒"}
                                    </button>
                                  ) : (
                                    <button
                                      className="outline"
                                      onClick={() =>
                                        jumpToAccount(target)
                                      }
                                    >
                                      连接账号
                                    </button>
                                  )}
                                </div>
                              </>
                            )}
                        </>
                      ) : (
                        <p className="info">
                          生成短语后再请同事发送。仅检查测试时间窗内的候选消息。
                        </p>
                      )}
                    </>
                  )}
                </>
              )}
              {page === 2 && (
                <>
                  <div className="setupSteps">
                    <h2>1　创建应用并启用机器人</h2>
                    <p>选对企业，创建企业自建应用。在「添加应用能力」中添加并启用「机器人」，让它能向你发送提醒卡片。</p>
                    <button
                      className="outline"
                      onClick={() =>
                        invoke("setup").catch((e) => setError(String(e)))
                      }
                    >
                      打开飞书开发者后台 <IconArrowUpRight />
                    </button>
                    <div className="step">
                      <h2>2　登记授权回调地址</h2>
                      <p>在「安全设置 → 重定向 URL」完整粘贴并保存，保留端口和路径。</p>
                      <Copy text={redirect} copy={copy} />
                    </div>
                    <div className="step">
                      <Setup scopes={scopes} copy={copy} />
                    </div>
                    <div className="step">
                      <h2>4　发布并连接</h2>
                      <p>在「版本管理与发布」创建版本，把自己加入可用范围。审批通过并发布后，到「凭证与基础信息」复制 App ID 和 App Secret。</p>
                    </div>
                  </div>
                  <div className="row">
                    <small className="grow">
                      密钥只在桌面应用内填写，不要发到聊天中。
                    </small>
                    <button className="primary" onClick={returnToAccounts}>
                      完成配置，去连接 <IconArrowRight />
                    </button>
                  </div>
                </>
              )}
            </>
          )}
          {ctl.panel.protected && (
            <div className="panel6">
              <h2>已隐藏本机内容</h2>
              <p>仅影响 Larky 的新提醒。已投递内容和其他应用仍可能显示。</p>
              {ctl.panel.rules.slice(0, slots.length).map((r, k) => (
                <p key={k}>
                  账号 {letter(k)}　已计入 {ctl.panel.stats[k].messages} 条
                </p>
              ))}
            </div>
          )}
        </fieldset>
      </main>
      <dialog ref={dialog} aria-labelledby="dialogTitle" onCancel={() => {
        if (connecting !== null) delete appDrafts.current[connecting];
        close();
      }}>
        {connecting !== null ? (
          <form onSubmit={auth} autoComplete="off" onInput={e => {
            const input = e.target;
            if (input instanceof HTMLInputElement) input.setCustomValidity("");
          }}>
            <h2 id="dialogTitle">连接账号 {letter(connecting)}</h2>
            <p>
              在飞书开放平台的「凭证与基础信息」复制这两项。授权时请核对企业和身份。
            </p>
            <label>
              App ID
              <input
                autoFocus={!appDrafts.current[connecting]}
                defaultValue={appDrafts.current[connecting]}
                name="app"
                spellCheck={false}
                autoComplete="off"
                required
                placeholder="cli_…"
                maxLength={128}
              />
            </label>
            <label>
              App Secret
              <input
                type="password"
                autoFocus={!!appDrafts.current[connecting]}
                name="secret"
                autoComplete="new-password"
                required
                placeholder="确认身份后存入本机系统凭据库"
                maxLength={512}
              />
            </label>
            <button type="button" className="link" onClick={e => {
              const id = String(new FormData(e.currentTarget.form!).get("app")).trim();
              if (validAppId(id)) appDrafts.current[connecting] = id;
              else delete appDrafts.current[connecting];
              returnAccount.current = connecting;
              close();
              change(2);
            }}>
              还没创建应用？查看配置清单 <IconArrowRight />
            </button>
            <Inspect bot={bot} scopes={scopes} />
            <div className="row safety">
              <IconShieldCheck />
              仅提交到飞书。检查权限不会发消息或提交申请。
            </div>
            <footer>
              <button type="button" onClick={() => {
                delete appDrafts.current[connecting];
                close();
              }}>
                取消
              </button>
              <button className="primary">
                打开浏览器授权
                <IconArrowUpRight />
              </button>
            </footer>
          </form>
        ) : (
          modal && (
            <>
              <h2 id="dialogTitle">{modal.title}</h2>
              <p>{modal.body}</p>
              <footer>
                <button autoFocus onClick={close}>
                  取消
                </button>
                <button
                  className="primary"
                  onClick={() => {
                    close();
                    modal.go();
                  }}
                >
                  {modal.label}
                </button>
              </footer>
            </>
          )
        )}
      </dialog>
    </div>
  );
}
function Copy({ text, copy }: { text: string; copy: (s: string) => void }) {
  return (
    <div className="code row">
      <code>{text}</code>
      <button aria-label="复制授权回调地址" onClick={() => copy(text)}>
        <IconCopy />
      </button>
    </div>
  );
}
createRoot(document.getElementById("root")!).render(
  native ? <App /> : <main>请打开 Larky 桌面应用。</main>,
);
