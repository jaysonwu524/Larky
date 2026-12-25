import { useState, useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  IconSparkles,
  IconAdjustments,
  IconListCheck,
  IconFileText,
  IconGavel,
  IconCheckbox,
  IconMessage2,
  IconCalendarTime,
  IconAlertTriangle,
  IconSun,
  IconCalendarWeek,
  IconArrowRight,
} from "@tabler/icons-react";
import { type Props } from "./Automation";
import { letter } from "./model";
import { AnalysisResult, type Entry } from "./Brief";
const tasks = [
  "消息分级",
  "提炼摘要",
  "今日决策",
  "待办提取",
  "回复草稿",
  "会前准备",
  "风险分析",
  "工作日报",
  "工作周报",
];
const icons = [
  IconListCheck,
  IconFileText,
  IconGavel,
  IconCheckbox,
  IconMessage2,
  IconCalendarTime,
  IconAlertTriangle,
  IconSun,
  IconCalendarWeek,
];
const taskTips: Record<string, string> = {
  消息分级: "按紧急程度整理消息，给出理由、期限和建议行动。仅用于本次分析。",
  提炼摘要: "整理主要观点和分歧，适合快速了解一段讨论。",
  今日决策: "列出需要你决定的事项、截止时间和缺失信息。",
  待办提取: "从材料中识别要做的事、负责人和截止时间。",
  回复草稿: "生成可编辑的参考回复，不会替你发送。",
  会前准备: "汇总背景、已有结论和待讨论的问题，整理会议议程。",
  风险分析: "标出可能延期、时间矛盾和未完成的承诺。",
  工作日报: "整理当天的工作进展、决定和下一步安排。",
  工作周报: "归纳一周的进展、风险与下周计划。请提供本周材料。",
};
const blank = {
  endpoint: "",
  model: "",
  key: "",
  remember: false,
  max_tokens: 1200,
  timeout: 45,
  limit: 20,
  rate: 0,
};
type Info = {
  config: typeof blank;
  revision: string;
  usage: { calls: number; tokens: number; cost: number };
};
type Preview = { tag: string; body: { messages: { content: string }[] } };
type Output = { text: string; tokens: number | null; elapsed: number };
export function Assistant({
  startSummary,
  index,
  slots,
  control,
  entries,
  update,
  ask,
  copy,
}: Props & {
  startSummary: boolean;
  entries: Entry[];
  update: (next: Entry[]) => void;
  index: number;
  copy: (s: string) => void;
}) {
  const name =
    letter(index) +
    " · " +
    (control.panel.aliases[index] || slots[index]?.name);
  const [info, set] = useState<Info | null>(null);
  const [config, change] = useState(blank),
    [editing, edit] = useState(false),
    [busy, wait] = useState(false),
    [error, fail] = useState("");
  const [task, choose] = useState(startSummary ? "提炼摘要" : tasks[0]),
    [text, write] = useState(""),
    [preview, review] = useState<Preview | null>(null),
    [result, show] = useState<(Output & { material: string }) | null>(null),
    [test, probe] = useState(false);
  const [rows, list] = useState<[number, string][] | null>(null);
  async function read() {
    wait(true);
    fail("");
    list(null);
    try {
      list(await invoke<[number, string][]>("materials", { index }));
    } catch (e) {
      fail(String(e));
    } finally {
      wait(false);
    }
  }
  async function settings(op: string) {
    wait(true);
    fail("");
    review(null);
    show(null);
    try {
      const data = await invoke<Info | null>("model", {
        op,
        index,
        config: op === "save" ? config : undefined,
      });
      set(data);
      change(data?.config || blank);
      edit(!data);
    } catch (e) {
      fail(String(e));
    } finally {
      wait(false);
    }
  }
  useEffect(() => {
    void settings("status");
  }, []);
  useEffect(() => {
    if (!preview) return;
    const timer = window.setTimeout(() => {
      review(null);
      fail("预览已过期，请重新核对材料并预览。");
    }, 300000);
    return () => window.clearTimeout(timer);
  }, [preview]);
  async function send(isTest = false, tag?: string) {
    list(null);
    if (!info || busy) return;
    wait(true);
    fail("");
    probe(isTest);
    show(null);
    const request = {
      index,
      text: isTest ? "" : text,
      task: isTest ? "连通测试" : task,
      revision: info.revision,
      confirm: tag,
    };
    try {
      if (!tag) {
        review(await invoke<Preview>("analyze", { request }));
      } else {
        review(null);
        const output = await invoke<Output>("analyze", { request });
        show({ ...output, material: preview?.body.messages[1].content || "" });
      }
    } catch (e) {
      fail(String(e));
    } finally {
      if (tag) {
        try {
          set(await invoke<Info | null>("model", { op: "status", index }));
        } catch {
          fail("无法更新用量，请重新检查配置。");
        }
      }
      wait(false);
    }
  }
  const patch = (v: Partial<typeof blank>) => change({ ...config, ...v });
  return (
    <fieldset disabled={busy} className="suite assistantBody">
      {busy && (
        <div role="status" className="banner">
          正在处理，请稍候…
        </div>
      )}
      {error && (
        <div role="alert" className="banner bad">
          {error}
          {error === "无法读取模型凭据库" && (
            <button
              type="button"
              className="link"
              onClick={() => settings("restore")}
            >
              手动读取模型配置
            </button>
          )}
        </div>
      )}
      {info && (
        <div className="modelStrip">
          <div className="row">
            <IconSparkles />
            <h2 className="grow">{info.config.model}</h2>
            <small>
              今日 {info.usage.calls} / {info.config.limit} 次 ·{" "}
              {info.usage.tokens} tokens{" "}
              {info.config.rate > 0 &&
                "· 费用估算 " + info.usage.cost.toFixed(4)}
            </small>
            {!editing && !preview && (
              <button
                className="link"
                disabled={info.usage.calls >= info.config.limit}
                onClick={() => send(true)}
              >
                测试连接
              </button>
            )}
            <button
              className="link"
              onClick={() => {
                edit(!editing);
                change(info.config);
                review(null);
              }}
            >
              <IconAdjustments />
              {editing ? "取消修改" : "模型设置"}
            </button>
          </div>
          {editing && <p>{info.config.endpoint}</p>}
          {info.usage.calls >= info.config.limit && (
            <p className="warn">
              已达今日上限。明天重新打开助手，或在模型设置中调整每日次数。
            </p>
          )}
        </div>
      )}
      {(!info || editing) && (
        <form
          className="panel6 model6"
          autoComplete="off"
          onSubmit={(e) => {
            e.preventDefault();
            void settings("save");
          }}
        >
          <h2>连接自己的模型 · {name}</h2>
          <p>
            支持 OpenAI 兼容接口。远程用 HTTPS，回环地址可用
            HTTP。配置只用于当前账号。
          </p>
          <label>
            API 地址
            <input
              required
              type="url"
              value={config.endpoint}
              onChange={(e) => patch({ endpoint: e.target.value, key: "" })}
              placeholder="https://模型服务地址/v1 或完整的 /chat/completions 地址"
            />
          </label>
          <div className="grid6">
            <label>
              模型 ID
              <input
                required
                value={config.model}
                onChange={(e) => patch({ model: e.target.value })}
                placeholder="提供商给出的模型名"
              />
            </label>
            <label>
              API Key
              <input
                type="password"
                autoComplete="new-password"
                value={config.key}
                onChange={(e) => patch({ key: e.target.value })}
                placeholder="重新配置时请重新填写，本机可留空"
              />
            </label>
          </div>
          <details className="modelLimits">
            <summary>用量和超时设置 · 每日最多 {config.limit} 次</summary>
            <div className="grid6 four">
              {(
                [
                  ["每日次数", "limit", 1, 1000],
                  ["输出上限", "max_tokens", 64, 8192],
                  ["超时（秒）", "timeout", 5, 180],
                  ["每百万 tokens 单价", "rate", 0, 1000000],
                ] as const
              ).map(([title, k, min, max]) => (
                <label key={k}>
                  {title}
                  <input
                    type="number"
                    required
                    value={config[k]}
                    min={min}
                    max={max}
                    step={k === "rate" ? "any" : 1}
                    onChange={(e) => patch({ [k]: +e.target.value })}
                  />
                </label>
              ))}
            </div>
            <p>
              每日次数按提交尝试计算，超时也会占用一次。输出上限以 tokens
              计，控制回复长度。单价只用于估算费用，填 0 可关闭。
            </p>
          </details>
          <div className="chooser">
            <label>
              <input
                type="checkbox"
                checked={config.remember}
                onChange={(e) => patch({ remember: e.target.checked })}
              />
              将此模型配置和密钥记入系统凭据库
            </label>
            <button className="primary">应用模型配置</button>
            {info && (
              <button
                type="button"
                className="link"
                onClick={() =>
                  ask(
                    "删除当前账号的模型配置？",
                    "同时移除系统凭据库内此位置的模型密钥。",
                    "确认删除",
                    () => settings("remove"),
                  )
                }
              >
                删除配置
              </button>
            )}
          </div>
          <small>应用配置不会请求模型。已保存的密钥不会回显。</small>
        </form>
      )}
      {info && !editing && !preview && (
        <div className="analysisLayout">
          <section className="taskColumn">
            <h2>选择任务</h2>
            <div className="taskMenu">
              {tasks.map((t, k) => {
                const Icon = icons[k];
                return (
                  <button
                    key={t}
                    title={taskTips[t]}
                    aria-pressed={t === task}
                    onClick={() => {
                      choose(t);
                      show(null);
                    }}
                  >
                    <Icon />
                    {t}
                  </button>
                );
              })}
            </div>
          </section>
          <section className="panel6 materialPanel">
            <div className="row">
              <h2 className="grow">{task}</h2>
              <button
                className="link"
                onClick={() =>
                  ask(
                    "只读查询账号 " + letter(index) + " 的近期私聊？",
                    "查询最近 30 分钟内最多 12 条候选私聊，可能包含已连接企业的外部联系人。只在本机列出真人文字摘录。选择后加入材料，不会直接提交模型。",
                    "只读查询",
                    read,
                  )
                }
              >
                从近期私聊选取
              </button>
            </div>
            <p role="status">{taskTips[task]}</p>
            {rows && (
              <div>
                <p>
                  本机候选 · {rows.length} 条，每条最多 1000
                  字。搜索结果可能不完整。
                </p>
                {rows.map(([time, body], k) => (
                  <div key={k} className="row">
                    <p
                      className="grow"
                      style={{ overflowWrap: "anywhere", minWidth: 0 }}
                    >
                      {new Date(time).toLocaleTimeString()}　{body}
                    </p>
                    <button
                      className="outline"
                      disabled={text.length + body.length + 1 > 12000}
                      onClick={() => {
                        write([text, body].filter(Boolean).join("\n"));
                        list(rows.length === 1 ? null : rows.filter((_, n) => n !== k));
                        show(null);
                      }}
                    >
                      加入材料
                    </button>
                  </div>
                ))}
                <button className="link" onClick={() => list(null)}>
                  清除候选
                </button>
              </div>
            )}
            <label>
              {name} 的材料
              <textarea
                value={text}
                maxLength={12000}
                placeholder="粘贴已获准分析的消息、会议笔记或待办。不会自动读取历史聊天。"
                onChange={(e) => {
                  write(e.target.value);
                  show(null);
                }}
              />
            </label>
            <p>确认预览后才会提交。切换账号会清空输入和结果。</p>
            <div className="row">
              <small className="grow">{text.length} / 12000</small>
              <button
                className="link"
                onClick={() => {
                  write("");
                  show(null);
                }}
              >
                清空
              </button>
              <button
                className="primary"
                disabled={!text.trim() || info.usage.calls >= info.config.limit}
                onClick={() => send()}
              >
                预览请求 <IconArrowRight />
              </button>
            </div>
          </section>
        </div>
      )}
      {preview && info && (
        <div className="panel6 requestReview">
          <h2>确认提交 · {test ? "连通测试" : task}</h2>
          <p>
            来源 {name}　模型 {info.config.model}　目标 {info.config.endpoint}
            　上限 {info.config.max_tokens} tokens
          </p>
          <h3>发给模型的任务说明</h3>
          <pre>{preview.body.messages[0].content}</pre>
          <h3>发给模型的材料</h3>
          <pre>{preview.body.messages[1].content}</pre>
          <p>
            预览 5
            分钟内有效。确认后将向上述地址提交一次，可能计费。请核对敏感信息和服务商的数据留存政策。
          </p>
          <div className="chooser">
            <button className="outline" onClick={() => review(null)}>
              返回修改
            </button>
            <button className="primary" onClick={() => send(test, preview.tag)}>
              确认发送一次
            </button>
          </div>
        </div>
      )}

      {result && !editing && (
        <div className="panel6 analysisOutput">
          <AnalysisResult
            raw={result.text}
            material={result.material}
            test={test}
            source={{ index, name, task }}
            copy={copy}
            entries={entries}
            update={update}
          />
          <small>
            {result.elapsed} ms · {result.tokens ?? "未返回用量"}
            　请核实原文，未向飞书发送。
          </small>
        </div>
      )}
    </fieldset>
  );
}
