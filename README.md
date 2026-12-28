<div align="center">

# DeskDock

**用 Rust + GPUI 原生重现 macOS 桌面体验 —— 灵动岛（内嵌 fly-island）· 启动台 · 台前调度 · 玻璃特效**

没有自己重画的灵动岛：DeskDock 把 [fly-island](https://github.com/flyl1u/fly-island) 的原生窗口直接嵌进自己的顶部面板，再配上原生 GPUI 实现的启动台与台前调度。

[![License](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/rust-1.101%2B-orange.svg)](rust-toolchain.toml)
[![Platform](https://img.shields.io/badge/platform-Windows%2011%20x64-0078D4.svg)](#系统要求)
[![CI](https://github.com/Anobod1119/deskdock/actions/workflows/ci.yml/badge.svg)](https://github.com/Anobod1119/deskdock/actions/workflows/ci.yml)
[![Gitee](https://img.shields.io/badge/Gitee-%E5%9B%BD%E5%86%85%E9%95%9C%E5%83%8F-C71D23.svg)](https://gitee.com/wzh1119/deskdock)

[English](README.en.md) · [架构说明](docs/architecture.md) · [贡献指南](CONTRIBUTING.md) · [更新日志](CHANGELOG.md)

</div>

## 目录

- [这是什么](#这是什么)
- [功能预览](#功能预览)
- [内存实测](#内存实测)
- [快速开始](#快速开始)
- [快捷键与操作](#快捷键与操作)
- [灵动岛：内嵌 fly-island 的原理](#灵动岛内嵌-fly-island-的原理)
- [项目结构](#项目结构)
- [开发与测试](#开发与测试)
- [路线图](#路线图)
- [开源与维护](#开源与维护)
- [已知限制](#已知限制)
- [致谢与许可](#致谢与许可)

## 这是什么

DeskDock 是一个 Windows 11 原生桌面增强工具，把 macOS 上最迷人的几处交互带到 Windows：

| 模块 | 它做什么 |
| --- | --- |
| **灵动岛（内嵌 fly-island）** | DeskDock 不再绘制自己的岛屿。它创建一个透明的点击穿透宿主窗口（纯 Win32，位于屏幕左上原点），用 `SetParent` 把 **fly-island 的原生窗口**嵌进来作为子窗口，并用守护线程在 fly-island 重写窗口样式时把子窗口关系抢回来。岛上的折叠、展开、待办、歌词、Agent 会话、消息提醒、设置窗口全部是 fly-island 自己的功能 |
| **启动台 Launchpad** | 全屏亚克力毛玻璃覆盖层，自动扫描开始菜单里的全部应用，支持搜索、方向键选择、回车启动（GPUI 原生实现） |
| **台前调度 Stage Manager** | 贴左侧的玻璃侧栏：按应用把打开的窗口分组，「当前舞台」显示大缩略图，单击切换窗口，右上角 `×` 关闭窗口（GPUI 原生实现） |
| **玻璃特效** | 启动台使用 Windows 亚克力模糊（`WindowBackgroundAppearance::Blurred`）；侧栏用多层半透明渐变、描边与柔和色晕；灵动岛的液态玻璃材质由 fly-island 自己绘制 |
| **自动化维护** | 不依赖 WebView 渲染自己的 UI；仅依赖 Rust 与 `windows` crate；fly-island 缺失时自动安装提示 / 启动 / 清理残留实例 |

## 功能预览

### 启动台

<p align="center">
  <img src="docs/assets/launchpad.png" width="860" alt="启动台">
</p>

- 扫描 `%APPDATA%` 与 `%ProgramData%` 下的「开始菜单 → 程序」，解析 `.lnk` 快捷方式并去重；本机共 **183** 个应用。
- 图标通过 `PrivateExtractIconsW` 从快捷方式的图标位置直接提取 56 px 版本（避开系统 JUMBO 列表每应用 256 KB 的进程内缓存）；失败时回退小图标或渐变色首字母占位块。
- 搜索同时匹配显示名称与目标可执行文件名（例如输入 `wechat` 可以找到「微信」），不区分大小写。
- 7 列网格，超出屏幕自动滚动；方向键移动选中项，`Enter` 启动，`Esc` 关闭。

### 台前调度

<p align="center">
  <img src="docs/assets/stage.png" width="300" alt="台前调度">
</p>

- 后台线程每 1.5 秒枚举一次可见的顶层窗口（过滤 cloaked UWP、工具窗口、开始菜单 / 搜索等系统表面以及 DeskDock 自己），用 `PrintWindow` 抓取缩略图并缩到 `336×210` 以内。
- 当前前台窗口所属应用作为「当前舞台」置顶显示；其他应用以卡片排列。单击卡片恢复并置前，`×` 发送 `WM_CLOSE`。
- 抓取为空或窗口最小化时回退到渐变占位卡片；关闭侧栏后停止抓图。

### 灵动岛（fly-island 内嵌）

本版起 DeskDock **移除了自绘的灵动岛**，顶部的岛完全由内嵌的 fly-island 提供：折叠胶囊、展开面板（待办 / 歌词 / Agent / 消息 / 剪贴板 / 翻译 / 设置等）与流畅动画都来自 fly-island 本体。DeskDock 负责：

- 自动发现并启动 fly-island（若已安装但未运行；会先清理失去窗口的残留实例）；
- 在 fly-island 窗口出现后将其嵌入宿主面板并保持住；
- fly-island 运行期间 `Ctrl+Alt+I` 隐藏 / 显示整个宿主（连同岛）；
- 退出时优雅分离，让 fly-island 继续独立运行。

> 新的 UI 与动效打磨将基于参考图继续迭代，完成后会替换此处的界面截图。

## 内存实测

> 目标：**DeskDock 进程工作集 < 40 MB**（release 构建，任务管理器「内存」列口径）。

**测量环境**：AMD Ryzen 9 7945HX · 24 GB RAM · NVIDIA GeForce RTX 4060 Laptop GPU，Windows 11 专业版 26H2（Build 26300），单屏 1920×1080 @ 100%。

**方法**：运行 `target\release\deskdock.exe`，静置 7 秒后采样（私有工作集 = 任务管理器「内存」列；总工作集 = 含共享页）：

| 场景 | 任务管理器「内存」列<br>（私有工作集） | 总工作集<br>（含共享页） | 提交大小（Commit） | 采样 |
| --- | --- | --- | --- | --- |
| 启动后空闲（宿主已嵌入 fly-island，未打开启动台） | 平均 **26.8 MB** / 最大 **26.9 MB** | 平均 79.8 MB / 最大 79.9 MB | 峰值 92.5 MB | 6 次 × 2 s |
| 启动台打开（183 个应用） | 平均 **35.2 MB** / 最大 **37.7 MB** | 平均 88.9 MB / 最大 91.4 MB | 峰值 126.0 MB | 4 次 × 2 s |
| 关闭启动台后 | 平均 **37.2 MB**（瞬时峰值 43.8 MB） | 平均 90.8 MB | 峰值 116.1 MB | 3 次 × 2 s |

**按任务管理器的口径，空闲与打开启动台均低于 40 MB**（关闭启动台瞬间有一次缩略图/缓存相关的小峰值）。

如何理解这些数字：

- **任务管理器「内存」列 = 私有工作集**：进程独占、无法与其他进程共享的物理页。空闲 26.8 MB、打开启动台 35.2–37.7 MB。
- **总工作集约 80–91 MB**：`WorkingSet` 还包含可共享页——D3D11 / DirectComposition 渲染管线、NVIDIA 用户态驱动、DirectWrite 字体缓存、系统 DLL 等。这些页由多个进程共享，不计入任务管理器的进程内存。
- **仅统计 `deskdock.exe`**：fly-island 及其 WebView2 是独立进程（约百 MB 级），不计入本指标。DeskDock 的计数里不包含任何 fly-island 的内存。
- 作为参照，在本机用 GPUI 0.3.0 渲染一个空白 release 窗口约需 **16 MB 私有 / 55 MB 总工作集**；DeskDock 的启动台、台前调度、183 个应用图标与缩略图抓取在空白基线上只增加约 **11 MB 私有内存**。灵动岛宿主是纯 Win32 窗口，不额外创建交换链。
- 早期版本使用系统 JUMBO 图标列表（约 42 MB 额外占用）与 PDH 计数器（约 8 MB 额外占用），均已替换：图标改用 `PrivateExtractIconsW` 直接提取，宿主读数不再需要。自绘灵动岛与 SMTC 媒体轮询线程已随本次改版删除。
- 若你的实测明显更高（大量浏览器标签、多块 4K 屏、不同 GPU 驱动），欢迎带环境信息反馈到 Issue。

可用仓库脚本复现：

```powershell
./scripts/measure-memory.ps1 -Samples 8 -IntervalSeconds 2
```

## 快速开始

### 系统要求

- Windows 11 x64
- **fly-island**（可选但推荐）：用于灵动岛，从 [fly-island Releases](https://github.com/flyl1u/fly-island/releases/latest) 安装；未安装时 DeskDock 的启动台与台前调度仍可正常使用，安装后重启 DeskDock 即可嵌入
- 若要自行构建：Rust **1.101.0+**（见 `rust-toolchain.toml`）、Visual Studio Build Tools（「使用 C++ 的桌面开发」）

### 直接运行

从 [Releases](https://github.com/Anobod1119/deskdock/releases)（或 [Gitee 发行版](https://gitee.com/wzh1119/deskdock/releases)）下载 `DeskDock-windows-x64.zip`，解压后双击 `DeskDock.exe`。启动后没有主窗口：顶部出现台前调度侧栏与 fly-island 灵动岛（如果已安装）。

### 从源码构建

```powershell
git clone https://github.com/Anobod1119/deskdock.git
cd deskdock
cargo run --release
```

Gitee 镜像：`git clone https://gitee.com/wzh1119/deskdock.git`。

## 快捷键与操作

| 快捷键 / 操作 | 作用 |
| --- | --- |
| `Ctrl + Alt + Space` | 打开 / 关闭启动台（全局热键） |
| `Ctrl + Alt + S` | 显示 / 隐藏台前调度侧栏（全局热键） |
| `Ctrl + Alt + I` | 隐藏 / 显示灵动岛宿主窗口（连同内嵌的 fly-island；程序继续运行） |
| 启动台 `↑ ↓ ← →` | 移动选中的应用（上下按 7 列跨行） |
| 启动台 `Enter` / 鼠标单击 | 打开选中的应用并收起启动台 |
| 启动台 `Esc` | 关闭启动台 |
| 台前调度卡片单击 / 右上角 `×` | 切换（恢复并置前）窗口 / 请求关闭窗口 |
| 灵动岛 | 点击 / 悬停等交互均由 fly-island 自身决定（其设置中可选择展开触发方式） |

**优雅退出**：向 `DeskDockIslandHost` 窗口发送 `WM_CLOSE`（任何会向顶层窗口投递关闭消息的方式均可），DeskDock 会先把 fly-island 窗口从宿主中分离、恢复为独立顶层窗口，再退出；fly-island 不受影响。**不要用 `Stop-Process -Force` / `taskkill /F`**：强杀会让作为子窗口的 fly-island 主窗口一起销毁（下次启动 DeskDock 会自动清理残留的 fly-island 实例并重启它）。

## 灵动岛：内嵌 fly-island 的原理

1. **透明宿主窗口**：`deskdock-host` 线程创建一个普通 Win32 窗口，位于 `(0, 0)`、大小 `屏宽 × (屏高−100)`，用 `DwmEnableBlurBehindWindow` 整窗透明，`WM_NCHITTEST` 让非岛屿区域点击穿透。
2. **不移动子窗口的嵌入**：宿主客户区原点恰好等于屏幕原点，所以 `SetParent(fly, host)` 之后 fly-island 自己计算出的舞台坐标 `(410, 0)` 依旧正确；它的 `apply_stage_geometry`、缩放与展开逻辑完全不用改。
3. **守护线程**：fly-island（tao）每次切换鼠标穿透或焦点都会把 `GWL_STYLE` 重写回顶层窗口样式，Windows 会因此把子窗口踢出宿主。`deskdock-host-guard` 每 4 ms 检查一次，发现 `WS_CHILD` 丢失或父窗口变化就立刻 `SetParent` 回宿主并恢复子窗口样式。
4. **鼠标路由**：仅当光标位于子窗口内且 fly-island 没有设置 `WS_EX_TRANSPARENT`（即光标在岛的形状内）时，宿主才把点击交给子窗口层级；其他区域一律穿透到桌面、台前调度或启动台。
5. **避开 fly-island 的全屏游戏检测**：宿主窗口保持可激活（否则 WebView2 收不到点击焦点），但高度特意停在屏幕底部上方 100 px——一个覆盖整块屏幕的前台窗口会被 fly-island 误判为全屏游戏而立即收起岛屿。
6. **启动与恢复**：启动时若 fly-island 已安装但未运行，会先结束可能失去窗口的残留实例再重新启动；1.5 秒一次的台前调度轮询同时负责发现新窗口并触发嵌入。
7. **为什么不用 GPUI 窗口当宿主**：GPUI 的 Windows 后端使用 `WS_EX_NOREDIRECTIONBITMAP` + DirectComposition 交换链，子 HWND 会被交换链盖住而不可见（实测）。因此宿主是独立的纯 Win32 窗口，GPUI 只负责启动台与台前调度。

更多实现细节见 [docs/architecture.md](docs/architecture.md)。

## 项目结构

```text
deskdock/
├─ src/
│  ├─ main.rs        入口：通道、后台线程、两个 GPUI 窗口（启动台 / 台前调度）、退出钩子
│  ├─ host.rs        纯 Win32 灵动岛宿主线程 + guard 线程 + fly-island 嵌入/分离
│  ├─ state.rs       AppState 与 BgEvent 事件处理
│  ├─ launchpad.rs   启动台视图
│  ├─ stage.rs       台前调度视图
│  ├─ win.rs         全部 unsafe Win32 封装（热键、poser 线程、图标、缩略图、fly-island 发现）
│  ├─ theme.rs       设计令牌（颜色、渐变）
│  └─ icons.rs       内联 SVG 图标
├─ assets/icons/     4 个手写 SVG 图标（search / sidebar / close / window）
├─ docs/             架构说明与 README 图片
├─ scripts/          measure-memory.ps1、push-all.ps1
├─ .github/          CI、Release、Gitee 镜像工作流、Issue/PR 模板
├─ CONTRIBUTING.md / CODE_OF_CONDUCT.md / SECURITY.md / CHANGELOG.md
└─ LICENSE (MIT)
```

## 开发与测试

```powershell
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --all-targets
cargo build --release
```

- 调试日志：`set RUST_LOG=debug` 后再启动（会输出窗口枚举、fly-island 嵌入/宿主守护、启动台与台前调度信息）。release 构建为 GUI 子系统（无控制台窗口）。
- 5 个单元测试：应用搜索过滤（3 个）、常见应用名映射、缩略图尺寸计算与 UTF-16 字符串转换。
- CI（GitHub Actions）在 `windows-latest` 上执行 fmt、clippy、test、release 构建并上传二进制产物；打 `v*` 标签会触发 Release 工作流自动发布 zip 与 SHA256；`main`/标签的新提交会通过 `Mirror to Gitee` 自动同步到 Gitee。

## 路线图

- [ ] 根据参考图重做灵动岛宿主面板的 UI 与流畅度（玻璃外框、阴影、过渡动画、与 fly-island 展开尺寸联动）
- [ ] 托盘图标 / 菜单：显示隐藏各模块、优雅退出入口、开机自启
- [ ] 设置面板：热键自定义、各模块开关
- [ ] 启动台 IME 组合输入与拼音首字母搜索
- [ ] 多显示器支持
- [ ] 台前调度「专注模式」：切换舞台时最小化其他应用窗口（可选）

欢迎在 [Discussions](https://github.com/Anobod1119/deskdock/discussions) 或 Issue 里认领或提出新想法。

## 开源与维护

| 设施 | 位置 | 说明 |
| --- | --- | --- |
| 许可证 | [LICENSE](LICENSE) | MIT |
| 贡献指南 | [CONTRIBUTING.md](CONTRIBUTING.md) | 开发环境、代码约定、Conventional Commits、PR 与发布流程 |
| 行为准则 | [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) | Contributor Covenant 2.1 |
| 安全策略 | [SECURITY.md](SECURITY.md) | 私下报告漏洞的渠道与范围 |
| 更新日志 | [CHANGELOG.md](CHANGELOG.md) | Keep a Changelog 格式 |
| Issue 模板 | `.github/ISSUE_TEMPLATE/` | Bug 反馈、功能建议（表单式） |
| PR 模板 | `.github/pull_request_template.md` | 含本地检查清单与内存预算确认 |
| CI | `.github/workflows/ci.yml` | fmt + clippy + test + release build + 产物上传 |
| 发布 | `.github/workflows/release.yml` | 推送 `v*` 标签自动创建 GitHub Release |
| Gitee 同步 | `.github/workflows/mirror-gitee.yml` | `main` 与标签自动推送到 Gitee 镜像（已配置 `GITEE_REPO` / `GITEE_TOKEN` Secrets） |
| 依赖更新 | `.github/dependabot.yml` | Cargo 每周、Actions 每月检查更新 |
| 双远端推送脚本 | `scripts/push-all.ps1` | 本地一条命令同时推送 GitHub 与 Gitee |

> 仓库地址：GitHub 主仓 <https://github.com/Anobod1119/deskdock> · Gitee 镜像 <https://gitee.com/wzh1119/deskdock>。

发布流程：更新 `Cargo.toml` 版本号与 `CHANGELOG.md` → 提交 → `git tag -a vX.Y.Z -m "DeskDock vX.Y.Z"` → 推送 `main` 与标签。GitHub Release 自动生成后，把同一份 zip 附到 Gitee 发行版即可（`scripts/push-all.ps1` 可同时推送两个远端）。

## 已知限制

- **仅 Windows 11 x64**、主显示器；启动台与侧栏暂未实现多屏。
- 灵动岛依赖已安装的 fly-island；未安装时顶部没有岛屿（可在 fly-island Releases 下载后重启 DeskDock）。
- 内嵌使用守护线程对抗 fly-island（tao）的样式重写，鼠标进出岛屿的瞬间理论上可能有一次极短的样式修正；正常点击展开、折叠与输入不受影响。
- 强制结束 DeskDock 会连带销毁作为子窗口的 fly-island 主窗口；请使用优雅退出（`WM_CLOSE`），下次启动也会自动修复残留实例。
- 宿主窗口高度为 `屏高 − 100`；fly-island 若展开到超过该高度，底部会被裁掉（常见面板高度远小于此值）。
- 启动台打开时临时解除输入法关联（IME 关闭），暂不支持直接输入中文关键词；可用英文名或 exe 名搜索（如 `wechat` → 微信）。
- 台前调度只做分组、缩略图与切换/关闭，不会真正隐藏其他应用窗口；Windows Terminal、独占全屏游戏等窗口抓不到缩略图时显示占位卡片。
- 内存数据基于本机单屏 1080p 环境；不同 GPU 驱动、DPI 与窗口数量会带来几 MB 波动。

## 致谢与许可

- [GPUI](https://github.com/zed-industries/zed/tree/main/crates/gpui)（Zed Industries，Apache-2.0）：启动台与台前调度的 GPU 界面框架及 Windows 后端。
- [fly-island](https://github.com/flyl1u/fly-island)（flyl1u，GPL-3.0）：灵动岛本体；DeskDock 不包含其代码，仅在运行时将其窗口嵌入宿主，二者保持独立进程。
- 图标为手写 SVG，风格参考 Lucide 线条图标。
- 感谢每一位提交 Issue、PR 与建议的贡献者。

DeskDock 以 [MIT License](LICENSE) 开源。
