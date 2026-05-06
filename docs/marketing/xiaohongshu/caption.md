# 小红书文案

标题备选：

1. 我给 Windows 做了一个 AI Agent 灵动岛
2. Claude Code 等审批，终于不用一直盯终端了
3. Agent Island：Windows 上的本地 AI Agent 悬浮岛

正文：

最近经常同时跑 Claude Code、Kimi、Codex。最烦的一件事是：agent 明明已经卡在审批了，但我在看别的窗口，半天才发现终端正在等我点 Yes。

所以我做了一个 Windows 小工具：Agent Island。

它像一个小型悬浮岛，常驻桌面：

- 看当前有哪些 AI coding agent 在运行
- 看它们是 active、running tool，还是 waiting approval
- Claude Code 的审批可以直接在岛上 Allow / Deny
- Kimi 和 Codex 目前做状态监控与提醒，审批仍回到各自窗口处理
- 应用不在线时，Claude 会回退到原生审批，不会被 Agent Island 自动拒绝

这次公开版刻意做了收敛：

Claude Code 是直接审批的主要适配对象。

Kimi 的审批接管在私有实验里验证过技术可行，但实现路径需要往 Kimi 的 Python 运行环境写 shim，并在运行时 patch 审批处理器。这个方式比较侵入，可能随 Kimi 更新失效，也可能有兼容和条款风险，所以没有放进开源版。

Codex 也没有做直接审批接管，因为目前没有稳定公开的审批 API，而且 Codex Desktop 自己已经有审批弹窗。公开版只做观察和提醒。

本项目默认本地运行：

- 不默认上传项目内容
- 不默认使用云端中继
- 通过本地 hook 和本地 bridge 工作
- 安装/修复会修改本机 agent 配置
- 设置页和卸载器都提供 Restore，用来清理 Agent Island 管理过的 hooks

测试版本：

- Claude Code 2.1.131
- Kimi CLI 1.35.0
- Codex CLI 0.128.0

这些 agent 更新后，hook schema、日志格式或审批协议变化，都可能导致识别失效。

开源地址：

https://github.com/Doubixilin/agent-island-windows

欢迎 star、提 issue，也欢迎一起适配更稳的公开 hook 能力。

标签：

#AI工具 #Windows效率工具 #ClaudeCode #KimiCode #Codex #开源项目 #程序员工具 #效率软件
