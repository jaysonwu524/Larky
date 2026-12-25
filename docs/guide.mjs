import {chromium} from 'playwright-core';
import {readFileSync} from 'node:fs';
const img=name=>'<img src="data:image/png;base64,'+readFileSync(new URL(name+'06.png',import.meta.url)).toString("base64")+'">';
const pages=[];
function page(section,title,lead,content){
 pages.push(`<section><header><b>Larky</b>　 /　 ${section}<em>桌面使用说明书　 0.9.14</em></header><main><h1>${title}</h1><p class="lead">${lead}</p>${content}</main><footer>飞书中国大陆版　 ·　 macOS / Windows　 ·　 界面使用示例数据 <em>${String(pages.length+1).padStart(2,'0')}</em></footer></section>`);
}
page('快速开始','让多个飞书账号的提醒汇到一处','例如，你正在用 B 办公。A 和 C 收到符合规则的私聊后，B 所属企业的机器人分别发来卡片，标出来源和条数。',`
${img('tools')}
<h2>已经建好飞书应用</h2>
<ol><li>在一台电脑安装新版本。先从旧版菜单退出，避免多开。旧版本仅保存在内存的授权会随退出结束。</li>
<li>在「账号连接」逐个连接 A 和 B，核对账号和企业，可填名称，再点「确认本人」。需要 C 时点「添加账号」。</li>
<li>核对方向，点「开启 A → B 提醒」。每 30 秒检查真人私聊，仅发计数。「更多选项」可设置私聊复核或仅运行 24 小时。</li>
<li>在「运行概览」检查上次检查时间。关闭主窗口后服务继续运行。账号确认后会自动记住。开启时自动检查机器人发送权限。</li></ol>
<aside>日历、别名和机器人测试在「账号设置」中。在「账号连接」打开收发测试。AI 助手和共同空档在左侧直接打开。</aside>
<p><b>Mac 钥匙串弹窗</b>　自动访问受阻后，到「本机设置」手动恢复连接或重试保存。首次迁移时可能逐项询问，保存变更后会合并飞书记录。</p>
<p><b>导出诊断日志</b>　退出前在「运行记录」选来源和明细类型，点「导出诊断日志」。TXT 存入系统下载文件夹，含状态、异常、UTC 时间和计数，分享前请核对。</p>
<h2>按需查阅</h2>
<p>02　安装和后台运行　　 03　配置飞书应用　　 04–05　后台配置<br>06　重新开启与授权　　　　 07　多主体转发规则　 08　会议与复核<br>09　日历和共同空档　　 10　自带模型助手　　 11　故障、隐私和卸载</p>`);
page('安装','关掉窗口后继续运行','应用需要当前系统用户保持登录，电脑处于唤醒且联网的状态。每个方向只在一台电脑开启，避免重复提醒。',`
<h2>Mac · Apple Silicon，macOS 13 或更新版本</h2>
<p>打开 DMG，把 Larky 拖入「应用程序」，从固定位置启动。双鸽图标常驻顶部菜单栏。关闭窗口会隐藏 Dock 图标，点双鸽图标选择「运行概览」可重新打开。</p>
<h2>Windows · x64</h2>
<p>运行 setup.exe，安装到当前用户的应用目录。需要 Microsoft Edge WebView2 Runtime。缺少组件时按提示从微软官网下载。升级或卸载前请从右下角托盘退出应用。若提示正在运行，退出后点「重试」。</p>
<aside>内测版本。Mac 为临时签名，未公证。Windows 未签名、未上真机验收。若公司策略阻止启动，请联系 IT 核验来源和签名，保留系统安全设置。</aside>
<h2>日常操作</h2>
<table>
<tr><th>目的</th><th>操作和效果</th></tr>
<tr><td>随登录启动</td><td>先保存连接并启用规则，再打开「登录系统时启动」。未保存或没有运行规则时，登录后会打开主窗口。</td></tr>
<tr><td>检查更新</td><td>在「本机设置」检查正式版，按需开启每日检查。点「前往下载」打开 GitHub 发布页，退出旧版再安装。</td></tr>
<tr><td>调整提醒</td><td>点方向子菜单，修改频率、合并方式、日历提前时间，或缩小内容范围。扩大权限需要回主窗口确认。</td></tr>
<tr><td>临时停用</td><td>暂停一个或全部方向。恢复时再检查授权，只处理恢复后的新消息。暂停期间不会补发。</td></tr>
<tr><td>彻底停止</td><td>先「停止全部转发」，再从系统菜单退出。仅退出会结束本次进程，已保存的启用规则下次仍可恢复。</td></tr>
</table>
<p>从 Lark Bridge 升级时请先退出旧版。Mac 上若已设置登录启动，先在旧版关闭，安装 Larky 后重新开启。睡眠、关机、注销时无法检查。唤醒后回看范围有限，长时间离线请回飞书原账号核对。</p>`);
page('飞书应用','每个独立企业配置一次','已有应用可直接连接。同一租户的不同本人身份请复用同一个应用，分别授权。跨企业传递内容前先取得相应许可。',`
<ol><li>在「账号连接」点「查看创建步骤」或「配置清单」，打开 <a href="https://open.feishu.cn/app">飞书开发者后台</a>，核对企业，创建企业自建应用，启用机器人，可用范围限制到本人。</li>
<li>在「安全设置」登记下方重定向地址，末尾不加斜杠。若有刷新用户令牌开关，请开启。</li></ol>
<code>http://127.0.0.1:17653/oauth/callback</code>
${img('setup')}
<p>3　按需勾选只读日历，复制权限 JSON，在「权限管理 → 批量导入/导出」导入。核对应用与用户身份权限，按企业流程审批并发布。基础提醒无需事件订阅或公网回调。</p>
<p>4　在「凭证与基础信息」取 App ID 与 App Secret，只填到本机。点「检查基础权限」可复制未获批项，回后台核对后再导入。机器人、回调和个人授权需单独确认。查看清单或授权失败后可重用 App ID，密钥需重填。</p>`);
page('后台配置','按角色核对飞书权限','先进入正确企业的开发者后台，在自建应用里启用机器人，再打开权限管理。',`
<table><tr><th>身份</th><th>权限名称</th></tr>
<tr><td>应用</td><td>im:message:send_as_bot</td></tr>
<tr><td>用户</td><td>offline_access、search:message、im:message:readonly<br>im:message.p2p_msg:get_as_user<br>im:message.group_msg:get_as_user</td></tr>
<tr><td>用户 · 可选日历</td><td>calendar:calendar:read、calendar:calendar.event:read</td></tr></table>
<aside>在桌面应用的配置清单复制权限 JSON，批量导入后核对审批状态。确认版本已发布且本人在可用范围内。</aside>
<h2>断网或暂时缺少详情时</h2>
<p>运行概览会显示待核对和超时条数。每个来源把已发现的候选标识暂存于内存，最多 300 条，每轮核对 20 条，最长回看 15 分钟。停止、暂停、切换目标、进入免打扰检查或退出会清空队列。飞书从未返回的消息仍有可能漏报。</p><h2>为每个群选择提醒内容</h2>
<p>在「转发规则」中逐群选择仅 @我、含关键词、全部支持的消息或关闭。关键词按任一匹配，只看文字。关键词和全部模式会扩大搜索范围，仅核对已选群详情。点「保存筛选」后再核对方向并开启。外部范围须单独确认。</p>`);
page('后台配置','回调和外部群发布开关','本机只需要固定回调地址。外部群范围还要在飞书版本发布页面单独确认企业策略。',`
<h2>安全设置 → 重定向 URL</h2><p>完整复制下方地址，保留协议、端口和路径。在版本管理与发布中核对外部群和外部用户交互开关。</p>
<code>http://127.0.0.1:17653/oauth/callback</code>
<p>不要把 App Secret、验证码或带参数的回调地址发到聊天中。请自行核对双方企业的发布范围与共享策略，桌面端无法检测全部策略。</p>
<h2>从测试到开启外部群提醒</h2>
<ol><li>在「转发规则」选好方向，点「外部群提醒」。快速设置仅修改本次草稿，默认只发条数。</li>
<li>点「去测试」或「重新测试」，生成短语。请另一位用户在目标群直接 @你，空一格再发一次短语。</li>
<li>核对「包含外部群 / 外部成员」已勾选，点「只读检查」。15 分钟内完整匹配一条后返回，核对群尾号和双方企业策略，再点「确认群」。</li>
<li>每个来源最多 20 个群。添加其他群时请重新生成短语，每个群单独确认外部范围。重新核对卡片内容和接收方，确认开启。默认仅直接 @我，普通消息需另选关键词或全部模式。旧版未记录外部范围的规则需要重新核验。</li></ol>
<h2>机器人权限与测试卡</h2>
<p>开启前自动查询默认及备选接收账号的机器人发送权限，不发送测试卡。需要实际确认收卡时，展开接收方的「账号设置」，点「测试机器人」，确认后会给本人发送一张不含聊天内容的卡片。</p>
<p>运行中点「测试卡片」，确认后可收到当前模式的模拟示例。每个接收账号每分钟可测试一次。测试失败时，请先核对机器人会话，再确认机器人已开启、发送权限已批准、版本已发布且本人在可用范围内。飞书受理不保证客户端弹窗。</p>
`);

