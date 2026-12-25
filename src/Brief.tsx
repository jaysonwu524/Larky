import { useEffect, useState, useRef } from "react";
import { IconCopy } from "@tabler/icons-react";

type Item = {
  priority: string;
  title: string;
  owner: string;
  due: string;
  next: string;
  reason: string;
  quote: string;
};
const levels = ["优先处理", "安排跟进", "仅需知晓"];
const fields: (keyof Item)[] = ["title", "owner", "due", "next", "reason", "quote"];
function decode(raw: string): Item[] | null {
  try {
    const data = JSON.parse(raw.trim().replace(/^~~~(?:json)?\s*/i, "").replace(/~~~$/, "")
      .replace(/^\x60{3}(?:json)?\s*/i, "").replace(/\x60{3}$/, ""));
    if (!Array.isArray(data) || data.length > 30 || !data.every(x =>
      x && levels.includes(x.priority) &&
      fields.every(f => typeof x[f] === "string" && x[f].trim() && x[f].length <= 2000)
    )) return null;
    return data.sort((a,b) => levels.indexOf(a.priority) - levels.indexOf(b.priority));
  } catch {
    return null;
  }
}

export type Entry = { index: number; name: string; task: string; body: string };
type Copy = (s: string) => void;

// The brief is owned by this page only. It has no model or Feishu integration.
export function Brief({ entries, update, copy }: {
  entries: Entry[];
  update: (next: Entry[]) => void;
  copy: Copy;
}) {
  const groups = [...new Set(entries.map(e => e.index))].map(index =>
    entries.filter(e => e.index === index));
  const report = groups.map(group =>
    "【" + group[0].name + "】\n" + group.map(e =>
      "· " + e.task + "\n" + e.body).join("\n\n")).join("\n\n");
  return (
    <details className="panel6 localBrief">
      <summary>本机简报　{groups.length} 个账号 · {entries.length} 项</summary>
      <p>分析后点「加入简报」，再切换账号继续添加。仅在本页临时保留，离开助手或开启屏幕保护会清空。复制前请核对跨企业信息。</p>
      {groups.map(group => (
        <div key={group[0].index}>
          <h3>{group[0].name}</h3>
          {group.map(e => (
            <div className="briefLine" key={entries.indexOf(e)}>
              <div className="row">
                <b className="grow">{e.task}</b>
                <button className="link" onClick={() => update(entries.filter(x => x !== e))}>移除</button>
              </div>
              <pre>{e.body}</pre>
            </div>
          ))}
        </div>
      ))}
      {entries.length > 0 && <div className="row">
        <button className="link" onClick={() => update([])}>清空简报</button>
        <button className="primary" onClick={() => copy(report)}><IconCopy />复制简报</button>
      </div>}
    </details>
  );
}

export function AnalysisResult({ raw, material, source, copy, entries, update, test }: {
  raw: string;
  material: string;
  source: Omit<Entry,"body">;
  copy: Copy;
  entries: Entry[];
  update: (next: Entry[]) => void;
  test: boolean;
}) {
  const focus = useRef<HTMLHeadingElement>(null);
  useEffect(() => { focus.current?.focus(); }, []);
  const [selected, select] = useState<number[]>([]);
  const structured = !test && ["消息分级","待办提取"].includes(source.task);
  const items = structured ? decode(raw) : null;
  const matches = (x: Item) => material.includes(x.quote.trim());
  const body = items ? items.filter((_,i) => selected.includes(i)).map(x =>
    "【" + x.priority + "】" + x.title + "\n负责人 " + x.owner + "　期限 " + x.due +
    "\n建议 " + x.next + "\n理由 " + x.reason +
    (matches(x) ? "\n依据 " + x.quote : "\n引文未匹配，请复核")
  ).join("\n\n") : raw;
  const added = entries.some(e =>
    e.index === source.index && e.task === source.task && e.body === body);
  return <>
    <h2 ref={focus} tabIndex={-1}>{test ? "测试结果" : source.name + " · " + source.task}</h2>
    {items ? <>
      <p>{items.length ? "勾选需要的事项。请根据引文复核判断和建议。" : "模型未找到符合条件的事项，请核对材料是否完整。"}</p>
      {items.map((x,i) => (
        <div className="briefLine" key={i}>
          <label className="itemSelect">
            <input type="checkbox" checked={selected.includes(i)}
              onChange={e => select(e.target.checked ? [...selected,i] : selected.filter(k => k !== i))} />
            <span className={"level level" + levels.indexOf(x.priority)}>{x.priority}</span>
            <strong>{x.title}</strong>
          </label>
          <p>负责人　{x.owner}　　期限　{x.due}</p>
          <p>建议　{x.next}<br />理由　{x.reason}</p>
          {matches(x) ? <blockquote>{x.quote}</blockquote> :
            <p className="warn">引文未匹配提交材料，请复核。复制和简报会省略这段引文。</p>}
        </div>
      ))}
      <details><summary>查看模型原始输出</summary><pre>{raw}</pre></details>
    </> : <>
      {structured && <p className="warn">模型格式不兼容，已显示原始文本。请自行核对引文。</p>}
      <pre>{raw}</pre>
    </>}
    {items?.length !== 0 && <div className="chooser">
      <button className="outline" disabled={!body} onClick={() => copy(body)}>
        <IconCopy />{items ? "复制所选（" + selected.length + "）" : "复制结果"}
      </button>
      {!test && <button className="primary" disabled={!body || added}
        onClick={() => update([...entries, {...source, body}])}>
        {added ? "已加入简报" : "加入简报"}
      </button>}
      {!test && <small>在页面顶部查看本机简报</small>}
    </div>}
  </>;
}
