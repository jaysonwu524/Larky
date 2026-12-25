import {
  IconArrowRight,
  IconCheck,
  IconPlus,
  IconArrowsExchange,
  IconChevronDown,
  IconLock,
} from "@tabler/icons-react";
import { useState } from "react";
import { letter, type Action } from "./model";
import { Alias } from "./Home";
import { Trust } from "./Workspace";
import { BotStatus, type Props, type Rule } from "./Automation";

type AccountProps = Props & {
  chosen: number | null;
  setChosen: (k: number) => void;
  prepared: (string | null)[];
  scopes: string[];
  run: (action: Action, note: string) => Promise<void>;
  connect: (index: number) => void;
  verify: (index: number) => void;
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
  setChosen,
  prepared,
  scopes,
  run,
  connect,
  verify,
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
  const target = chosen ?? (slots[0]?.verified && !slots[1]?.verified ? 0 : 1);
  const source = 1 - target;
  const order = simple ? [source, target] : slots.map((_, k) => k);
  const ready = slots.every((s) => s?.confirmed && s.renewable);
  const step = !ready ? 0 : !slots[target]?.verified ? 1 : 2;
  const id = (k: number) => "账号 " + letter(k);
  const name = (k: number) => p.aliases[k] || slots[k]?.name || id(k);
  const info = (k: number) =>
    id(k) + " · " + (p.aliases[k] || slots[k]?.name) + "（尾号 " + slots[k]?.suffix + "）";
  const [reviewSource, setReviewSource] = useState<number | null>(null);
  const review = reviewSource === source;
  const [oneDay, setOneDay] = useState(false);
  const route = letter(source) + " → " + letter(target);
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
    if (!simple || step !== 2 || working || custom || !p.preflight[target]) return;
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
        "每 30 秒检查来源和接收企业的真人私聊，按会话合并。接收方的机器人只向本人发送来源、类型和条数，不发姓名或正文。",
        ...(review ? ["已选近期私聊复核。额外读取最近 5 分钟最多 3 个已识别私聊的历史，每个最多 50 条。"] : []),
        "仅检查开启后的新消息，已读或静音消息也可能提醒。关闭窗口后仍在后台运行，可从菜单栏或托盘退出。",
        ...(oneDay ? ["仅运行 24 小时，到期自动关闭。暂停、休眠和重启都不会延长时限。"] : []),
        p.saved
          ? "本机已保存连接，重启后会自动恢复。"
          : "仅本次运行有效。",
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
        <section className="onboard" aria-label="首次设置">
          <ol>
            {["连接账号", "验证接收方", "开启提醒"].map((name, k) => (
              <li
                key={name}
                aria-current={step === k ? "step" : undefined}
                className={step > k ? "done" : ""}
              >
                <span>{step > k ? <IconCheck /> : k + 1}</span>
                {name}
              </li>
            ))}
          </ol>
        </section>
      )}
      <div className="row accountTitle">
        <h2 className="grow">
          {simple
            ? step === 0
              ? "选择两个飞书账号"
              : step === 1
                ? "验证接收提醒的账号"
                : "确认提醒方向"
            : "我的飞书账号"}
        </h2>
        {simple && slots.some((s) => s?.confirmed) && (
          <button
            className="link"
            disabled={working}
            onClick={() => {setReviewSource(null);setOneDay(false);setChosen(source);}}
          >
            <IconArrowsExchange />
            调换方向
          </button>
        )}
      </div>
      {simple && step === 2 && (
        <div className="row quickStart">
          <div className="grow">
            <h2>{name(source)} → {name(target)}</h2>
            <p>
              {custom
                ? "开启前请核对原来的提醒内容。"
                : "每 30 秒只提醒新私聊条数，不发送姓名和正文。"}
            </p>
            {!custom && !p.preflight[target] && <p className="warn">请先在接收账号下预检机器人。</p>}
            {!custom && <>
              <label className="source">
                <input type="checkbox" checked={review} disabled={working}
                  onChange={e => setReviewSource(e.target.checked ? source : null)} />
                复核近期私聊（可选）
              </label>
              <label className="source">
                <input type="checkbox" checked={oneDay} disabled={working}
                  onChange={e => setOneDay(e.target.checked)} />
                仅运行 24 小时，到期自动关闭
              </label>
              {review && <p>额外读取近 5 分钟最多 3 个已识别私聊的历史，帮助发现漏报。</p>}
            </>}
          </div>
          <button
            className={custom ? "primary" : "link"}
            onClick={() => customize(source, target)}
          >
            {custom ? "查看 " + route + " 规则" : "自定义提醒"}
          </button>
          {!custom && (
            <button
              className="primary"
              disabled={working || !!p.error || !p.preflight[target]}
              onClick={start}
            >
              开启 {route} 提醒
              <IconArrowRight />
            </button>
          )}
        </div>
      )}
      <div className="accounts">
        {order.map((k) => {
          const x = slots[k],
            receiver = !simple || k === target;
          const label = simple ? (receiver ? "接收提醒" : "消息来源") : id(k);
          return (
            <section
              className="account"
              id={"account-" + k}
              key={k}
              tabIndex={-1}
              aria-label={id(k)}
            >
              <div className="row">
                <span className={"badge " + (k ? "b" : "a")}>{letter(k)}</span>
                <div className="grow">
                  <h2>
                    {label}
                    {x && " · " + name(k)}
                  </h2>
                  <p>
                    {x
                      ? (p.aliases[k] ? x.name + " · " : "") +
                        "账号尾号 " +
                        x.suffix +
                        " · 企业 " +
                        x.tenant
                      : prepared[k]
                        ? "应用尾号 " + prepared[k] + " · 等待授权"
                        : simple
                          ? receiver
                            ? "你常用的账号，机器人会把提醒发到这里"
                            : "你想查看新消息的账号"
                          : "连接另一个飞书账号"}
                  </p>
                </div>
                {!x ? (
                  <button
                    className={
                      order.find((n) => !slots[n]?.confirmed) === k
                        ? "primary"
                        : "outline"
                    }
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
                    <button className="link gray" onClick={() => disconnect(k)}>
                      换账号
                    </button>
                    <button
                      className="primary"
                      onClick={() => run({ op: "confirm", index: k }, "")}
                    >
                      <IconCheck />
                      确认本人
                    </button>
                  </>
                ) : !x.renewable ? (
                  <button
                    className="outline"
                    onClick={() =>
                      run({ op: "reauth", index: k }, "已更新授权。")
                    }
                  >
                    重新授权此身份
                  </button>
                ) : receiver &&
                  !x.verified &&
                  (!simple || ready) &&
                  !x.pending ? (
                  <button
                    className={simple ? "primary" : "outline"}
                    onClick={() => verify(k)}
                  >
                    发送验证消息
                  </button>
                ) : (
                  <span className="state good">
                    {receiver && x.pending
                      ? "等待验证码"
                      : x.verified
                        ? "接收已验证"
                        : "已连接"}
                  </span>
                )}
              </div>
              {receiver && x?.confirmed && x.renewable && (simple || !x.verified || !p.rules.some(r=>r.enabled)) && (
                <BotStatus x={x} k={k} passed={p.preflight[k]} check={preflight} />
              )}
              {x?.confirmed && !p.aliases[k] && (
                <div className="aliasPrompt">
                  <strong>设置账号名称（可选）</strong>
                  <small>例如“研发部”或“销售部”。</small>
                  <Alias key={k + p.aliases[k] + "-prompt"} i={k} control={control} />
                </div>
              )}
              {x?.confirmed && !x.renewable && (
                <p className="warn">
                  请先在飞书应用中开通离线续期权限，再用原账号授权。
                </p>
              )}
              {receiver && x?.pending && (
                <div className="pinEntry">
                  <p>
                    查看{id(k)} 的机器人私聊，输入最新的 6 位码。5
                    分钟内有效，最多尝试 5 次。
                  </p>
                  <form
                    className="row"
                    onSubmit={(e) => {
                      e.preventDefault();
                      const pin = String(
                        new FormData(e.currentTarget).get("pin"),
                      );
                      e.currentTarget.reset();
                      void run({ op: "verify", index: k, pin }, "");
                    }}
                  >
                    <input
                      name="pin"
                      aria-label="测试码"
                      inputMode="numeric"
                      pattern="[0-9]{6}"
                      maxLength={6}
                      required
                      placeholder="6 位测试码"
                      autoComplete="off"
                    />
                    <button className="primary">验证</button>
                    <button
                      type="button"
                      className="link"
                      onClick={() => verify(k)}
                    >
                      重新发送
                    </button>
                    <small>间隔 60 秒</small>
                  </form>
                </div>
              )}
              {x?.confirmed && (
                <details className="accountOptions">
                  <summary>
                    账号设置
                    <IconChevronDown />
                  </summary>
                  {p.aliases[k] && <Alias key={k + p.aliases[k]} i={k} control={control} />}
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
                            " 授权。之后可在自动转发中开启日历提醒。",
                          "继续授权",
                          () =>
                            run(
                              { op: "calendar", index: k },
                              "日历已授权，可在自动转发中设置提醒。",
                            ),
                        )
                      }
                    >
                      {x.calendar ? "重新授权日历" : "授权只读日历"}
                    </button>
                  </div>
                  <Trust
                    key={String(x.trust?.days)}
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
                    <button className="link gray" onClick={() => disconnect(k)}>
                      断开
                    </button>
                  </div>
                </details>
              )}
            </section>
          );
        })}
      </div>
      <div className="accountLinks row">
        {canAdd && (
          <button className="link" onClick={add}>
            <IconPlus />
            添加账号
          </button>
        )}
        {!slots.every(Boolean) && (
          <button className="link" onClick={() => go(2)}>
            还没有飞书应用？查看配置清单 <IconArrowRight />
          </button>
        )}
        {slots.length >= 10 && <small>最多连接 10 个账号。</small>}
        {!simple && (
          <button className="link" onClick={() => go(3)}>
            设置自动转发 <IconArrowRight />
          </button>
        )}
      </div>
      {slots.some(Boolean) && (
        <div className="safety">
          <IconLock />
          <span>
            {p.saved
              ? "已自动记住本机账号，重启后无需重新配置。已开启的提醒会按原设置恢复。"
              : slots.some(s => s?.confirmed) ? "当前连接仅本次有效，可在本机设置中保存。" : "确认本人后自动记住，未确认时不会保存。"}
          </span>
        </div>
      )}
    </div>
  );
}
