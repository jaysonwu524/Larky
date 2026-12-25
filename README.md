# Larky

[![Desktop builds](https://github.com/jaysonwu524/Larky/actions/workflows/desktop.yml/badge.svg)](https://github.com/jaysonwu524/Larky/actions/workflows/desktop.yml) · [MIT](LICENSE) · [配置飞书应用](docs/10-setup-guide.md) · [使用指南](docs/04-pilot.md)

**多个飞书账号，一处收提醒。** 用 B 办公时，A 收到私聊，B 的机器人会给你一张计数卡。默认只发来源、类型和条数。支持 2–10 个中国大陆飞书账号，可按需开启群消息和日程提醒。

![Larky 运行概览，模拟账号示例](docs/period06.png)

## 安装与使用

当前为 0.9.11 内测版。在 [Actions](https://github.com/jaysonwu524/Larky/actions/workflows/desktop.yml) 中选择最新的 main 构建，登录 GitHub 后在 Artifacts 按系统下载 macOS-arm64 或 Windows-x64。两个平台都成功时，可直接下载 Larky 合集，包含安装包、使用说明书和 SHA256SUMS.txt。

| 平台 | 安装方式 |
| --- | --- |
| macOS 13+ · Apple Silicon | 打开 DMG，将应用拖到应用程序目录。内测包为临时签名，未经 Apple 公证。 |
| Windows x64 | 运行 Setup.exe，需 Microsoft Edge WebView2 Runtime。内测包未签名。 |

**从 Lark Bridge 升级**　请先退出旧版。Mac 上如已开登录启动，请先在旧版关闭，安装 Larky 后按需重新开启。两版沿用同一套本机连接和规则，Mac 可能要求重新允许钥匙串访问。请勿同时启动两版。

在「本机设置」点「检查更新」可查看 [GitHub 正式版](https://github.com/jaysonwu524/Larky/releases)。每天自动检查默认关闭。内测构建从 Actions 下载。Mac 首次保存变更时会将旧版飞书连接合并为一条钥匙串记录，迁移后请避免降级。

## 开始使用

1. 每个企业在[飞书开放平台](https://open.feishu.cn/app)创建自建应用，启用机器人。打开桌面端的「更多工具 → 配置清单」复制权限 JSON，配置回调并发布。详见[权限和回调说明](docs/10-setup-guide.md)。
2. 在「账号连接」填好凭据后可点「检查基础权限」，复制缺少的权限。分别授权并确认两个身份，可顺手给账号起名。开启时自动检查机器人发送权限，无需接收码。
3. 核对方向后点「开启 A → B 提醒」。停止后在「运行概览」点击对应方向的「开启 A → B」即可重新开启。已连接用户重启后直接进入「运行概览」。临时离开可点「暂停转发」，回来点「恢复转发」。
4. 在「运行概览」直接修改运行中的消息模式和检查间隔。点「测试卡片」给接收账号发一张固定示例。若看到的内容和设置不同，在「运行记录」查看实际投递模式和原因。
5. 需要群消息时逐群验证并选择范围。日历需要额外授权。可选的 AI 助手使用自行配置的模型，发送材料前请核对预览。

## 数据和限制

- 飞书应用密钥和续期凭据保存在系统凭据库。请遵守各企业的跨组织数据共享规定。计数模式仍需要在本机读取消息以完成筛选。
- 默认每 30 秒检查一次，飞书搜索索引、限流和电脑休眠可能造成延迟或遗漏。单轮最多回看 15 分钟。请避免在多台电脑同时启动相同方向。
- 在「更多工具 → 运行记录」可以导出脱敏 TXT。请在退出前导出，分享前核对时间与计数。公开 Issue 中请勿粘贴密钥、验证码、带参数的回调地址或真实聊天截图。

## 开发与打包

准备 Node.js 22、Rust 1.89.0、Chrome 和 [Tauri 2 系统依赖](https://v2.tauri.app/start/prerequisites/)。前端测试使用模拟身份，Rust 测试使用本地模拟服务和内存凭据库。

```sh
npm ci
npm run build
npm run test:ui
cargo test --locked --manifest-path src-tauri/Cargo.toml
node docs/guide.mjs
npm run tauri -- dev
```

[GitHub Actions 工作流](.github/workflows/desktop.yml) 会在推送 main、版本标签、提交 PR 或手动运行时构建。首先生成 PDF 并运行界面测试，再并行打包。macOS 使用 Apple Silicon 构建机，Windows 使用 Ubuntu、MinGW 和 NSIS 交叉构建。两个安装包内嵌同一份 PDF，校验通过后生成合并下载包。构建无需飞书账号、模型密钥或签名证书。构建产物有保存期限，仓库维护者可在 Actions 选择 Run workflow 重新生成。

本机打包前先运行上面的前端构建和手册生成命令，创建 artifacts 目录并将 docs/guide.pdf 复制为对应版本的使用说明书。两端构建参数和校验步骤见工作流。Windows 安装包校验覆盖文件内容、架构及运行中安装保护，仍需单独进行 Windows 安装验收。

本项目为独立开发的第三方工具。源代码采用 [MIT 许可证](LICENSE)，第三方组件适用各自许可证，见 [THIRD_PARTY.md](THIRD_PARTY.md)。
