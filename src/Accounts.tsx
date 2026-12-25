import {
  IconArrowRight,
  IconCheck,
  IconPlus,
  IconArrowsExchange,
  IconChevronDown,
  IconLock,
  IconInbox,
  IconMessage2,
  IconShieldCheck,
} from "@tabler/icons-react";
import { useState } from "react";
import { letter, type Action } from "./model";
import { Alias, Avatar } from "./Home";
import { AccountPermissions } from "./Workspace";
import {
  BotStatus,
  confirmForwarding,
  options,
  type Props,
  type Rule,
} from "./Automation";

type AccountProps = Props & {
  drafts: Record<number, Rule>;
  chosen: number | null;
  setChosen: (k: number) => void;
  prepared: (string | null)[];
  scopes: string[];
  run: (action: Action, note: string) => Promise<void>;
  connect: (index: number) => void;
  preflight: (index: number) => void;
  add: () => void;
  customize: (from: number, to: number) => void;
};

export function Accounts({
  slots,
  control,
  ask,
  go,
  chosen,
  drafts,
  setChosen,
  prepared,
  scopes,
  run,
  connect,
  preflight,
  add,
  customize,
}: AccountProps) {
  const { panel: p, working, edit } = control;

  const simple =
    slots.length === 2 &&
    !p.rules.some((r) => r.enabled) &&
    !p.paused.some(Boolean) &&
    p.work == null;
  const configured = p.rules.map(
    (r, k) => !!(drafts[k] || r.dm || r.group || r.calendar),
  );
  const target = chosen ?? (configured[1] && !configured[0] ? 0 : 1);
  const source = 1 - target;
  const order = simple ? [source, target] : slots.map((_, k) => k);
  const ready = slots.every((s) => s?.confirmed && s.renewable);
  const linked = (k: number) => slots[k]?.confirmed && slots[k]?.renewable;
  const count = order.filter(linked).length;
  const pending =
    order.find((k) => slots[k] && !linked(k)) ?? order.find((k) => !linked(k));
  const next =
    pending == null
      ? "确认转发方向"
      : slots[pending]
        ? slots[pending]?.confirmed
          ? "重新授权账号 " + letter(pending)
          : "确认账号 " + letter(pending) + " 的身份"
        : pending === source
          ? "连接消息来源"
          : "连接接收提醒的账号";
  const id = (k: number) => "账号 " + letter(k);
  const name = (k: number) => p.aliases[k] || slots[k]?.name || id(k);
  const display = (k: number) =>
    slots[k] && slots.some((x, i) => x && i !== k && name(i) === name(k))
      ? name(k) + " · " + slots[k]?.suffix
      : name(k);
  const info = (k: number) =>
    id(k) +
    " · " +
    (p.aliases[k] || slots[k]?.name) +
    "（尾号 " +
    slots[k]?.suffix +
    "）";
  const [reviewSource, setReviewSource] = useState<number | null>(null);
  const review = reviewSource === source;
  const [oneDay, setOneDay] = useState(false);
  const route = letter(source) + " → " + letter(target);
  const draft = drafts[source];
  const previous = p.rules[source];
  const custom =
    (previous.target != null && previous.target !== target) ||
    previous.group ||
    previous.calendar ||
    previous.quiet ||
    previous.mode !== "count" ||
    previous.separate ||
    previous.verify ||
    previous.interval !== 30 ||
    previous.also;
  const canAdd = slots.length < 10 && slots.every((x) => x?.confirmed);
  function start() {
    if (!simple || !ready || working || p.error) return;
    if (draft) {
      customize(source, target);
      return;
    }
    if (custom) {
      confirmForwarding({ control, slots, ask }, source, previous, () => go(5));
      return;
    }
    const rule: Rule = {
      target,
      also: 0,
      dm: true,
      mode: "count",
      enabled: true,
      interval: 30,
      verify: review,
      calendar: null,
      group: false,
      external: false,
      quiet: null,
      separate: false,
    };
    ask(
      "开启 " + route + " 提醒？",
      [
        "来源　" + info(source),
        "接收　" + info(target),
        "每 30 秒检查真人私聊（含跨企业），按会话合并。仅向本人发送来源、类型和条数。",
        ...(review
          ? [
              "已选近期私聊复核。额外读取最近 5 分钟最多 3 个已识别私聊的历史，每个最多 50 条。",
            ]
          : []),
        "仅提醒开启后的新消息，含已读或静音会话。关窗后继续运行。",
        oneDay
          ? "仅运行 24 小时，到期自动关闭。暂停、休眠和重启都不会延长时限。"
          : "持续运行，随时可暂停或关闭。",
        p.saved ? "本机已保存连接，重启后会自动恢复。" : "仅本次运行有效。",
      ].join("\n"),
      "确认开启",
      async () => {
        if (await edit(oneDay ? "enable_day" : "enable", source, rule)) go(5);
      },
    );
  }
  function disconnect(k: number) {
    ask(
      "断开" + id(k) + "？",
      "将移除此账号及其模型配置，停止相关方向。若它是工作账号，其余方向将暂停。飞书授权需单独撤销。",
      "确认断开",
      () => run({ op: "disconnect", index: k }, "已断开本机连接。"),
    );
  }
  return (
    <div className="accountPage">
      {simple && (
        <ol className="connectProgress" aria-label="连接进度">
          {["连接来源", "连接接收方", "核对并开启"].map((label, n) => {
            const done = n < 2 && linked(order[n]);
            const current =
              n === (pending == null ? 2 : order.indexOf(pending));
            return (
              <li
                key={label}
                className={done ? "complete" : ""}
                aria-current={current ? "step" : undefined}
              >
                <span>{done ? <IconCheck /> : n + 1}</span>
                {label}
              </li>
            );
          })}
        </ol>
      )}
      <div className="row accountTitle">
        <h2 className="grow" aria-live="polite">
          {simple ? next : "我的飞书账号"}
        </h2>
        <span className="linkedCount">
          {count} / {slots.length} 已连接
        </span>
      </div>
      <div className={simple ? "accounts accountPair" : "accounts accountList"}>
        {order.map((k) => {
          const x = slots[k],
            receiver = !simple || k === target;
          const label = simple
            ? receiver
              ? "接收提醒"
              : "消息来源"
            : "飞书账号";
          return (
            <section
              className={"account" + (pending === k ? " isNext" : "")}
              id={"account-" + k}
              key={k}
              tabIndex={-1}
              aria-label={id(k)}
            >
              {simple && (
                <div className="pairRole">
                  {receiver ? <IconInbox /> : <IconMessage2 />}
                  {label}
                  {linked(k) && (
                    <span className="pairConnected">
                      <IconCheck />
                      已连接
                    </span>
                  )}
                </div>
              )}
              <form
                className="row"
                onSubmit={(e) => {
                  e.preventDefault();
                  if (x && !x.confirmed) {
                    const alias = String(
                      new FormData(e.currentTarget).get("alias") || "",
                    ).trim();
                    void run({ op: "confirm", index: k, alias }, "");
                  }
                }}
              >
                <Avatar i={k} />
                <div className="grow">
                  <h2>
                    {x
                      ? display(k)
                      : simple
                        ? receiver
                          ? "常用的账号"
                          : "想关注的账号"
                        : id(k)}
                  </h2>
                  <p>
                    {x
                      ? x.confirmed
                        ? id(k) + " · 尾号 " + x.suffix
                        : id(k) + " · 尾号 " + x.suffix + " · 企业 " + x.tenant
                      : prepared[k]
                        ? "应用尾号 " + prepared[k] + " · 等待授权"
                        : simple
                          ? receiver
                            ? "在这里接收机器人的私聊卡片"
                            : "有新消息时通知另一个账号"
                          : "连接另一个飞书账号"}
                  </p>
                </div>
                {x && !x.confirmed && (
                  <label className="aliasEntry">
                    <input
                      name="alias"
                      aria-label={id(k) + " 的名称"}
                      maxLength={16}
                      placeholder="取个名字（可选），如研发部"
                    />
                    <small>名称会显示在提醒卡片上</small>
                  </label>
                )}
                <div className="accountActions">
                  {!x ? (
                    <button
                      type="button"
                      className={pending === k ? "primary" : "outline"}
                      onClick={() =>
                        prepared[k]
                          ? void run(
                              { op: "connect", index: k },
                              "请核对企业和身份。",
                            )
                          : connect(k)
                      }
                    >
                      <IconPlus />
                      {prepared[k] ? "授权账号" : "连接账号"} {letter(k)}
                    </button>
                  ) : !x.confirmed ? (
                    <>
                      <button
                        type="button"
                        className="link gray"
                        onClick={() => disconnect(k)}
                      >
                        换账号
                      </button>
                      <button className="primary" type="submit">
                        <IconCheck />
                        确认本人
                      </button>
                    </>
                  ) : !x.renewable ? (
                    <button
                      type="button"
                      className="outline"
                      onClick={() =>
                        run({ op: "reauth", index: k }, "已更新授权。")
                      }
                    >
                      重新授权此身份
                    </button>
                  ) : !simple ? (
                    <span className="pairConnected">
                      <IconCheck />
                      已连接
                    </span>
                  ) : null}
                </div>
              </form>
              {x?.confirmed && !x.renewable && (
                <p className="warn">
                  请先在飞书应用中开通离线续期权限，再用原账号授权。
                </p>
              )}
              {x?.confirmed && (
                <details className="accountOptions">
                  <summary>
                    账号设置
                    <IconChevronDown />
                  </summary>
                  <p className="accountMeta">
                    {x.name} · 账号尾号 {x.suffix} · 企业 {x.tenant}
                  </p>
                  <Alias key={k + p.aliases[k]} i={k} control={control} />
                  {x.renewable && (
                    <BotStatus
                      x={x}
                      k={k}
                      passed={p.preflight[k]}
                      check={preflight}
                    />
                  )}
                  <div className="row calAuth">
                    <small className="grow">
                      {x.calendar ? "日历已授权" : "需要日程提醒时再授权日历"}
                    </small>
                    <button
                      className="link"
                      onClick={() =>
                        ask(
                          "为" + id(k) + " 授权日历？",
                          "将在飞书重新确认消息权限，并增加读取日历和日程两项只读权限。请在自建应用发布权限后，以 " +
                            info(k) +
                            " 授权。之后可在转发规则中开启日历提醒。",
                          "继续授权",
                          () =>
                            run(
                              { op: "calendar", index: k },
                              "日历已授权，可在转发规则中设置提醒。",
                            ),
                        )
                      }
                    >
                      {x.calendar ? "重新授权日历" : "授权只读日历"}
                    </button>
                  </div>
                  <AccountPermissions
                    k={k}
                    x={x}
                    run={run}
                    ask={ask}
                    scopes={scopes}
                  />
                  <div className="row">
                    {x.renewable && (
                      <button
                        className="link"
                        onClick={() =>
                          run({ op: "renew", index: k }, "已刷新并核对身份。")
                        }
                      >
                        测试续期
                      </button>
                    )}
                    <div className="grow" />
                    <button
                      type="button"
                      className="link gray"
                      onClick={() => disconnect(k)}
                    >
                      断开
                    </button>
                  </div>
                </details>
              )}
            </section>
          );
        })}
        {simple && (
          <div className="pairLink">
            {slots.some((s) => s?.confirmed) ? (
              <button
                aria-label="调换方向"
                title="调换方向"
                disabled={working}
                onClick={() => {
                  setReviewSource(null);
                  setOneDay(false);
                  setChosen(source);
                }}
              >
                <IconArrowsExchange />
                <span>调换方向</span>
              </button>
            ) : (
              <IconArrowRight />
            )}
          </div>
        )}
      </div>
      {simple && ready && (
        <div className="row quickStart">
          <div className="grow">
            <h2>
              <IconShieldCheck />
              {display(source)} → {display(target)}
            </h2>
            <p>
              {draft
                ? (draft.dm || draft.group
                    ? options[draft.mode][0]
                    : "提醒规则") + " · 草稿尚未生效，请核对后开启。"
                : custom
                  ? "沿用已保存的规则，开启前可核对范围和接收人。"
                  : "每 30 秒检查新私聊（含跨企业），仅发来源、类型和条数。"}
            </p>
            {!draft && !custom && (
              <details className="quickOptions">
                <summary>更多选项</summary>
                <label className="source">
                  <input
                    type="checkbox"
                    checked={review}
                    disabled={working}
                    onChange={(e) =>
                      setReviewSource(e.target.checked ? source : null)
                    }
                  />
                  复核近期私聊（可选）
                </label>
                <label className="source">
                  <input
                    type="checkbox"
                    checked={oneDay}
                    disabled={working}
                    onChange={(e) => setOneDay(e.target.checked)}
                  />
                  仅运行 24 小时，到期自动关闭
                </label>
                {review && (
                  <p>
                    额外读取近 5 分钟最多 3 个已识别私聊的历史，帮助发现漏报。
                  </p>
                )}
              </details>
            )}
          </div>
          <button className="link" onClick={() => customize(source, target)}>
            自定义提醒
          </button>
          {p.error ? (
            <button className="outline" onClick={() => go(4)}>
              处理保存错误
            </button>
          ) : (
            <button className="primary" disabled={working} onClick={start}>
              {draft ? "核对并开启" : "开启"} {route} 提醒
              <IconArrowRight />
            </button>
          )}
        </div>
      )}
      {simple && !slots.some(Boolean) && !prepared.every(Boolean) && (
        <div className="connectTip">
          <div>
            <strong>还没有飞书应用？</strong>
            <p>每家企业各创建一个自建应用，启用机器人并发布，再来连接。</p>
          </div>
          <button className="link" onClick={() => go(2)}>
            查看创建步骤 <IconArrowRight />
          </button>
        </div>
      )}
      <div className="accountLinks row">
        {canAdd && (
          <button className="link" onClick={add}>
            <IconPlus />
            添加账号
          </button>
        )}
        {slots.length >= 10 && <small>最多连接 10 个账号。</small>}
        {!simple && (
          <button className="link" onClick={() => go(5)}>
            查看消息流向 <IconArrowRight />
          </button>
        )}
      </div>
      {slots.some(Boolean) && (
        <div className="safety">
          <IconLock />
          <span>
            {p.saved
              ? "已自动记住本机账号，重启后无需重新配置。已开启的提醒会按原设置恢复。"
              : slots.some((s) => s?.confirmed)
                ? "当前连接仅本次有效，可在本机设置中保存。"
                : "确认本人后自动记住，未确认时不会保存。"}
          </span>
        </div>
      )}
    </div>
  );
}
