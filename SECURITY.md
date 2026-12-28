# Security Policy · 安全策略

## Supported Versions / 受支持版本

| Version | Supported          |
| ------- | ------------------ |
| 0.1.x   | :white_check_mark: |

## Reporting a Vulnerability / 报告安全问题

DeskDock 是一个本地桌面工具：它注册全局快捷键、枚举窗口、读取开始菜单快捷方式并启动应用，不联网、不上传任何数据。
如果你发现安全问题（例如命令注入、越权启动、窗口钩子被滥用等），**请不要公开开 Issue**。

请通过以下方式私下联系维护者：

1. 使用 GitHub 仓库的 **Security → Report a vulnerability**（私密安全通告，推荐）；
2. 或发送邮件至 `w2694562449@qq.com`，标题注明 `DeskDock Security`。

请尽量包含：受影响版本、复现步骤、影响范围，以及可选的修复建议。我们会在 **72 小时内**确认收到，并在修复发布后致谢（如果你愿意）。

Please do **not** open a public issue for security problems. Use GitHub's private
vulnerability reporting or email `w2694562449@qq.com` with `DeskDock Security` in the subject.
We aim to acknowledge reports within 72 hours.

## Scope / 范围

- `src/win.rs` 中对 Win32 API 的封装与输入校验；
- 启动台对开始菜单 `.lnk` 的解析与 `ShellExecuteW` 调用；
- 全局快捷键注册与窗口枚举/预览逻辑；
- GitHub Actions 发布工作流与依赖供应链。

以下内容不在范围内：第三方应用（如 fly-island）自身的漏洞、Windows 系统自身的权限模型、用户自行修改源码后的构建产物。
