import {
  IconBell,
  IconCalendarTime,
  IconListDetails,
  IconMessage2,
  IconTextCaption,
  IconUsers,
  IconHighlight,
} from "@tabler/icons-react";
import type { Rule } from "./Automation";

const formats = {
  count: [IconBell, "来源、类型和条数"],
  preview: [IconTextCaption, "最新文字，最多 80 字"],
  summary: [IconHighlight, "本机提取最多 3 句"],
  digest: [IconListDetails, "首条和最近两条"],
} as const;

export function RuleChoices({
  rule,
  disabled,
  change,
  modes,
  live,
  children,
}: {
  rule: Rule;
  disabled: boolean;
  change: (next: Rule, tab?: string) => void;
  modes: Record<Rule["mode"], [string, string]>;
  live: boolean;
  children: React.ReactNode;
}) {
  const { dm, group, calendar, mode } = rule;
  const scopes = [
    [
      "私聊",
      "真人私聊（含跨企业）",
      IconMessage2,
      dm,
      (on: boolean) =>
        change(
          { ...rule, dm: on, verify: on && rule.verify },
          on ? "chat" : undefined,
        ),
    ],
    [
      "群消息",
      "群消息（默认仅 @我）",
      IconUsers,
      group,
      (on: boolean) =>
        change(
          { ...rule, group: on, external: on && rule.external },
          on ? "group" : undefined,
        ),
    ],
    [
      "日历",
      "日历提醒",
      IconCalendarTime,
      !!calendar,
      (on: boolean) =>
        change(
          {
            ...rule,
            calendar: on
              ? { minutes: 10, titles: false, morning: null, tentative: false }
              : null,
          },
          on ? "event" : undefined,
        ),
    ],
  ] as const;
  return (
    <>
      <fieldset className="scopeChoices" disabled={disabled}>
        <legend>
          提醒范围 <small>可多选</small>
        </legend>
        <div>
          {scopes.map(([name, label, Icon, checked, toggle]) => (
            <label key={name} title={label}>
              <Icon aria-hidden="true" />
              {name}
              <input
                type="checkbox"
                aria-label={label}
                checked={checked}
                onChange={(e) => toggle(e.target.checked)}
              />
            </label>
          ))}
        </div>
        <small>
          {[
            dm && "真人私聊含跨企业消息",
            group && "群聊仅限已确认的群",
            calendar && "日历仅限主日历",
          ]
            .filter(Boolean)
            .join(" · ") || "选择范围后可查看卡片示例"}
        </small>
      </fieldset>
      {children}
      {(dm || group) && !live && (
        <fieldset className="modeChoices" disabled={disabled}>
          <legend>消息提醒内容</legend>
          <div>
            {(Object.keys(modes) as Rule["mode"][]).map((key) => {
              const [Icon, description] = formats[key];
              return (
                <label key={key}>
                  <Icon aria-hidden="true" />
                  {modes[key][0]}
                  <input
                    type="radio"
                    name="card-mode"
                    aria-label={modes[key][0]}
                    value={key}
                    checked={key === mode}
                    onChange={() => change({ ...rule, mode: key }, "message")}
                  />
                  <small>{description}</small>
                </label>
              );
            })}
          </div>
        </fieldset>
      )}
    </>
  );
}
