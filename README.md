<p align="center"><img src="public/larky.svg" alt="" width="78"></p>
<h1 align="center">Larky</h1>
<p align="center"><strong>多个飞书账号，一处收提醒。</strong></p>
<p align="center">
  <a href="https://github.com/jaysonwu524/Larky/releases/tag/v0.9.14">下载 0.9.14 内测版</a> ·
  <a href="docs/10-setup-guide.md">飞书配置清单</a> ·
  <a href="docs/04-pilot.md">使用指南</a> ·
  <a href="docs/14-v1-release-readiness.md">1.0.0 发布清单</a> ·
  <a href="https://github.com/jaysonwu524/Larky/actions/workflows/desktop.yml">构建记录</a>
</p>

在销售公司的飞书账号办公时，研发部有三条新私聊。Larky 可以让销售公司的机器人给你发一张「研发部 · 3 条新私聊」卡片。你决定何时切回原账号处理。

支持 **2–10 个中国大陆飞书账号**。应用在自己的电脑上运行，默认只发来源、类型和条数。下载诊断日志会额外保留按小时统计的近 24 小时计数。下图使用模拟账号。

![研发部和测试公司 C 的消息都汇入销售公司](docs/flow.png)

## 下载和安装

| 系统 | 试用包 | 安装方式 |
| --- | --- | --- |
| macOS 13 及以上 · Apple Silicon | [Mac 版 ZIP](https://github.com/jaysonwu524/Larky/releases/download/v0.9.14/Larky-0.9.14-Mac-arm64-trial.zip) | 解压后打开 DMG，把 Larky 拖到「应用程序」。临时签名，未经 Apple 公证。 |
| Windows x64 | [Windows 版 ZIP](https://github.com/jaysonwu524/Larky/releases/download/v0.9.14/Larky-0.9.14-Windows-x64-trial.zip) | 解压后运行 Setup.exe，需要 Microsoft Edge WebView2 Runtime。内测包未签名，待 Windows 真机验收。 |

每份 ZIP 都有安装程序、图文说明书、离线试用记录表和校验文件。系统或企业策略阻止安装时，请联系 IT 核验。应用内「检查更新」只查正式版，内测版请从 [Releases](https://github.com/jaysonwu524/Larky/releases) 下载。

**升级前先从菜单栏或托盘退出旧版。** 从 Lark Bridge 迁移时，如启用了登录启动，请先在旧版关闭，安装后按需重新开启。两版沿用同一套本机连接和规则，Mac 可能重新请求钥匙串访问。请勿同时启动两版或在迁移后降级。

## 第一次收到提醒

1. **准备应用。** 每家企业在[飞书开放平台](https://open.feishu.cn/app)创建一个自建应用，启用机器人。在 Larky「账号连接」点「查看创建步骤」，复制权限 JSON 和回调地址。确认应用已发布，对本人可用。[逐步配置](docs/10-setup-guide.md)
2. **连接两个账号。** 左边连接想关注的账号 A，右边连接常用账号 B。分别核对企业和身份，可填别名。密钥只在本机输入。若授权失败，重新打开同一账号时会保留 App ID，需重填密钥。
3. **确认方向。** 点击「开启 A → B 提醒」，核对范围和接收方。想先试一天，可在「更多选项」勾选「仅运行 24 小时」。关闭转发后，回到「运行概览」点击连线上的「开启转发」即可重新开启。

## 还能做什么

| 需求 | 入口和效果 |
| --- | --- |
| 看一眼消息内容 | 「自定义提醒」可选消息预览、重点摘要或合并简报。开启这三种模式会跨账号发送文字摘录。 |
| 关注群内提及 | 「账号连接 → 收发测试」逐群添加。可选直接 @我、关键词或全部支持的消息，外部范围需单独确认。 |
| 协调多个日历 | 「账号设置」授权只读日历，可设置会前提醒、日程变化更正和每日简报。「共同空档」对照忙闲时间。 |
| 切换办公账号 | 在概览点接收账号头像，切换已获准的方向。菜单栏和托盘可暂停、恢复或开启共享屏幕保护。 |
| 整理会议与待办 | 「AI 助手」可按账号配置兼容 OpenAI 的模型。选取材料、预览请求，确认后才发送给模型服务商。 |

<details>
<summary>查看消息预览、共同空档和 AI 助手截图</summary>

![卡片内容选择与预览](docs/routes06.png)
![共同空档](docs/planner06.png)
![AI 助手](docs/priority06.png)

</details>

## 常见问题

**三条私聊只收到一张卡片？** 同一会话在同一轮内会合并。先到「运行记录」看计入条数，再把卡片显示的条数相加。试用包里的「试用记录.html」可帮你核对，关闭页面前点「下载试用记录」。

**机器人没发卡？** 展开接收账号的「账号设置」，点「测试机器人」。若测试卡能到，再核对方向、群筛选、免打扰和最近检查时间。测试卡只验证接收端。

**关掉窗口后还能收到吗？** 关窗后应用在后台继续工作。电脑需保持唤醒和联网。退出应用会停止检查，登录启动和本机记忆可在「本机设置」分别管理。

**会自动把聊天发给 AI 吗？** 默认计数和本机摘录均不调用模型。AI 助手只在你确认请求后提交材料，外部模型可能计费。

**怎样测提醒延迟？** 在 GitHub 打开[离线送达记录表](docs/latency.html)，点击下载原始文件，在本地浏览器打开。每次独立提醒点两次计时，也可粘贴秒数。记录按设备和方向分组，关页前下载 TXT。页面不发送消息，测试账号需自行获准。

## 数据和限制

- 飞书应用密钥和续期凭据保存在系统凭据库。请遵守各企业的跨组织数据共享规定。计数模式仍需要在本机读取消息以完成筛选。
- 默认每 30 秒检查一次，飞书搜索索引、限流和电脑休眠可能造成延迟或遗漏。单轮最多回看 15 分钟。请避免在多台电脑同时启动相同方向。
- 在「运行记录」可以导出脱敏 TXT。请在退出前导出，分享前核对时间与计数。公开 Issue 中请勿粘贴密钥、验证码、带参数的回调地址或真实聊天截图。

## 开发与打包

准备 Node.js 22、Rust 1.89.0、Python 3.11+、Chrome 和 [Tauri 2 系统依赖](https://v2.tauri.app/start/prerequisites/)。前端测试使用模拟身份，Rust 测试使用本地模拟服务和内存凭据库。

```sh
python3 -B packaging/release.py versions
python3 -B tests/test_release.py
npm ci
npm run build
npm run test:ui
node tests/latency.mjs
cargo test --locked --manifest-path src-tauri/Cargo.toml
node docs/guide.mjs
npm run tauri -- dev
```

[GitHub Actions 工作流](.github/workflows/desktop.yml) 会在推送 main、提交 PR 或手动运行时构建。版本标签不再重复启动整套桌面构建，发布验收工作流会单独检查已发布的 Windows 下载包。首先生成 PDF 并运行界面测试，再并行打包。macOS 使用 Apple Silicon 构建机，Windows 使用 Ubuntu、MinGW 和 NSIS 交叉构建。两个安装包内嵌同一份 PDF，校验通过后生成合并下载包。最后在干净的 Windows 机器上解压刚生成的 ZIP，安装并启动 Larky。构建无需飞书账号、模型密钥或签名证书。

全套通过后，从该次运行的 `release-files` 产物下载已经核验的 3 个 ZIP、PDF 和总校验表。解开 Actions 的外层压缩包，保留内部 ZIP，在同一提交下运行 `python3 -B packaging/release.py verify 目录路径` 复核。CI 不会自动发布。构建产物有保存期限，仓库维护者可在 Actions 选择 Run workflow 重新生成。

本机打包前先运行上面的前端构建和手册生成命令，创建 artifacts 目录并将 docs/guide.pdf 复制为对应版本的使用说明书。两端构建参数和校验步骤见工作流。发布后，[Windows 安装检查](.github/workflows/windows-trial.yml)会在全新 Windows 云端机器核对公开 ZIP、安装、启动、关窗驻留、覆盖保护、重装和卸载。企业策略与个人电脑上的实际体验仍需独立验收。

本地在安装包校验通过后，运行 `python3 packaging/trial.py macOS-arm64` 或 `python3 packaging/trial.py Windows-x64`，在 `artifacts/` 生成对应试用 ZIP。运行 `node tests/trial.mjs` 可离线检查表格计数及 TXT 导出。

本项目为独立开发的第三方工具。源代码采用 [MIT 许可证](LICENSE)，第三方组件适用各自许可证，见 [THIRD_PARTY.md](THIRD_PARTY.md)。