page('日常操作','关闭转发后，怎样重新开启？','打开「运行概览」，找到你要的方向。箭头左侧是消息来源，右侧是接收提醒的账号。',`
${img('period')}
<h2>按需开启或暂停</h2>
<table>
<tr><th>操作</th><th>步骤</th></tr>
<tr><td>重新开启</td><td>点对应连线的「开启转发」，核对接收账号和提醒范围，点「确认开启」。关闭会保留规则。重新开启后持续运行，只提醒新消息。</td></tr>
<tr><td>暂停和恢复</td><td>点「暂停转发」，回来后点「恢复转发」。多个方向运行时，可单独暂停某个方向。暂停期间的消息不会补发。</td></tr>
<tr><td>修改规则</td><td>运行中可直接修改内容和频率。更换接收人或范围时先关闭方向。</td></tr>
</table>
<p>账号确认后自动记住本机连接。飞书仍可能因凭据到期、撤销或企业策略变化而要求重新授权。在「账号设置 → 权限与授权」点「重新授权此身份」。</p>`);
page('消息卡片','从两个账号扩展到十个','A–J 是本机位置。别名显示在提醒卡片上，可在账号设置中修改。开启前核对企业和账号尾号。',`
${img('routes')}
<h2>固定汇聚与快捷切换</h2>
<p>每个来源有一个默认接收账号。将 A、C 都设为发给 B 即可汇聚到 B。在「按各方向设置」下，各方向独立运行，不会同时向多个目标群发。</p>
<p>要让 C 也能发给 A，在 C 的设置中勾选 A 并确认。点 A 的头像后，只有获准发往 A 的方向会运行，从切换时刻开始计数。修改范围前先选「按各方向设置」，再关闭对应方向。</p></p>
<h2>在「自定义提醒」预览卡片</h2>
<table>
<tr><td>仅提醒</td><td>来源别名或账号字母、消息类型和条数，默认不含姓名和正文。</td></tr>
<tr><td>消息预览</td><td>取本批最新可预览文字，含富文本中的纯文字，最多 80 字。</td></tr>
<tr><td>重点摘要</td><td>本机选择涉及时间、请求或行动的原句，最多 3 段，每段 60 字。</td></tr>
<tr><td>合并简报</td><td>同一轮同一会话的第一条和最近两条，各最多 48 字。</td></tr>
</table>
<p>检查间隔可选 15、30、60、120 秒，默认 30 秒。可选逐条或按会话合并。静音、已读消息也可能提醒。图片等只计数，机器人、自发消息、已识别的受限内容会被排除。私聊可以来自另一家已连接企业。</p>
<aside>每个来源最多核验 20 个群。在「收发测试」生成短语，用群内实际 @ 本人加短语验证，单一明确匹配后确认群。需要外部成员时同时勾选外部范围，并在飞书发布页允许机器人加入外部群和与外部用户交互。</aside>`);
page('会议与复核','开会时少打扰，事后核对条数','打开「重点与复核」，按来源选择关键词、联系人或已确认群的直接提及。规则仅作用于已允许的消息。',`
${img('control')}
<p><b>会议模式</b>　展开运行概览下方的「会议模式与共享屏幕保护」或从系统菜单选择 15、30、60 分钟。重点即时提醒，普通消息会后复查并合并计数。日历照常提醒。每个来源暂存最多 60 条的必要标识，不留正文。暂停、切换、超时或退出可能无法汇总。免打扰按开始日跨夜，期间消息不补发。菜单可开启夜间预设。</p>
<p><b>共享屏幕保护</b>　共享前开启并确认窗口已隐藏敏感信息。新卡片只保留计数或日程时间等信息，AI 暂停。旧卡片和其他应用通知仍可能显示，建议同步开启系统专注模式。</p>
<p><b>核对漏报</b>　首次设置或转发偏好可开启「复核近期私聊」。只读复核可查看最近 5 分钟内最多 3 个已识别的私聊，每个最多 50 条。发现候选后，60 秒内确认才补发计数。自动检查仍会继续，已处理或撤回项会跳过。</p>
<aside>「立即检查并按规则提醒」会按原设置发送。搜索从未发现的会话无法复核。飞书受理一张卡片可能包含多条消息，受理也无法证明已弹窗。</aside>`);
page('日历','看共同空档，按需接收会前卡片','在飞书后台给来源应用增加两项日历只读权限并发布，再在账号下点「授权只读日历」，核对同一身份。',`
${img('planner')}
<p><b>共同空档</b>　选择已授权的主日历、今天或明天 09:00–18:00，以及 30、45 或 60 分钟。可给会前后各留 10 分钟。点「查找空档」后最多列出 3 段，只复制日期、时段和时区。3 分钟后重新查询。只读查询不会发送卡片或预订会议。</p>
<p><b>跨账号提醒</b>　在「转发规则」单独勾选日历，可仅开日历。选择提前 5、10、15、30、60 分钟。默认隐藏标题，私密日程始终隐藏。每日简报在设定后 15 分钟内尝试，最多列 6 项，全天项只计数。</p>
<p><b>改期或取消</b>　可选发送无标题更正，仅跟踪本次连续运行中已提醒、尚未开始且可唯一对应的实例。不会根据缺失推断取消。跨出查询范围或重复实例不明确可能漏报。</p>
<p><b>本机再提醒</b>　在系统菜单的方向下选择已提醒且时间足够的日程，可设 5 分钟后或开始前 2 分钟。每方向保留一次，复查后在菜单顶部显示并请求系统提示。能否看到提示取决于系统设置。</p>`);
page('AI 助手','用自己的模型分析选定材料','每个主体单独配置一个模型。消息转发和 AI 调用互相独立，助手只在你确认预览后提交一次。',`
<p><b>连接模型</b>　选来源，填写兼容 OpenAI Chat Completions 的 API 地址、模型 ID 和 Bearer API Key。接受以 /v1 结尾的基础地址或完整 /chat/completions 地址。远程需要 HTTPS，本机回环可用 HTTP 且免密。测试连接会预览固定的 hello 请求，确认后可能计费。</p>
${img('priority')}
<p><b>选择材料</b>　可以粘贴，也可以点击「从近期私聊选取」，确认后只读查询最近 30 分钟最多 12 个候选。可能含外部联系人，搜索可能不完整。每条最多 1000 字，合计 12000 字。</p>
<p><b>核对后提交</b>　检查服务地址、指令和材料。预览 5 分钟内限用一次。选消息分级或待办提取时，先复核引文，再勾选并加入简报。</p>
<p><b>本机简报</b>　切换账号单独分析，仅保留已加入的结果。展开简报可移除或复制，汇总不调用模型。离开助手或开启屏幕保护会清空。</p>
<aside>即使自动遮盖也可能留下机密。请先确认企业许可及服务商留存规则。失败的提交也占本机次数，按所报总 tokens 与单价估算的费用仅供参考。</aside>`);
page('维护','出现异常时，从哪里查起','「运行记录」按来源汇总本次运行近 24 小时内的消息、消息卡、日历卡和异常。每来源保留 100 条明细。TXT 导出还按 UTC 小时、接收方汇总近 24 小时的计入、卡片、过滤、搜索重复、受限复核和新增漏查时长，不含聊天正文或密钥。',`
<table>
<tr><th>现象</th><th>先检查</th></tr>
<tr><td>授权失败</td><td>20049 表示登录安全校验失败。关闭旧授权页，从桌面应用重新连接。其他错误先检查企业身份、应用发布范围和回调地址。</td></tr>
<tr><td>没收到卡片</td><td>核对机器人能力、应用身份发送权限、接收账号、当前工作账号和免打扰。再检查搜索、历史复核权限和企业配额。</td></tr>
<tr><td>条数少了</td><td>在「运行记录」核对计入和投递。断网或休眠后最多回看 15 分钟，可筛选「超出回看范围」，到飞书核对标注的时段。补入已计入总数。</td></tr>
<tr><td>投递未确认</td><td>先去接收方机器人会话核对，避免重复。方向停止后需要手动重新开启，已提交的卡片无法撤回。</td></tr>
<tr><td>重启又要连接</td><td>核对保存状态、系统用户和凭据库。旧版仅本次运行的连接不能迁移。飞书授权到期时重新授权。</td></tr>
<tr><td>模型请求失败</td><td>检查地址是否重复拼接、模型 ID、额度和凭据。重定向会被拒绝。超时不自动重试，先核对服务商账单。</td></tr>
</table>
<h2>清除凭据和卸载</h2>
<ol><li>停止全部转发，关闭登录启动。逐个进入「AI 助手 → 模型设置 → 删除配置」，移除另存的模型密钥。</li>
<li>到「本机设置」移除保存，再从菜单退出。仅移除保存时，本次进程内的连接仍有效。必要时在飞书侧单独撤销应用授权。</li>
<li>Mac 移除应用，Windows 使用系统卸载。系统拒绝删除时检查凭据库中的 local.larkbridge.desktop.v2 和 local.larkbridge.model.v1。应用数据目录可能保留按主体隔离的用量统计。</li></ol>
<aside>切勿将密钥、验证码或带参数的授权回调发给他人。如有密钥曾在聊天中出现，建议轮换并重新配置。遇到问题仅分享脱敏后的时间、类型、数量与错误码。</aside>`);
const html=`<!doctype html><html lang="zh-CN"><meta charset="utf-8"><title>Larky 0.9.14 · 桌面使用说明书</title><style>
@page{size:A4;margin:0}*{box-sizing:border-box}body{margin:0;color:#173737;font:14px/1.65 "PingFang SC","Microsoft YaHei","Noto Sans CJK SC",sans-serif}section{height:296.8mm;width:210mm;position:relative;break-after:page;padding:13mm 17mm 15mm}section:last-child{break-after:auto}header,footer{font-size:12px;letter-spacing:.6px;color:#517071}header{border-bottom:1px solid #bed6d1;padding-bottom:11px}header b{color:#006c5f;font:700 18px Arial}footer{position:absolute;bottom:10mm;left:17mm;right:17mm;border-top:1px solid #bed6d1;padding-top:10px}em{float:right;font-style:normal;color:#006c5f}h1{font-size:30px;letter-spacing:-.6px;margin:22px 0 6px;line-height:1.45}h2{font-size:18px;color:#005f54;margin:18px 0 4px}.lead{font-size:16px;line-height:1.65;color:#426465;margin:0 0 17px}p{margin:11px 0}ol{margin:8px 0 12px;padding-left:24px}li{padding-left:5px;margin:6px 0}li::marker,b,a{color:#006c5f;font-weight:600}img{display:block;max-width:100%;max-height:459px;margin:12px auto;border:1px solid #dbe6e2;border-radius:8px}table{width:100%;border-collapse:collapse;margin:14px 0}td,th{padding:9px 10px;text-align:left;border-bottom:1px solid #d5e1df;vertical-align:top}td:first-child,th:first-child{width:145px;font-weight:600}th{background:#e9f5f1}aside,code{display:block;background:#edf7f5;padding:12px 16px;border-left:3px solid #008674;color:#144f46;margin:15px 0}code{font:15px Menlo,monospace}section:first-child img{max-height:252px}section:nth-child(6) img,section:nth-child(7) img{max-height:466px}section:nth-child(8) img{max-height:433px}section:nth-child(9) td{padding:7px 10px}.shotgrid{display:grid;grid-template-columns:1fr 1fr;gap:12px}.shotgrid figure{margin:0}.shot{max-height:205px;margin:0 auto;object-fit:contain}.shotgrid figcaption,.caption{font-size:11px;color:#517071;margin:4px 0 10px}section:first-child img:not(.shot){max-height:216px}section:nth-child(7) img:not(.shot){max-height:260px}section:nth-child(7) td{padding:6px 10px}section:nth-child(7) h2{margin-top:12px}</style>${pages.join('')}</html>`;
const b=await chromium.launch({channel:"chrome"});
try{
const p=await b.newPage();await p.setContent(html);await p.emulateMedia({media:"print"});
const gaps=await p.evaluate(()=>Array.from(document.querySelectorAll("section"),s=>Math.round(s.querySelector("footer").getBoundingClientRect().top-s.querySelector("main").getBoundingClientRect().bottom)));
console.log('Page clearances',gaps);
if(Math.min(...gaps)<6)throw Error("footer overflow");
await p.pdf({path:'docs/guide.pdf',printBackground:true,preferCSSPageSize:true,tagged:true});
}finally{await b.close()}
