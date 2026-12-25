import { useEffect, useRef, useState } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { IconDownload } from "@tabler/icons-react";

const DAY = 86400000;
const setting = "larky.checkUpdates";
const lastCheck = "larky.lastUpdateCheck";

export function useUpdates() {
  const [daily, setDaily] = useState(
    () => localStorage.getItem(setting) === "yes",
  );
  const [tag, setTag] = useState("");
  const [info, setInfo] = useState("");
  const [busy, setBusy] = useState(false);
  const pending = useRef(false);

  async function check() {
    if (pending.current) return;
    pending.current = true;
    setBusy(true);
    setInfo("");
    try {
      localStorage.setItem(lastCheck, String(Date.now()));
      const found = await invoke<string | null>("check_update");
      setTag(found || "");
      setInfo(found ? "" : "已是最新版本。");
    } catch (e) {
      setInfo(String(e));
    } finally {
      pending.current = false;
      setBusy(false);
    }
  }

  useEffect(() => {
    if (!daily || !isTauri()) return;
    const tick = () => {
      const elapsed = Date.now() - Number(localStorage.getItem(lastCheck));
      if (!(elapsed >= 0 && elapsed < DAY)) void check();
    };
    tick();
    const timer = window.setInterval(tick, 3600000);
    return () => clearInterval(timer);
  }, [daily]);

  function toggle(on: boolean) {
    localStorage.setItem(setting, on ? "yes" : "no");
    setDaily(on);
  }
  function download() {
    invoke("open_release", { tag }).catch((e) => setInfo(String(e)));
  }
  return { check, daily, toggle, tag, busy, info, download };
}

export function Updates({ state }: { state: ReturnType<typeof useUpdates> }) {
  const mac = navigator.platform.startsWith("Mac");
  return (
    <section className="row">
      <IconDownload />
      <div className="grow">
        <h2>版本更新</h2>
        <p>从 GitHub 查询正式版。仅发送公开版本查询请求，下载后需手动安装。</p>
        <label className="dailyUpdate">
          <input
            type="checkbox"
            checked={state.daily}
            onChange={(e) => state.toggle(e.target.checked)}
          />
          每天自动检查一次
        </label>
        <div role="status">
          {state.tag && (
            <p>
              发现新版 {state.tag}，请在发布页选择{" "}
              {mac ? "macOS arm64 的 DMG" : "Windows x64 的 EXE"}。安装前请退出
              Larky。
            </p>
          )}
          {state.info && <p>{state.info}</p>}
        </div>
      </div>
      <div className="prefButtons">
        <button className="outline" disabled={state.busy} onClick={state.check}>
          {state.busy ? "正在检查…" : "检查更新"}
        </button>
        {state.tag && (
          <button className="primary" onClick={state.download}>
            前往下载
          </button>
        )}
      </div>
    </section>
  );
}
