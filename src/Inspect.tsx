import { invoke } from "@tauri-apps/api/core";
import { useEffect, useRef, useState } from "react";

export const validAppId = (id: string) => /^cli_[a-zA-Z0-9]{4,124}$/.test(id.trim());

// Share the same checks before the optional permission query and OAuth.
export function validateConnection(form: HTMLFormElement) {
  const id = form.elements.namedItem("app") as HTMLInputElement;
  const secret = form.elements.namedItem("secret") as HTMLInputElement;
  id.setCustomValidity(validAppId(id.value) ? "" : "App ID 应以 cli_ 开头，请从「凭证与基础信息」重新复制。");
  const value = secret.value.trim();
  secret.setCustomValidity(
    !value ? "请填写 App Secret。" :
    validAppId(value) ? "这里填的是 App ID，请改为同一应用的 App Secret。" :
    /\s/.test(value) ? "App Secret 中间有空格，请只复制密钥。" : ""
  );
  return form.reportValidity();
}

export function Inspect({ bot, scopes }: {bot: string; scopes: string[]}) {
  const anchor = useRef<HTMLDivElement>(null);
  const revision = useRef(0);
  const [busy, setBusy] = useState(false);
  const [grants, setGrants] = useState<string[] | null>(null);
  const [feedback, setFeedback] = useState("");
  useEffect(() => {
    const form = anchor.current?.closest("form");
    const reset = () => {
      revision.current++;
      setGrants(null);
      setBusy(false);
      setFeedback("");
    };
    form?.addEventListener("input", reset);
    return () => {
      revision.current++;
      form?.removeEventListener("input", reset);
    };
  }, []);

  async function inspect() {
    const form = anchor.current?.closest("form");
    if (!form || !validateConnection(form)) return;
    const id = ++revision.current;
    const data = new FormData(form);
    setBusy(true);
    setFeedback("");
    setGrants(null);
    try {
      const result = await invoke<string[]>("inspect_application", {
        app: data.get("app"), secret: data.get("secret"),
      });
      if (id === revision.current) setGrants(result);
    } catch (e) {
      if (id === revision.current) setFeedback(String(e));
    } finally {
      if (id === revision.current) setBusy(false);
    }
  }

  const tenant = grants?.includes(bot) ? [] : [bot];
  const user = scopes.filter(s => !grants?.includes(s));
  const count = tenant.length + user.length;
  const json = JSON.stringify({ scopes: { tenant, user } }, null, 2);
  async function copy() {
    const id = revision.current;
    try {
      await navigator.clipboard.writeText(json);
      if (id === revision.current) setFeedback("已复制，到权限管理批量导入后发布。");
    } catch {
      if (id === revision.current) setFeedback("请展开详情手动复制。");
    }
  }
  return <div ref={anchor} className="inspect">
    <button className="link" type="button" onClick={inspect} disabled={busy}>
      {busy ? "正在查询飞书…" : "检查基础权限"}
    </button>
    <div aria-live="polite">
      {grants && (count ? <>
        <strong>还有 {count} 项未获批</strong>
        <span>{tenant.length ? "机器人发送权限缺失。" : ""}请核对是否已导入、审批和发布。</span>
        <details><summary>查看未获批权限</summary><pre>{json}</pre></details>
        <button type="button" className="link" onClick={copy}>复制缺少的权限</button>
      </> : <strong>6 项基础权限已获批，可以继续授权。</strong>)}
      {feedback && <span>{feedback}</span>}
      {grants && <span>请另行确认机器人已启用、回调已保存。个人授权在浏览器完成。</span>}
    </div>
  </div>;
}
