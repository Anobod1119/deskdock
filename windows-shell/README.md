# DeskDock Shell

> Windows 11 风格桌面 Shell，用纯 Rust 编写。

## 技术栈

| 层 | 库 |
|---|---|
| GPU 渲染 UI | [egui](https://github.com/emilk/egui) + wgpu |
| Windows 系统集成 | [windows-rs](https://github.com/microsoft/windows-rs) |
| 窗口管理 | [winit](https://github.com/rust-windowing/winit)（eframe 内置）|
| 时间 | chrono |

## 第一版功能（MVP）

- [x] 透明无边框任务栏窗口（Mica 半透明风格）
- [x] 居中任务栏 pill（Win11 风格圆角）
- [x] Windows 四格 Logo 开始按钮
- [x] 时钟 + 日期（实时刷新）
- [x] 系统托盘占位（网络/音量/电池图标）
- [x] 点击开始按钮弹出占位菜单
- [ ] 真实 Win11 Mica 材质（DWM 集成）
- [ ] 任务栏固定应用图标（读取系统 pinned apps）
- [ ] 通知中心侧边栏
- [ ] 开始菜单（搜索 + 推荐 + 应用网格）
- [ ] 多显示器支持

## 构建

需要 Rust stable + Windows 10/11：

```powershell
cd windows-shell
cargo build --release
.\target\release\deskdock-shell.exe
```

## 项目结构

```
windows-shell/
├── src/
│   ├── main.rs              # 入口，窗口初始化
│   ├── theme.rs             # Fluent Design 颜色 token
│   └── taskbar/
│       ├── mod.rs           # 任务栏主逻辑
│       ├── clock.rs         # 时钟组件
│       ├── start_button.rs  # 开始按钮
│       └── system_tray.rs   # 系统托盘
```
