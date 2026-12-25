import { desktopFixture } from "./fixture.mjs";
import { chromium } from "playwright-core";
import { preview } from "vite";
import assert from "node:assert/strict";
import { mkdirSync } from "node:fs";
mkdirSync(".build", { recursive: true });
const srv = await preview({ preview: { host: "127.0.0.1", port: 0 } });
const url = srv.resolvedUrls.local[0];
const b = await chromium.launch({ channel: "chrome" });
try {
  const page = await b.newPage({ viewport: { width: 1050, height: 744 } });
  const errors = [];
  page.setDefaultTimeout(3000);
  page.on("pageerror", (e) => errors.push(e.message));
  page.on("request", (r) => {
    if (!r.url().startsWith(url)) errors.push(r.url());
  });
  const click = async (name) => {
    const button = page.getByRole("button", { name, exact: true });
    await button.click({ timeout: 3000 });
  };
  await page.addInitScript(desktopFixture, false);
  await page.goto(url);
  await page.waitForSelector(".desk");
  await click("账号连接");
  await page.waitForSelector(".accounts");
  assert.doesNotMatch(await page.innerText("body"), /离线体验|离线演示/);
  await page.locator("#account-1 .accountOptions > summary").click();
  await click("测试机器人 B");
  await click("取消");
  assert.equal(await page.evaluate(()=>window.calls.length),0);
  await click("测试机器人 B");
  await click("发送一张测试卡");
  await page.getByText(/最近的测试卡已受理/).first().waitFor();
  await click("运行概览");
  await click("转发规则");
  await click("外部群提醒");
  await click("重新测试");
  await click("生成测试短语");
  assert(await page.getByLabel("包含外部群 / 外部成员").isChecked());
  await click("只读检查");
  await page.getByText(/前往转发规则，确认账号/).click();
  await click("确认群 T001");
  await click("取消");
  await click("确认群 T001");
  await click("确认群");
  await page.getByText(/已确认外部范围/).first().waitFor();
  assert(await page.getByLabel("包含外部群和外部成员").isChecked());
  await click("开启 A → B");
  assert.match(await page.innerText("dialog"), /含外部成员/);
  await click("取消");
  assert.deepEqual(await page.evaluate(()=>window.calls.map(x=>x.op)),["preflight","start","probe","approve_external_room"]);
  await click("添加其他群");
  await click("重新生成");
  await page.getByLabel("包含外部群 / 外部成员").uncheck();
  await click("只读检查");
  await page.getByText(/前往转发规则，确认账号/).click();
  await click("确认群 T003");
  await click("确认群");
  await page.getByText("已确认 2 / 20 个群").waitFor();
  await page.getByLabel("群筛选 T003").selectOption("keywords");
  assert(await page.getByRole("button",{name:"保存筛选"}).isDisabled());
  await page.getByLabel("群关键词 T003").fill("评审，交付");
  await click("保存筛选");
  await page.locator(".filterRow button").first().waitFor({state:"detached"});
  await page.screenshot({path:".build/group080.png",fullPage:true});
  await click("开启 A → B");
  assert.match(await page.innerText("dialog"), /T001（含外部成员）仅 @我.*T003（仅内部）含关键词/);
  await click("取消");
  await page.getByRole("button",{name:"移除群",exact:true}).last().click();
  await click("确认移除");
  await page.getByText("已确认 1 / 20 个群").waitFor();
  assert.match(await page.innerText(".groupList"),/T001/);
  assert.doesNotMatch(await page.innerText(".groupList"),/T003/);
  console.log("OK: preflight, external scope, multiple groups, independent removal and drafts");
  await page.reload();
  await page.waitForSelector(".desk");
  await click("账号连接");
  await page.waitForSelector(".accounts");
  await page.screenshot({ path: ".build/demo.png" });
  await click("运行概览");
  await click("转发规则");
  await page.getByRole("radio", { name: "消息预览" }).check();
  assert.match(await page.innerText(".pushCard"), /请在午前确认/);
  await page.mouse.move(1, 1);
  await page.screenshot({path:".build/rule-choices.png",animations:"disabled"});
  await page.setViewportSize({width:850,height:630});
  const start = await page.getByRole("button",{name:"开启 A → B",exact:true}).boundingBox();
  assert(start && start.y + start.height <= 630);
  await page.screenshot({path:".build/rules-small.png",animations:"disabled"});
  await page.getByLabel("群消息（默认仅 @我）").check();
  assert.match(await page.innerText(".pushCard"), /群内提及/);
  await page.getByLabel("日历提醒",{exact:true}).check();
  assert.match(await page.innerText(".pushCard"), /分钟后开始/);
  await page.getByRole("radio",{name:"仅提醒"}).check();
  assert.match(await page.innerText(".pushCard"), /仅计数/);
  assert.doesNotMatch(await page.innerText(".pushCard"), /午前确认/);
  await page.getByRole("radio",{name:"消息预览"}).check();
  await page.setViewportSize({width:1050,height:744});
  await click("仅私聊");
  assert.match(await page.innerText(".bubble"), /消息预览/);
  await click("账号连接");
  await click("核对并开启 A → B 提醒");
  assert(await page.getByRole("radio", {name:"消息预览"}).isChecked());
  await click("运行概览");
  await click("核对并开启 A → B");
  assert.match(await page.innerText("dialog"),/消息预览.*80 字/);
  await click("取消");
  await click("运行概览");
  await click("核对并开启 A → B");
  await click("确认开启");
  await page.locator(".flowLane.connected").waitFor();
  assert.equal(await page.evaluate(()=>window.calls.filter(x=>x.op==="enable").at(-1).rule.mode),"preview");
  await click("运行概览");
  await click("A → B 连线设置");
  const liveMode = page.getByLabel("A → B 消息模式");
  assert.equal(await liveMode.inputValue(), "preview");
  await liveMode.selectOption("count");
  await page.getByLabel("A → B 检查间隔").selectOption("60");
  await liveMode.selectOption("preview");
  assert.match(await page.innerText("dialog"),/确认后的新消息/);
  await click("取消");
  assert.equal(await liveMode.inputValue(),"count");
  await liveMode.selectOption("preview");
  await click("确认切换");
  assert.equal(await page.getByLabel("A → B 检查间隔").inputValue(),"60");
  assert.equal(await liveMode.inputValue(),"preview");
  await click("测试卡片");
  await click("取消");
  assert.equal(await page.evaluate(()=>window.calls.filter(x=>x.op==="sample_card").length),0);
  await click("测试卡片");
  await click("发送模拟卡");
  await page.getByText(/飞书已受理，请查看接收账号/).waitFor();
  assert.equal(await page.evaluate(()=>window.calls.filter(x=>x.op==="sample_card").length),1);
  await click("运行记录");
  assert.match(await page.innerText(".deliveryResult"),/实际投递.*消息预览/);
  await click("运行概览");
  await click("A → B 连线设置");
  await click("关闭 A → B");
  await click("确认关闭");
  await click("开启 A → B");
  assert.match(await page.innerText("dialog"), /消息预览/);
  await click("取消");
  console.log("OK: preview draft on both start screens, confirmation and reopen");
  await page.reload();
  await page.waitForSelector(".desk");
  await click("A → B 连线设置");
  await page.getByLabel("私聊（含跨企业）").uncheck();
  assert.match(await page.innerText(".inlineRule"),/至少选择/);
  assert.equal(await page.getByRole("button",{name:"开启 A → B",exact:true}).count(),0);
  await page.getByLabel("群消息",{exact:true}).check();
  await page.getByLabel("日历提醒",{exact:true}).check();
  await page.getByLabel("提前提醒").selectOption("15");
  await page.getByLabel("提醒内容",{exact:true}).selectOption("preview");
  await page.getByLabel("检查间隔").selectOption("60");
  await click("B → A 连线设置");
  assert.equal(await page.getByLabel("提醒内容",{exact:true}).inputValue(),"count");
  await click("A → B 连线设置");
  assert.equal(await page.getByLabel("提醒内容",{exact:true}).inputValue(),"preview");
  assert.equal(await page.getByLabel("提前提醒").inputValue(),"15");
  await click("核对并开启 A → B");
  assert.match(await page.innerText("dialog"),/群消息/);
  assert.match(await page.innerText("dialog"),/日历提前 15 分钟/);
  assert.match(await page.innerText("dialog"),/每 60 秒/);
  await click("取消");
  assert.equal(await page.evaluate(()=>window.calls.filter(x=>x.op==="enable").length),0);
  await click("撤销草稿");
  assert(await page.getByLabel("私聊（含跨企业）").isChecked());
  await click("用销售公司接收");
  await click("A → B 连线设置");
  await page.getByLabel("提醒内容",{exact:true}).selectOption("preview");
  await page.getByLabel("日历提醒",{exact:true}).check();
  await page.mouse.move(0,0);
  await page.screenshot({path:".build/inline-rule.png",fullPage:true,animations:"disabled"});
  await click("完整转发规则");
  assert(await page.getByRole("radio", {name:"消息预览"}).isChecked());
  assert(await page.getByLabel("日历提醒",{exact:true}).isChecked());
  await click("返回运行概览");
  await click("A → B 连线设置");
  await click("撤销草稿");
  await click("转发规则");
  await page.getByRole("radio", { name: "合并简报" }).check();
  assert.match(await page.innerText(".bubble"), /评审改到/);
  await click("开启 A → B");
  await click("取消");
  await click("开启 A → B");
  await click("确认开启");
  assert.match(await page.innerText(".preview"), /模拟完成/);
  const totals = await page.innerText(".telemetry");
  assert.match(totals, /已计入消息\s*2 条/);
  assert.match(totals, /机器人投递\s*1 次/);
  await page.setViewportSize({ width: 1050, height: 850 });
  await page.mouse.move(1, 1);
  await page.screenshot({ path: ".build/auto-preview.png", fullPage: true });
  await click("运行概览");
  await page.mouse.move(1, 1);
  await page.getByRole("button", { name: "运行概览", exact: true }).waitFor();
  await page.screenshot({
    path: ".build/overview.png",
    fullPage: true,
    animations: "disabled",
  });
  await click("A → B 连线设置");
  assert.equal(await page.getByLabel("A → B 消息模式").inputValue(),"digest");
  await click("暂停转发");
  await click("恢复转发");
  assert.equal(await page.locator("dialog[open]").count(),0);
  assert.equal(await page.locator(".lane .good").count(), 1);
  await click("运行记录");
  await page.getByLabel("记录方向").selectOption("0");
  assert.match(await page.innerText(".daily"), /2 条消息/);
  assert.match(await page.innerText(".daily"), /检查 120 轮/);
  await page.getByLabel("记录类型").selectOption("gap");
  assert.match(await page.innerText(".daily"), /异常 1 次 · 超出回看 1 次/);
  assert.match(await page.innerText(".evt"), /请在飞书核对 .* 至 .*已超出回看范围/);
  await page.screenshot({path:".build/day093.png",fullPage:true,animations:"disabled"});
  await page.evaluate(()=>{
    Object.defineProperty(navigator,"clipboard",{configurable:true,value:{
      writeText:async text=>{window.summaryText=text;}
    }});
    window.mockPanel({aliases:["模拟来源","模拟接收",...Array(8).fill("")]});
  });
  await page.locator(".dayLine").getByText(/模拟来源 → 模拟接收/).waitFor({timeout:6500});
  await click("导出诊断日志");
  await page.getByText(/已保存到.*诊断-test.txt/).waitFor();
  assert.deepEqual(await page.evaluate(()=>window.reportArgs),{source:0,kind:"gap"});
  await click("导出诊断日志");
  await page.getByText(/已保存到.*诊断-test.txt/).waitFor();
  assert.deepEqual(await page.evaluate(()=>window.reportArgs),{source:0,kind:"gap"});
  await click("复制汇总");
  const clipboard=await page.evaluate(()=>window.summaryText);
  assert.match(clipboard,/A → B \| .*Z \| .*Z \| 120 \| 2 \| 0 \| 1 \| 0 \| 1 \| 1/);
  assert.doesNotMatch(clipboard,/模拟来源|模拟接收|模拟完成/);
  assert.match(await page.innerText(".reportNotes"), /近 24 小时按 UTC 小时、接收方分列的计数/);
  assert.match(await page.innerText(".reportNotes"), /超出回看记录新增时长/);
  await page.setViewportSize({width:850,height:630});
  assert(await page.locator(".daily").evaluate(el=>el.scrollWidth<=el.clientWidth));
  await page.evaluate(()=>window.mockPanel({protected:true}));
  await page.getByText("已隐藏本机内容").waitFor({timeout:6500});
  assert.equal(await page.locator(".dayLine").count(),0);
  assert.doesNotMatch(await page.innerText("main"),/模拟来源|模拟接收/);
  await page.evaluate(()=>window.mockPanel({protected:false,aliases:Array(10).fill("")}));
  await page.locator(".dayLine").getByText(/A → B/).waitFor({timeout:6500});
  await page.setViewportSize({width:1050,height:850});
  await page.getByLabel("记录类型").selectOption("recovery");
  assert.match(await page.innerText(".evt"), /续查 1 页.*新候选 2 条.*跳过重复 3 次/);
  await page.getByText(/收到 3 条消息，为什么/).click();
  assert.match(await page.innerText("main"), /补入已包含在计入条数内/);
  await page.screenshot({path:".build/scan091.png",fullPage:true});
  await page.getByLabel("记录类型").selectOption("sent");
  assert.equal(await page.locator(".evt").count(), 1);
  await click("清空记录");
  await click("清空");
  assert.equal(await page.locator(".evt").count(), 0);
  assert.equal(await page.locator(".daily").count(), 0);
  await page.screenshot({path:".build/activity-empty.png",animations:"disabled"});
  await page.evaluate(()=>{window.reportFailure=true});
  await click("导出诊断日志");
  await page.getByText(/导出失败.*检查下载文件夹/).waitFor();
  assert.deepEqual(await page.evaluate(()=>window.reportArgs),{source:null,kind:"all"});
  await click("运行概览");
  await click("转发规则");
  await page.locator(".routes button").last().click();
  await page.getByRole("radio", { name: "重点摘要" }).check();
  assert.match(await page.innerText(".bubble"), /重点摘录/);
  await page.locator(".moreRules summary").click();
  await page.getByLabel("检查间隔").selectOption("60");
  await page.getByLabel("发送方式").selectOption("each");
  await page.getByLabel("免打扰", { exact: true }).check();
  await click("周一至周五");
  await page.getByLabel("复核近期私聊").check();
  await page.getByLabel("群消息（默认仅 @我）").check();
  await click("开启 B → A");
  assert.match(await page.innerText("dialog"), /60 秒检查/);
  assert.match(await page.innerText("dialog"), /周一至周五 22:00 – 次日 08:00/);
  assert.match(await page.innerText("dialog"), /额外读取/);
  await click("确认开启");
  assert.match(await page.innerText(".telemetry"), /投递\s*2 次/);
  assert.equal(await page.locator(".routes .running").count(), 2);
  await click("关闭此方向");
  await click("确认关闭");
  assert.equal(await page.locator(".routes .running").count(), 1);
  await click("停止全部转发");
  await click("全部关闭");
  await page.getByRole("button",{name:"开启 B → A",exact:true}).waitFor();
  await click("开启 B → A");
  assert.match(await page.innerText("dialog"), /周一至周五 22:00 – 次日 08:00/);
  assert.match(await page.innerText("dialog"), /60 秒检查/);
  await click("取消");
  await click("账号连接");
  await click("调换方向");
  await click("开启 B → A 提醒");
  assert.match(await page.innerText("dialog"), /60 秒检查/);
  await click("取消");
  await click("运行概览");
  await click("转发规则");
  assert.equal(await page.locator(".routes .running").count(), 0);
  await page.setViewportSize({ width: 850, height: 630 });
  assert(await page.evaluate(() => document.body.scrollWidth <= 850));
  await page.evaluate(() => window.scrollTo(0, 0));
  await page.screenshot({
    path: ".build/auto-mini.png",
    fullPage: true,
    animations: "disabled",
  });
  await page.setViewportSize({ width: 1050, height: 950 });
  await page.locator(".routes button").first().click();
  await page.getByLabel("日历提醒", { exact: true }).check();
  await page.getByLabel("提前提醒").selectOption("15");
  assert.match(await page.innerText(".pushCard"), /15 分钟后/);
  assert.doesNotMatch(await page.innerText(".pushCard"), /项目评审/);
  await page.getByLabel("附上日程标题摘录").check();
  await page.getByLabel("每日简报", { exact: true }).check();
  await page.getByLabel("每日简报时间").fill("08:45");
  await page.getByLabel("每日简报时间").blur();
  assert.match(await page.innerText(".pushCard"), /项目评审/);
  await page.mouse.move(1, 1);
  await page.evaluate(() => window.scrollTo(0, 0));
  await page.screenshot({
    path: ".build/calendar04.png",
    fullPage: true,
    animations: "disabled",
  });
  await page.getByLabel("真人私聊（含跨企业）").uncheck();
  await click("开启 A → B");
  assert.match(await page.innerText("dialog"), /每日 08:45/);
  assert.match(await page.innerText("dialog"), /包含非私密/);
  await click("确认开启");
  assert.match(await page.innerText(".telemetry"), /日历卡片\s*1 次/);
  await page.locator(".routes button").last().click();
  await page.getByLabel("日历提醒", { exact: true }).check();
  await click("开启 B → A");
  await click("确认开启");
  await click("运行概览");
  await page.locator(".cross").waitFor({ timeout: 3000 });
  await click("暂停 B → A");
  assert.equal(await page.locator(".lane .good").count(), 1);
  await click("恢复 B → A");
  assert.equal(await page.locator("dialog[open]").count(),0);
  assert.equal(await page.locator(".lane .good").count(), 2);
  await click("停止全部转发");
  await click("全部关闭");
  assert.equal(await page.locator(".cross").count(), 0);
  await click("本机设置");
  await click("检查更新");
  await click("前往下载");
  assert.equal(await page.evaluate(()=>window.openedTag), "v0.10.0");
  await click("保存本机连接");
  await page.locator(".prefs").getByText("已保存",{exact:true}).waitFor();
  await page.setViewportSize({width:850,height:630});
  await page.screenshot({path:".build/preferences.png",animations:"disabled"});
  await click("移除本机记忆");
  await click("移除");
  await page.getByText("保存本机连接").waitFor();
  await page.setViewportSize({ width: 1050, height: 744 });
  await click("账号连接");
  await page.locator("#account-0 .accountOptions > summary").click();
  await page.getByLabel("账号 A 的本机别名").fill("研发部");
  await page.getByRole("button", { name: "应用别名" }).first().click();
  await click("运行概览");
  assert.match(await page.innerText(".desk"), /研发部/);
  await click("账号连接");
  await click("收发测试");
  assert.equal(
    await page
      .locator(".directions button")
      .last()
      .getAttribute("aria-pressed"),
    "true",
  );
  await page.locator(".directions button").first().click();
  await click("生成测试短语");
  await click("只读检查");
  await page.waitForSelector(".result");
  assert.match(await page.innerText(".result"), /匹配 1 条/);
  await page.screenshot({ path: ".build/probe.png", fullPage: true });
  await click("预览提醒");
  await click("取消");
  await click("预览提醒");
  await click("确认发送");
  assert(await page.getByText("已完成", { exact: true }).isDisabled());
  await page.locator(".directions button").last().click();
  await click("生成测试短语");
  await page.locator("select").first().selectOption("group");
  await page.locator("select").last().selectOption("yes");
  await click("只读检查");
  await click("预览提醒");
  assert.match(await page.innerText("dialog"), /群内 @我/);
  await click("确认发送");
  await click("配置清单");
  assert.match(await page.innerText("main"), /127.0.0.1:17653/);
  await page.setViewportSize({ width: 850, height: 630 });
  await click("返回账号连接");
  assert(await page.evaluate(() => document.body.scrollWidth <= 850));
  await page.reload();
  await page.waitForSelector(".desk");
  await click("账号连接");
  await page.waitForSelector(".accountOptions");
  assert.equal(await page.getByLabel("账号 A 的本机别名").inputValue(), "");
  await page.locator("#account-0 .accountOptions > summary").click();
  await page.getByLabel("账号 A 的本机别名").fill("研发部");
  await page.getByRole("button", { name: "应用别名" }).first().click();
  await click("运行概览");
  assert.match(await page.innerText(".desk"), /研发部/);
  await click("账号连接");
  await click("收发测试");
  assert.equal(await page.locator(".result").count(), 0);
  await page.setViewportSize({ width: 1120, height: 875 });
  const shot = async (name) => {
    await page.mouse.move(1, 1);
    await page.evaluate(() => window.scrollTo(0, 0));
    await page.screenshot({
      path: ".build/" + name + "06.png",
      fullPage: true,
      animations: "disabled",
    });
    assert(
      await page.evaluate(
        () => document.documentElement.scrollWidth <= innerWidth,
      ),
    );
  };
  await click("账号连接");
  await click("添加账号");
  await click("连接账号 C");
  await click("还没创建应用？查看配置清单");
  await click("返回账号连接");
  assert.match(await page.innerText("dialog"), /连接账号 C/);
  await page.locator("[name=app]").fill("cli_example");
  await page.locator("[name=secret]").fill("test");
  await click("检查基础权限");
  await page.getByText("还有 4 项未获批").waitFor();
  await shot("inspect");
  await page.locator(".inspect summary").click();
  const missing = JSON.parse(await page.innerText(".inspect pre")).scopes;
  assert.deepEqual(missing.tenant, ["im:message:send_as_bot"]);
  assert.equal(missing.user.length,3);
  assert(!missing.user.includes("offline_access") && !missing.user.includes("search:message"));
  await page.locator("[name=secret]").fill("changed");
  assert.equal(await page.locator(".inspect pre").count(),0);
  await click("打开浏览器授权");
  assert.match(await page.innerText(".accounts"), /测试公司 C/);
  await page.locator("#account-0 .accountOptions > summary").click();
  await page.locator(".trust summary").first().click();
  assert.doesNotMatch(await page.innerText("main"), /验证频率|发送验证消息|接收验证/);
  assert(await page.getByText("检查应用权限", {exact:true}).first().isVisible());
  await shot("permissions");
  await click("配置清单");
  await shot("setup");
  await page.getByLabel("包含只读日历").check();
  await page.getByText("查看 8 项权限").click();
  assert.match(await page.innerText("main"), /calendar:calendar/);
  await shot("guide");
  await click("运行概览");
  await click("转发规则");
  await page.locator(".routes button").last().click();
  await page.getByLabel("默认接收账号").selectOption("1");
  await page.locator(".dest input").check();
  await shot("multi");
  await click("开启 C → B");
  assert.match(await page.innerText("dialog"), /切换时也允许/);
  await click("确认开启");
  await click("运行概览");
  await click("用研发部接收");
  await page.getByRole("button",{name:"C → A 连线设置"}).waitFor();
  await click("按各方向设置");
  await click("C → B 连线设置");
  await click("用 AI 提炼摘要");
  assert.match(await page.innerText(".suite .chooser [aria-pressed=true]"),/测试公司 C/);
  assert.equal(await page.evaluate(()=>window.modelCalls.length),0);
  await click("运行概览");
  await page.getByRole("button",{name:/开启其他方向/}).click();
  await click("开启 A → B");
  await click("确认开启");
  assert.equal(await page.locator(".flowGroup:has(.connected) .connected").count(),2);
  assert.equal(await page.locator(".flowGroup:has(.connected)").count(),1);
  await click("用销售公司接收");
  await page.setViewportSize({width:1050,height:710});
  await shot("flow");
  await click("暂停 A → B");
  assert.equal(await page.locator(".connected").count(),1);
  await click("恢复 A → B");
  await click("用研发部接收");
  assert.equal(await page.locator(".connected").count(),1);
  assert.match(await page.innerText(".flowBoard"),/待切换/);
  await page.setViewportSize({width:1120,height:875});
  await page.locator(".moreControls > summary").click();
  await page.getByLabel("会议模式").selectOption("15");
  await shot("work");
  await click("共享屏幕保护");
  assert.doesNotMatch(await page.innerText("body"), /测试公司 C|研发部/);
  await click("解除保护");
  await click("共同空档");
  await click("明天");
  await click("查找空档");
  assert.match(await page.innerText("main"), /存在跨账号重叠/);
  await shot("calendar");
  const firstTime=page.locator(".free6 b").first();
  assert.match(await firstTime.innerText(),/11:00/);
  await page.getByLabel("会前后留 10 分钟").check();
  assert.match(await firstTime.innerText(),/11:10/);
  await click("今天");
  assert.equal(await page.locator(".free6").count(),0);
  await page.setViewportSize({width:850,height:630});
  await click("AI 助手");
  await click("模型设置");
  await shot("model-settings");
  await click("取消修改");
  await click("今日决策");
  await click("从近期私聊选取");
  await click("只读查询");
  await click("加入材料");
  assert.match(await page.locator("textarea").inputValue(), /核对评审时间/);
  await shot("tasks");
  const requestBounds=await page.getByRole("button",{name:"预览请求",exact:true}).boundingBox();
  assert(requestBounds && requestBounds.y+requestBounds.height<=630);
  await page.setViewportSize({width:1120,height:875});
  await click("预览请求");
  await shot("assistant");
  await click("确认发送一次");
  assert.match(await page.innerText("main"), /模拟结果/);
  await click("消息分级");
  await click("预览请求");
  await click("确认发送一次");
  await page.getByText(/引文未匹配提交材料/).waitFor();
  assert(await page.getByRole("button",{name:"加入简报"}).isDisabled());
  await page.locator(".itemSelect input").first().check();
  await shot("priority");
  await click("加入简报");
  await page.locator(".suite .chooser > button").filter({hasText:/^B\s/}).first().click();
  assert.equal(await page.locator("textarea").inputValue(),"");
  await click("待办提取");
  await page.locator("textarea").fill("B 的专属待办");
  await click("预览请求");
  await click("确认发送一次");
  await page.getByText(/模型格式不兼容/).waitFor();
  await click("加入简报");
  await page.locator(".localBrief summary").click();
  const brief = await page.innerText(".localBrief");
  assert.match(brief,/2 个账号 · 2 项/);
  assert.match(brief,/核对评审时间/);
  assert.doesNotMatch(brief,/错误引用|不存在的引文/);
  const calls = await page.evaluate(()=>window.modelCalls);
  assert.equal(calls.length,6);
  assert(calls.slice(-2).every(r=>r.index===1 && r.text==="B 的专属待办"));
  await page.locator(".localBrief button").filter({hasText:"移除"}).first().click();
  assert.doesNotMatch(await page.innerText(".localBrief"),/核对评审/);
  await click("运行概览");
  await click("转发规则");
  await click("重点与复核");
  await click("AI 助手");
  assert.match(await page.innerText(".localBrief"), /0 个账号 · 0 项/);
  console.log("OK: selective local brief, quote check, account isolation and text fallback");
  await click("运行记录");
  await click("重点与复核");
  await shot("review");
  console.log(
    "OK: third account, target approvals, optional permissions, work, protection, availability, assistant preview",
  );
  const desktop = await b.newPage({ viewport: { width: 1050, height: 744 } });
  desktop.on("pageerror", (e) => errors.push(e.message));
  await desktop.addInitScript(desktopFixture, true);
  await desktop.goto(url);
  await desktop.waitForSelector(".accounts");
  const press = async (name) =>
    desktop.getByRole("button", { name, exact: true }).click({ timeout: 3000 });
  await desktop.screenshot({ path: ".build/connect.png", animations: "disabled" });
  await press("查看创建步骤");
  await press("返回账号连接");
  await desktop.waitForSelector(".accounts");
  const tray = (page, index = 0, failed = false) =>
    desktop.evaluate(
      (detail) => {
        window.dispatchEvent(new CustomEvent("bridge:navigate", { detail }));
      },
      [page, index, failed],
    );
  assert(await desktop.getByRole("button", {name:"运行记录", exact:true}).isVisible());
  assert(await desktop.getByRole("button", {name:"共同空档", exact:true}).isVisible());
  assert(await desktop.getByRole("button", {name:"AI 助手", exact:true}).isVisible());
  assert.doesNotMatch(
    await desktop.innerText("body"),
    /离线体验|添加账号|测试续期|验证频率/,
  );
  await tray(3, 1);
  await desktop.getByRole("button", { name: "去连接账号" }).waitFor();
  await desktop.screenshot({path:".build/welcome.png",animations:"disabled"});
  await tray(4, 0, true);
  await desktop.getByText(/快捷操作未完成/).waitFor({ timeout: 3000 });
  assert.match(await desktop.innerText(".prefs"), /双鸽图标/);
  await tray(6);
  await desktop
    .getByRole("heading", { name: "运行记录", exact: true })
    .waitFor({ timeout: 3000 });
  await tray(1);
  await press("返回账号连接");
  await desktop.waitForSelector(".accounts");
  await tray(9);
  await press("返回转发规则");
  await desktop.getByRole("button", {name:"去连接账号"}).waitFor();
  await tray(0);

  const appField = desktop.locator("dialog [name=app]");
  const secretField = desktop.locator("dialog [name=secret]");
  await press("连接账号 A");
  await appField.fill("wrong-field");
  await secretField.fill("sample-only");
  await press("打开浏览器授权");
  assert.match(await appField.evaluate(el => el.validationMessage), /cli_/);
  await appField.fill("cli_example");
  await secretField.fill("cli_example");
  await press("检查基础权限");
  assert.match(await secretField.evaluate(el => el.validationMessage), /App ID/);
  assert.equal(await desktop.evaluate(() => window.calls.filter(x => x.op === "connect").length), 0);
  await secretField.fill("sample-only");
  await press("还没创建应用？查看配置清单");
  await press("返回账号连接");
  assert.equal(await appField.inputValue(), "cli_example");
  assert.equal(await secretField.inputValue(), "");
  await secretField.fill("sample-only");
  await desktop.evaluate(() => { window.failNextLogin = true; });
  await press("打开浏览器授权");
  await desktop.getByText(/模拟授权取消/).first().waitFor({ timeout: 3000 });
  await press("连接账号 B");
  assert.equal(await appField.inputValue(), "");
  await press("取消");
  await press("连接账号 A");
  assert.equal(await appField.inputValue(), "cli_example");
  assert.equal(await secretField.inputValue(), "");
  await desktop.keyboard.press("Escape");
  console.log("OK: local validation, account-specific retry and clearing secrets");

  for (const id of ["A", "B"]) {
    await press("连接账号 " + id);
    assert.equal(await appField.inputValue(), "");
    await desktop.locator("[name=app]").fill("cli_example");
    await desktop.locator("[name=secret]").fill("mock-only");
    await press("打开浏览器授权");
    if (id === "A") await desktop.getByLabel("账号 A 的名称").fill("研发部");
    await press("确认本人");
    if (id === "A") {
      assert.equal(await desktop.getByText("发送验证消息").count(), 0);
      await desktop.getByText("研发部", {exact:true}).first().waitFor({timeout:3000});
      await desktop.screenshot({path: ".build/account-first.png", animations: "disabled"});
    }
  }
  assert.equal(await desktop.locator("[name=pin]").count(), 0);
  assert.doesNotMatch(await desktop.innerText("main"), /验证码|发送验证消息|接收验证/);
  await press("共同空档");
  await desktop.locator(".missingCalendar").last().click();
  await desktop.locator("#account-1 .calAuth").waitFor({timeout:3000});
  await desktop.locator("#account-1 .accountOptions > summary").click();
  await press("调换方向");
  assert(await desktop.getByText("开启 B → A 提醒", {exact:true}).isVisible());
  const cardA = await desktop.locator("#account-0").boundingBox();
  const cardB = await desktop.locator("#account-1").boundingBox();
  assert(cardB.x + cardB.width < cardA.x);
  assert.match(await desktop.innerText("#account-1"), /消息来源/);
  assert.match(await desktop.innerText("#account-0"), /接收提醒/);
  await press("开启 B → A 提醒");
  assert.match(await desktop.innerText("dialog"), /来源\s+账号 B[\s\S]*接收\s+账号 A · 研发部/);
  await press("取消");
  await press("调换方向");
  await desktop.setViewportSize({ width: 850, height: 630 });
  const startButton = desktop.getByRole("button",{name:"开启 A → B 提醒",exact:true});
  const bounds = await startButton.boundingBox();
  assert(bounds && bounds.y >= 0 && bounds.y+ bounds.height <= 630);
  assert.match(await desktop.innerText(".quickStart"), /研发部/);
  await desktop.mouse.move(1,1);
  await desktop.screenshot({ path: ".build/start-step.png", animations:"disabled" });
  const detailsA = desktop.locator("#account-0 .accountOptions > summary");
  await detailsA.click();
  await desktop.locator("#account-0 .trust summary").click();
  assert(await desktop.locator("#account-0").evaluate(el => el.scrollWidth <= el.clientWidth + 1));
  await detailsA.click();
  await desktop.locator(".quickOptions summary").click();
  const reviewOption = desktop.getByLabel("复核近期私聊（可选）");
  assert(!(await reviewOption.isChecked()));
  const oneDay = desktop.getByLabel("仅运行 24 小时，到期自动关闭");
  assert(!(await oneDay.isChecked()));
  await oneDay.check();
  await reviewOption.check();
  await press("开启 A → B 提醒");
  assert.match(await desktop.innerText("dialog"),/额外读取最近 5 分钟/);
  assert.match(await desktop.innerText("dialog"),/暂停、休眠和重启都不会延长/);
  await press("取消");
  await oneDay.uncheck();
  await reviewOption.uncheck();
  const actions = async () => desktop.evaluate(() => window.calls);
  assert.equal((await actions()).filter((x) => x.op === "enable").length, 0);
  assert.deepEqual(
    (await actions()).filter((x) => ["challenge","verify","preflight"].includes(x.op)),
    [],
  );
  await press("开启 A → B 提醒");
  await press("确认开启");
  await desktop.locator(".lane").first().waitFor();
  assert.deepEqual((await actions()).at(-1), {
    op: "enable",
    index: 0,
    rule: {
      target: 1,
      also: 0,
      dm: true,
      mode: "count",
      enabled: true,
      interval: 30,
      verify: false,
      calendar: null,
      group: false,
      external: false,
      quiet: null,
      separate: false,
    },
  });
  await press("停止全部转发");
  await press("全部关闭");
  const reopen = desktop.getByRole("button",{name:"开启 A → B",exact:true});
  await reopen.waitFor();
  const box = await reopen.boundingBox();
  assert(box && box.y >= 0 && box.y + box.height <= 630);
  await desktop.mouse.move(1,1);
  await desktop.screenshot({path:".build/reopen.png",animations:"disabled"});
  assert(await reopen.evaluate(el => getComputedStyle(el).backgroundColor !== "rgba(0, 0, 0, 0)"));
  await press("用研发部接收");
  assert.equal(await reopen.count(),0);
  assert.equal(await desktop.getByRole("button",{name:"开启 B → A",exact:true}).count(),1);
  assert.equal((await actions()).filter(x=>x.op==="enable").length,1);
  await press("按各方向设置");
  await press("本机设置");
  await press("开启转发");
  await press("开启 A → B");
  await press("确认开启");
  await desktop.screenshot({path:".build/running098.png", animations:"disabled"});
  await press("暂停转发");
  await press("恢复转发");
  await press("A → B 连线设置");
  await press("关闭 A → B");
  await press("确认关闭");
  await reopen.waitFor();
  await press("开启 A → B");
  await press("确认开启");
  assert(!(await actions()).some(x => ["verify","challenge","preflight"].includes(x.op)));
  await tray(3, 1);
  await desktop.waitForSelector(".routes");
  assert.match(await desktop.innerText(".preview"), /发给研发部/);
  await tray(3, 0);
  await desktop
    .getByText("发给账号 B", { exact: true })
    .waitFor({ timeout: 3000 });
  await press("账号连接");
  await desktop.locator("#account-0 .accountOptions > summary").click();
  await press("断开");
  await press("确认断开");
  await desktop
    .getByText("连接账号 A", { exact: true })
    .waitFor({ timeout: 3000 });
  assert.deepEqual(errors, []);
  console.log(
    "OK: first run, role switch, receiver only, opt-in, counting defaults, native navigation and both directions",
  );
} finally {
  await b.close();
  srv.httpServer.close();
}
