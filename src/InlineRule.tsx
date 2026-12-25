import { IconCalendarTime, IconMessage2, IconUsers } from "@tabler/icons-react";
import { options, type Rule } from "./Automation";

type Props = {
  rule: Rule;
  update: (rule: Rule) => void;
  configure: () => void;
  reset: () => void;
  pending: boolean;
  busy: boolean;
  groups: number;
  warning: string;
};

export function InlineRule({
  rule: r,
  update,
  configure,
  reset,
  pending,
  busy,
  groups,
  warning,
}: Props) {
  const cal = r.calendar;
  const chat = r.dm || r.group;
  return (
    <fieldset className="inlineRule" disabled={busy} aria-label="连线提醒设置">
      <div className="inlineScope">
        <label>
          <input
            type="checkbox"
            checked={r.dm}
            onChange={(e) =>
              update({
                ...r,
                dm: e.target.checked,
                verify: e.target.checked && r.verify,
              })
            }
          />
          <IconMessage2 />
          私聊（含跨企业）
        </label>
        <label>
          <input
            type="checkbox"
            checked={r.group}
            onChange={(e) =>
              update({
                ...r,
                group: e.target.checked,
                external: e.target.checked && r.external,
              })
            }
          />
          <IconUsers />
          群消息
        </label>
        <label>
          <input
            type="checkbox"
            checked={!!cal}
            onChange={(e) =>
              update({
                ...r,
                calendar: e.target.checked
                  ? {
                      minutes: 10,
                      titles: false,
                      morning: null,
                      tentative: false,
                    }
                  : null,
              })
            }
          />
          <IconCalendarTime />
          日历提醒
        </label>
      </div>
      {r.group && (
        <div className="inlineGroups">
          <small>
            已确认 {groups} 个群，沿用各群筛选。
            {r.external ? "包含已确认的外部范围。" : "仅内部成员。"}
          </small>
          <button type="button" className="link" onClick={configure}>
            {groups ? "管理群与外部范围" : "测试并添加群"}
          </button>
        </div>
      )}
      <div className="inlineOptions">
        {chat && (
          <label>
            提醒内容
            <select aria-label="提醒内容" value={r.mode}
              onChange={(e) =>
                update({ ...r, mode: e.target.value as Rule["mode"] })
              }
            >
              {(Object.keys(options) as Rule["mode"][]).map((mode) => (
                <option value={mode} key={mode}>
                  {options[mode][0]}
                </option>
              ))}
            </select>
          </label>
        )}
        {(chat || cal) && (
          <label>
            检查间隔
            <select aria-label="检查间隔" value={r.interval}
              onChange={(e) =>
                update({ ...r, interval: Number(e.target.value) })
              }
            >
              {[15, 30, 60, 120].map((n) => (
                <option key={n} value={n}>
                  每 {n} 秒
                </option>
              ))}
            </select>
          </label>
        )}
        {cal && (
          <label>
            提前提醒
            <select aria-label="提前提醒" value={cal.minutes}
              onChange={(e) =>
                update({
                  ...r,
                  calendar: { ...cal, minutes: Number(e.target.value) },
                })
              }
            >
              {[5, 10, 15, 30, 60].map((n) => (
                <option value={n} key={n}>
                  {n} 分钟
                </option>
              ))}
            </select>
          </label>
        )}
      </div>
      {chat && (
        <small>
          {options[r.mode][1]}。
          {r.mode !== "count" && "开启后会跨账号发送文字摘录。"}
        </small>
      )}
      <div className="inlineFeedback">
        <small role="status" className={warning ? "warn" : ""}>
          {warning ||
            (pending
              ? "草稿尚未生效。点击连线上的「核对并开启」确认。"
              : "在这里修改，确认开启后生效。")}
        </small>
        {pending && (
          <button className="link" onClick={reset}>
            撤销草稿
          </button>
        )}
      </div>
    </fieldset>
  );
}
