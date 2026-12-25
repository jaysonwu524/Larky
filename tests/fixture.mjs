// This adapter runs inside Playwright only. It never loads the desktop runtime.
export function desktopFixture(empty) {
  window.isTauri = true;
  window.calls = [];
  window.modelCalls = [];
  function initial() {
    return {
      trusted: Array(10).fill(!empty),
      aliases: Array(10).fill(""),
      preflight: Array(10).fill(false),
      groups: Array.from({length:10},(_,k)=>k<2 ? [["T00"+(k+1),false]] : []),
      candidate_known: Array(10).fill(false),
      filters:Array.from({length:10},()=>[]),
      candidate_external: Array(10).fill(false),
      work: null,
      meeting: 0,
      protected: false,
      held: Array(10).fill(0),
      local: Array(10).fill(0),
      contacts: Array.from({ length: 10 }, () => []),
      extras: Array.from({ length: 10 }, () => ({
        keywords: [],
        people: [],
        urgent_at: false,
      })),
      overlap: null,
      paused: Array(10).fill(false),
      daily: Array.from({ length: 10 }, () => []),
      log: Array.from({ length: 10 }, () => []),
      next: Array(10).fill(null),
      rules: Array.from({ length: 10 }, () => ({
        enabled: false,
        calendar: null,
        dm: false,
        interval: 30,
        quiet: null,
        verify: false,
        separate: false,
        group: false,
        mode: "count",
      })),
      stats: Array.from({ length: 10 }, () => ({
        checked: null,
        calendar_checked: null,
        calendar_sent: 0,
        calendar_error: "",
        delivered: null,
        sent: 0,
        recovered: 0,
        limited: false,
        messages: 0,
        filtered: 0,
        errors: 0,
        message: "",
        warning: false,
        gap: false,
      })),

      candidates: [null, null],
      saved: false,
      autostart: false,
      error: "",
    };
  }

  let fake = initial();
  window.mockPanel = (patch) => Object.assign(fake,patch);
  const account = (k) => ({
    name: ["研发公司", "销售公司", "测试公司 C"][k],
    suffix: "1000" + k,
    tenant: "T000" + k,
    confirmed: !empty,
    calendar: !empty,
    verified: !empty,
    renewable: true,
    trial: null,
  });
  let slots = empty ? [null, null] : [account(0), account(1)];
  window.__TAURI_INTERNALS__ = {
    invoke: async (cmd, args = {}) => {
      const { op, index, value, rule, prefs, alias, input: q, request } = args;
      if (cmd === "export_diagnostics") {
        window.reportArgs=args;
        if(window.reportFailure) throw "请检查下载文件夹";
        return "Larky-诊断-test.txt";
      }
      if (cmd === "check_update") return "v0.10.0";
      if (cmd === "open_release") { window.openedTag = args.tag; return; }
      if (cmd === "inspect_application") return ["offline_access","search:message"];
      if (cmd === "prepared_apps") return [null, null];
      if (cmd === "controls") {
        if (op === "status") return structuredClone(fake);
        window.calls.push({ op, index, rule });
        const next = structuredClone(fake);
        if (op === "live_mode" || op === "live_interval") next.rules[index] = rule;
        if (op === "work") next.work = value === 10 ? null : value;
        if (op === "shield") next.protected = !!value;
        if (op === "meeting")
          next.meeting = value ? Date.now() + value * 60000 : 0;
        if (op === "prefs" && prefs) next.extras[index] = prefs;
        if (op === "save") next.saved = true;
        if (op === "forget") next.saved = false;
        if (op === "approve_external_room" || op === "approve_room") {
          const room=next.candidates[index];
          next.groups[index]=next.groups[index].filter(([id])=>id!==room);
          next.groups[index].push([room,op==="approve_external_room"]);
          next.candidate_known[index]=true;
        }
        if(op==="filter_room")next.filters[index][value]=args.filter;
        if (op==="remove_room"){ next.groups[index].splice(value,1);next.filters[index].splice(value,1);}
        if (op === "alias") next.aliases[index] = alias?.trim() || "";
        if (op === "clear") {next.log = initial().log; next.daily = initial().daily;}
        if (["suspend", "resume", "suspend_one", "resume_one"].includes(op))
          next.rules.forEach((r, k) => {
            if (op.endsWith("_one") && k !== index) return;
            if (op.startsWith("suspend") && r.enabled) {
              next.paused[k] = true;
              r.enabled = false;
              next.next[k] = null;
              next.stats[k].message = "模拟已暂停";
            } else if (op.startsWith("resume") && next.paused[k]) {
              r.enabled = true;
              next.paused[k] = false;
              next.stats[k] = {
                ...initial().stats[k],
                message: "已恢复模拟",
              };
            }
          });
        if (op === "enable_day" && rule) rule.until = Date.now() + 86400000;
        if ((op === "enable" || op === "enable_day") && rule) {
          next.paused[index] = false;
          next.rules[index] = rule;
          next.stats[index] = {
            checked: Date.now(),
            last_success: Date.now(),
            delivered: Date.now(),
            sent:
              (rule.dm || rule.group ? (rule.separate ? 2 : 1) : 0) +
              (rule.calendar ? 1 : 0),
            calendar_sent: rule.calendar ? 1 : 0,
            calendar_checked: rule.calendar ? Date.now() : null,
            calendar_error: "",
            recovered: 0,
            limited: false,
            messages: rule.dm || rule.group ? 2 : 0,
            filtered: 0,
            errors: 0,
            message: "模拟完成，未向飞书发送",
            warning: false,
            gap: false,
          };
        }
        if (op === "pause" || op === "stop")
          next.rules.forEach((r, k) => {
            if (k === index || op === "pause") {
              r.enabled = false;
              next.paused[k] = false;
              next.next[k] = null;
              r.until = null;
              next.stats[k].message = "已停止模拟";
            }
          });
        if ((op === "enable" || op === "enable_day") && rule) {
          const stats = next.stats[index];
          next.daily[index] = [{
            target:rule.target ?? (index===0 ? 1 : 0), first:Date.now()-3600000, last:Date.now(),
            checks:120, messages:stats.messages, cards:stats.sent-stats.calendar_sent,
            calendar:stats.calendar_sent, warnings:1, gaps:1, recovered:0,
          }];
        }
        if ((op === "enable" || op === "enable_day") && rule)
          next.log[index].unshift({
            ...next.stats[index],
            delivery: rule.mode==="preview" ? "设置为消息预览，实际投递 消息预览" : "",
            uncovered: rule.dm ? [Date.now()-1500000, Date.now()-900000] : null,
            warning: rule.dm,
            scan: rule.dm ? {pages: 2, continued: 1, queued: 2, repeated: 3,
              history:0, remaining:0, paging:false, history_limited:false,
              overflow:false, interrupted:false} : null,
            target: rule.target ?? (index === 0 ? 1 : 0),
            at: Date.now(),
          });
        const t = Math.floor(Date.now() / 1000);
        next.overlap = next.rules
          .slice(0, 2)
          .every((r) => r.enabled && r.calendar)
          ? [t + 900, t + 2700]
          : null;

        if (["stop", "pause"].includes(op) && !next.rules.some(r=>r.enabled) && !next.paused.some(Boolean)) next.work=null;
        fake = next;
        return structuredClone(next);
      }
      if (cmd === "operate") {
        const k = q.index;
        const x = slots[k];
        if (q.op !== "status") window.calls.push({ op: q.op, index: k });
        switch (q.op) {
          case "connect":
            if (window.failNextLogin) {
              window.failNextLogin = false;
              throw new Error("模拟授权取消");
            }
            slots[k] = account(k);
            break;
          case "disconnect":
            slots[k] = null;
            break;
          case "confirm":
            fake.aliases[k] = q.alias || "";
            fake.trusted[k] = true;
            x.confirmed = true;
            x.verified = true;
            fake.saved = true;
            break;
          case "preflight":
            fake.preflight[k] = true;
            break;
          case "start":
            fake.candidates[k]=null;
            x.trial = {
              marker: "LB12345678",
              since: Date.now(),
              result: null,
              group: false,
              keyword: false,
              sent: false,
            };
            break;
          case "probe":
            fake.candidates[k] = q.group ? (fake.groups[k].some(([,outside])=>outside) ? "T003" : "T001") : null;
            fake.candidate_known[k] = false;
            fake.candidate_external[k] = !!q.external;
            Object.assign(x.trial, {
              external: !!q.external,
              group: !!q.group,
              keyword: !!q.keyword,
              result: {
                dm: q.group ? 0 : 1,
                at: q.group ? 1 : 0,
                checked: 1,
                partial: false,
              },
            });
            break;
          case "relay":
            x.trial.sent = true;
            break;
          case "status":
            break;
          default:
            throw Error("Unexpected operation " + q.op);
        }
        return structuredClone(slots);
      }
      if (cmd === "availability")
        return args.indices.map((i, k) => [
          i,
          args.lo + k * 1800,
          args.lo + 3600 + k * 1800,
        ]);
      if (cmd === "model")
        return {
          config: {
            model: "本机模型",
            endpoint: "http://127.0.0.1:11434/v1/chat/completions",
            limit: 20, max_tokens: 1200, timeout: 45, rate: 0, remember: false, key: "",
          },
          revision: "test",
          usage: { calls: 0, tokens: 0, cost: 0 },
        };
      if (cmd === "materials") return [[Date.now(), "周五前核对评审时间。"]];
      if (cmd === "analyze") {
        window.modelCalls.push(request);
        if (request.confirm && request.task === "消息分级") {
          const sample = {priority:"优先处理", title:"核对评审", owner:"待确认", due:"周五前",
            next:"确认时间", reason:"有明确期限", quote:"核对评审时间"};
          return {text:JSON.stringify([sample,{...sample,title:"错误引用",quote:"不存在的引文"}]), elapsed:1,tokens:55};
        }
        return request.confirm
          ? { text: "模拟结果", elapsed: 0, tokens: null }
          : {
              tag: "test",
              body: {
                messages: [
                  { content: request.task },
                  { content: request.text },
                ],
              },
            };
      }
      throw Error("Unexpected command " + cmd);
    },
  };
}
