<div align="center">

# DeskDock

**用 Rust + GPUI 原生重现 macOS 桌面体验 —— 灵动岛 · 启动台 · 台前调度 · 玻璃特效**

没有 WebView，没有 Electron，没有前端构建链。一个原生 Windows 进程，把 macOS 上最迷人的几处交互带到 Windows 11。

[![License](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/rust-1.101%2B-orange.svg)](rust-toolchain.toml)
[![Platform](https://img.shields.io/badge/platform-Windows%2011%20x64-0078D4.svg)](#系统要求)
[![CI](https://github.com/Anobod1119/deskdock/actions/workflows/ci.yml/badge.svg)](https://github.com/Anobod1119/deskdock/actions/workflows/ci.yml)
[![Gitee](https://img.shields.io/badge/Gitee-%E5%9B%BD%E5%86%85%E9%95%9C%E5%83%8F-C71D23.svg)](https://gitee.com/wzh1119/deskdock)

[English](README.en.md) · [架构说明](docs/architecture.md) · [贡献指南](CONTRIBUTING.md) · [更新日志](CHANGELOG.md)

</div>

![DeskDock 预览](docs/assets/preview.png)

## 目录

- [这是什么](#这是什么)
- [功能预览](#功能预览)
- [内存实测](#内存实测)
- [快速开始](#快速开始)
- [快捷键与操作](#快捷键与操作)
- [与 fly-island 联动](#与-fly-island-联动)
- [玻璃特效怎么做](#玻璃特效怎么做)
- [项目结构](#项目结构)
- [开发与测试](#开发与测试)
- [路线图](#路线图)
- [开源与维护](#开源与维护)
- [已知限制](#已知限制)
- [致谢与许可](#致谢与许可)

## 这是什么

DeskDock 用 [GPUI](https://gpui.rs)（Zed 编辑器的 GPU 界面框架，Direct3D 11 / Direct2D / DirectWrite 渲染到 DirectComposition）在 Windows 11 上实现了一套 macOS 风格的桌面增强：

| 模块 | 它做什么 |
| --- | --- |
| **灵动岛 Dynamic Island** | 贴着屏幕顶部的黑色胶囊：显示时间、实时活动（正在播放的媒体 + 律动条）、电量；鼠标悬停约 0.17 秒后展开成一块玻璃仪表盘 |
| **启动台 Launchpad** | 全屏毛玻璃覆盖层，自动扫描开始菜单里的全部应用，支持搜索、方向键选择、回车启动 |
| **台前调度 Stage Manager** | 贴左侧的玻璃侧栏：按应用把打开的窗口分组，「当前舞台」显示大缩略图，其他应用排在下面，单击即可切换窗口，右上角 `×` 可关闭窗口 |
| **玻璃特效 Glass** | 启动台使用 Windows 亚克力模糊（`WindowBackgroundAppearance::Blurred`），小岛与侧栏用多层半透明渐变、描边与柔和色晕模拟液态玻璃 |
| **fly-island 联动** | 自动发现正在运行的 [fly-island](https://github.com/flyl1u/fly-island)，在展开卡片里提供启动 / 聚焦入口，并自动避让它的顶部窗口 |

整个项目只依赖 Rust 与 `windows` crate（Win32 / WinRT 绑定），没有前端资源包、没有内嵌字体；图标是十几份手写 SVG，编译期内联。

## 功能预览

> 以下图片均由本机 release 构建的真实截图裁剪、合成到示意壁纸上得到；台前调度中的窗口缩略图与私人标题已做马赛克处理。

### 灵动岛

<p align="center">
  <img src="docs/assets/island.png" width="760" alt="灵动岛展开面板">
</p>

- **收起态**：左侧脉冲绿点 + 时间，中间是品牌或正在播放的曲目（带三列律动条），右侧是台前调度状态与电池。
- **展开**：大号时钟与问候语、启动台 / 台前调度两块快捷磁贴、媒体控制卡片、三格状态（电量 / 打开窗口数 / DeskDock 实时内存）、fly-island 联动卡片。
- **媒体信息来自 Windows SMTC**（系统媒体传输控件）：网易云、QQ 音乐、Spotify、浏览器里的哔哩哔哩 / 抖音等只要注册了媒体会话，就能显示曲目与歌手，并可直接播放 / 暂停、上一首、下一首。
- **图钉**可以固定面板，移开鼠标也不收起；折叠按钮立即收起。

### 启动台

<p align="center">
  <img src="docs/assets/launchpad.png" width="860" alt="启动台">
</p>

- 扫描 `%APPDATA%` 与 `%ProgramData%` 下的「开始菜单 → 程序」，解析 `.lnk` 快捷方式并去重；本机共 **183** 个应用。
- 图标通过 `SHGetImageList(SHIL_JUMBO)` 取 256 px 高分图标后绘制成 80 px 缩略图；极少数没有系统图标的快捷方式使用渐变色 + 首字母占位块。
- 搜索同时匹配显示名称与目标可执行文件名（例如输入 `wechat` 可以找到「微信」），不区分大小写。
- 7 列网格，超出屏幕自动滚动；方向键移动选中项，`Enter` 启动，`Esc` 关闭。

### 台前调度

<p align="center">
  <img src="docs/assets/stage.png" width="300" alt="台前调度">
</p>

- 后台线程每 1.5 秒枚举一次可见的顶层窗口（过滤 cloaked UWP、工具窗口、开始菜单 / 搜索等系统表面以及 DeskDock 自己），用 `PrintWindow` 抓取真实缩略图并缩到 `336×210` 以内。
- 当前前台窗口所属应用作为「当前舞台」置顶显示；其他应用以卡片排列，显示应用名、窗口数量与窗口标题。
- 单击卡片：恢复（若已最小化）并切换到对应窗口；即使目标窗口本身不可激活（例如 fly-island 的透明舞台窗口），当前舞台高亮也会保留到真正的焦点变化为止。
- 卡片右上角 `×` 发送 `WM_CLOSE` 关闭窗口；抓取为空白（终端、部分游戏 / 受保护窗口）或窗口最小化时回退到渐变占位卡片。
- 关闭侧栏后抓取线程自动停止抓图，只保留低频窗口列表刷新。

### 玻璃与桌面融合

| 启动台（亚克力模糊 + 深色渐变） | 灵动岛（近黑渐变 + 彩色柔光） |
| --- | --- |
| 启动台窗口由 DWM 丙烯酸材质提供背景模糊，GPUI 的透明表面叠加半透明染色层 | 顶部胶囊由 `#1B1B1F → #040405` 渐变、白色细描边与低透明度蓝紫色晕组成 |

## 内存实测

> 目标：**DeskDock 进程工作集 < 40 MB**（release 构建，静止状态）。

**测量环境**：AMD Ryzen 9 7945HX · 24 GB RAM · NVIDIA GeForce RTX 4060 Laptop GPU，Windows 11 专业版 26H2（Build 26300），单屏 1920×1080 @ 100%。

**方法**：运行 `target\release\deskdock.exe`（`cargo build --release`，8.7 MB 单文件），静置 6 秒后用仓库自带脚本采样；脚本通过性能计数器读取与任务管理器「内存」列一致的**私有工作集**（`\Process(deskdock)\Working Set - Private`），同时给出总工作集与提交大小：

```powershell
./scripts/measure-memory.ps1 -Samples 8 -IntervalSeconds 2
```

| 场景 | 任务管理器「内存」列<br>（私有工作集） | 总工作集<br>（含共享页） | 提交大小（Commit） | 采样 |
| --- | --- | --- | --- | --- |
| 启动后空闲（未打开过启动台） | 平均 **27.2 MB** / 最大 **27.2 MB** | 平均 83.9 MB / 最大 83.9 MB | 峰值 93.8 MB | 8 次 × 2 s |
| 灵动岛展开（鼠标悬停） | 平均 **35.7 MB** / 最大 **36.8 MB** | 平均 93.9 MB / 最大 95.0 MB | 峰值 115.3 MB | 3 次 × 2 s |
| 启动台打开（183 个应用） | 平均 **36.1 MB** / 最大 **37.1 MB** | 平均 94.1 MB / 最大 95.2 MB | 峰值 127.2 MB | 4 次 × 2 s |

峰值总工作集 107.2 MB。**按任务管理器的口径，以上三种场景均低于 40 MB。**

如何理解这两个数字：

- **任务管理器「内存」列 = 私有工作集**：进程独占、无法与其他进程共享的物理页。空闲 27.2 MB、悬停展开灵动岛 35.7 MB、打开启动台 36.1–37.1 MB。
- **总工作集约 84–95 MB**：`WorkingSet` 还包含可共享页——D3D11 / DirectComposition 渲染管线、NVIDIA 用户态驱动、DirectWrite 字体缓存、系统 DLL 等。这些页由多个进程共享，不计入任务管理器的进程内存。
- 作为参照，在本机用 GPUI 0.3.0 渲染一个空白 release 窗口约需 **16 MB 私有 / 55 MB 总工作集**；DeskDock 的三个覆盖层窗口、183 个应用与图标、台前调度抓图、媒体轮询全部加在一起，只比空白基线多约 **11 MB 私有内存**。
- 小岛状态格里的「MB 内存」每秒通过 `NtQuerySystemInformation(SystemProcessInformation)` 读取同一个 `WorkingSetPrivateSize`（与任务管理器口径一致），可与脚本结果互相印证（截图中为 34.5 MB）。
- 早期版本使用系统 JUMBO 图标列表，会为每个应用在进程内缓存 256×256 图标（约 256 KB/个，183 个应用 ≈ 42 MB）；现已改为 `PrivateExtractIconsW` 按 56 px 直接提取，仅此一项就把空闲时的总工作集从约 119 MB 降到约 84 MB（私有工作集 27.2 MB）。应用内读数也曾尝试 PDH 计数器，但 PDH 运行时会多占约 8 MB，最终换成单次系统调用实现。
- 若你的实测明显更高（大量浏览器标签、多块 4K 屏、不同 GPU 驱动），欢迎带环境信息反馈到 Issue，我们一起继续压。

## 快速开始

### 系统要求

- Windows 11 x64（Windows 10 1809+ 理论上可用，但未做完整测试）
- 若要自行构建：Rust **1.101.0+**（见 `rust-toolchain.toml`）、Visual Studio Build Tools（勾选「使用 C++ 的桌面开发」）
- 运行时不需要安装 WebView2、.NET 或任何运行库（静态链接 CRT）

### 直接运行

从 [Releases](https://github.com/Anobod1119/deskdock/releases)（或 [Gitee 发行版](https://gitee.com/wzh1119/deskdock/releases)）下载 `DeskDock-windows-x64.zip`，解压后双击 `DeskDock.exe`。程序没有主窗口，启动后直接出现在屏幕顶部与左侧。

### 从源码构建

```powershell
git clone https://github.com/Anobod1119/deskdock.git
cd deskdock
cargo run --release
```

首次构建需要编译 GPUI 与 Direct3D 11 渲染后端，通常需要几分钟。

Gitee 镜像：`git clone https://gitee.com/wzh1119/deskdock.git`。

## 快捷键与操作

| 快捷键 / 操作 | 作用 |
| --- | --- |
| `Ctrl + Alt + Space` | 打开 / 关闭启动台（全局热键） |
| `Ctrl + Alt + S` | 显示 / 隐藏台前调度侧栏（全局热键） |
| `Ctrl + Alt + I` | 隐藏 / 显示灵动岛（全局热键；程序不会被退出） |
| 鼠标悬停小岛 | 约 170 ms 后展开；移出约 420 ms 后收起（已固定时除外） |
| 小岛右上角图钉 / 折叠按钮 | 固定展开面板 / 立即收起 |
| 启动台 `↑ ↓ ← →` | 移动选中的应用（上下按 7 列跨行） |
| 启动台 `Enter` / 鼠标单击 | 打开选中的应用并收起启动台 |
| 启动台 `Esc` | 关闭启动台 |
| 台前调度卡片单击 / 右上角 `×` | 切换（恢复并置前）窗口 / 请求关闭窗口 |

> 想要退出 DeskDock：在任务管理器中结束 `DeskDock.exe`，或执行 `Stop-Process -Name deskdock`。

## 与 fly-island 联动

[fly-island](https://github.com/flyl1u/fly-island) 是 Windows 上非常完整的 Tauri 2 + React 灵动岛（AI Agent 会话、消息提醒、歌词、剪贴板、翻译、插件市场…）。DeskDock 对它是**伴生联动**，而不是把它的窗口塞进自己的面板：

1. **自动发现**：`EnumWindows` 遍历 `fly-island.exe` 的可见窗口，选出贴着屏幕顶边的宽舞台窗口作为它的主岛；同时探测 `%LOCALAPPDATA%\fly-island\fly-island.exe` 等常见安装位置（也可用环境变量 `DESKDOCK_FLY_ISLAND` 指定）。
2. **卡片按钮**：灵动岛展开卡片显示 fly-island 状态：未安装 → 「下载」打开 Releases 页面；已安装未运行 → 「启动」；运行中 → 「聚焦」（把 fly-island 主窗口带到前台）。
3. **自动避让**：fly-island 运行时，收起态的 DeskDock 胶囊会自动让出顶部中间位置：
   - 侧栏隐藏时，停靠到 fly-island 舞台窗口左侧（空间不足则右侧）；
   - 侧栏显示时，优先停靠到 fly-island 舞台窗口右侧，避免和左侧台前调度重叠；
   - fly-island 退出后自动回到屏幕顶部正中。
4. **为什么不直接 `SetParent` 嵌入？** fly-island 是独立进程的 WebView2 应用，不是可链接的 Rust 库；它会在运行时自行移动 / 缩放窗口来贴合自己的岛形布局，强行 reparent 会与它的定位、焦点和穿透逻辑冲突；同时 WebView2 的多进程内存也远超本项目 40 MB 的预算。让两个岛各自原生运行、只做位置避让和入口联动是更稳妥的集成方式。若你更喜欢 fly-island 的展开面板，可以把 DeskDock 当作「台前调度 + 启动台 + 顶部避让」的原生外壳。

## 玻璃特效怎么做

- **启动台**：窗口创建时设置 `WindowBackgroundAppearance::Blurred`，GPUI 的 Windows 后端调用 `SetWindowCompositionAttribute(ACCENT_ENABLE_ACRYLICBLURBEHIND)`，再由 DirectComposition 的逐像素透明把 GPUI 渲染的半透明深色渐变叠在模糊后的桌面之上。
- **小岛 / 侧栏**：`WindowBackgroundAppearance::Transparent` + 自绘玻璃：近黑渐变底、`rgba(255,255,255,0.1~0.24)` 的细描边和卡片填充、蓝 / 紫 / 粉 / 橙的径向柔光（用线性渐变圆形近似）、22–30 px 大圆角与整窗圆角裁切。
- 所有覆盖层都是 `WindowKind::PopUp`（`WS_EX_TOOLWINDOW | WS_EX_TOPMOST`），不出现在任务栏与 Alt+Tab，且始终置顶。

更多实现细节见 [docs/architecture.md](docs/architecture.md)。

## 项目结构

```text
deskdock/
├─ src/
│  ├─ main.rs        入口：后台线程、三个窗口、事件循环
│  ├─ state.rs       AppState 与 BgEvent 事件处理
│  ├─ island.rs      灵动岛视图（动画、展开面板、媒体控制）
│  ├─ launchpad.rs   启动台视图
│  ├─ stage.rs       台前调度视图
│  ├─ media.rs       Windows SMTC 媒体会话线程
│  ├─ win.rs         全部 unsafe Win32 封装（窗口定位线程、热键、图标、缩略图、系统信息）
│  ├─ theme.rs       设计令牌（颜色、渐变、文案）
│  └─ icons.rs       内联 SVG 图标
├─ assets/icons/     14 个手写 SVG 图标
├─ docs/             架构说明与 README 图片
├─ scripts/          measure-memory.ps1、push-all.ps1
├─ .github/          CI、Release、Gitee 镜像工作流、Issue/PR 模板
├─ CONTRIBUTING.md   贡献指南
├─ CODE_OF_CONDUCT.md
├─ SECURITY.md
├─ CHANGELOG.md
└─ LICENSE (MIT)
```

## 开发与测试

```powershell
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --all-targets
cargo build --release
```

- 调试日志：`set RUST_LOG=debug` 后再启动（会输出窗口枚举、 fly-island 发现与媒体会话等信息）。release 构建为 GUI 子系统（无控制台窗口），日志默认不落盘。
- 共 6 个单元测试，覆盖应用搜索过滤、应用名映射、SMTC AUMID 映射、缩略图尺寸计算与 UTF-16 字符串转换。
- CI（GitHub Actions）在 `windows-latest` 上执行 fmt、clippy、test、release 构建并上传二进制产物；打 `v*` 标签会触发 Release 工作流自动发布 zip 与 SHA256。

## 路线图

- [ ] 设置面板：热键自定义、各模块开关、玻璃强度与不透明度、开机自启（托盘图标）
- [ ] 启动台 IME 组合输入与拼音首字母搜索
- [ ] 多显示器支持（每个屏幕一个岛 / 侧栏，按当前光标所在屏幕呼出启动台）
- [ ] 台前调度「专注模式」：切换舞台时最小化其他应用窗口（可选）
- [ ] 更多灵动岛实时活动：下载进度、计时器、天气
- [ ] 应用内自动更新（GitHub / Gitee 双源）

欢迎在 [Discussions](https://github.com/Anobod1119/deskdock/discussions) 或 Issue 里认领或提出新想法。

## 开源与维护

这个仓库从第一天起就是按长期开源项目来维护的：

| 设施 | 位置 | 说明 |
| --- | --- | --- |
| 许可证 | [LICENSE](LICENSE) | MIT，可自由使用、修改、分发 |
| 贡献指南 | [CONTRIBUTING.md](CONTRIBUTING.md) | 开发环境、代码约定、Conventional Commits、PR 与发布流程 |
| 行为准则 | [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) | Contributor Covenant 2.1 |
| 安全策略 | [SECURITY.md](SECURITY.md) | 私下报告漏洞的渠道与范围 |
| 更新日志 | [CHANGELOG.md](CHANGELOG.md) | Keep a Changelog 格式 |
| Issue 模板 | `.github/ISSUE_TEMPLATE/` | Bug 反馈、功能建议（表单式） |
| PR 模板 | `.github/pull_request_template.md` | 含本地检查清单与内存预算确认 |
| CI | `.github/workflows/ci.yml` | fmt + clippy + test + release build + 产物上传 |
| 发布 | `.github/workflows/release.yml` | 推送 `v*` 标签自动创建 GitHub Release |
| Gitee 同步 | `.github/workflows/mirror-gitee.yml` | `main` 与标签自动推送到 Gitee 镜像 |
| 依赖更新 | `.github/dependabot.yml` | Cargo 每周、Actions 每月检查更新 |
| 双远端推送脚本 | `scripts/push-all.ps1` | 本地一条命令同时推送 GitHub 与 Gitee |

### 双仓库工作流（GitHub 主仓 + Gitee 镜像）

1. 在 GitHub 创建 `deskdock` 仓库（公开），在 Gitee 也创建同名仓库（公开，**不要**勾选初始化 README）。
2. 本地关联远端并首次推送：

   ```powershell
   git remote add origin https://github.com/<你的 GitHub 用户名>/deskdock.git
   git remote add gitee  https://gitee.com/<你的 Gitee 用户名>/deskdock.git
   ./scripts/push-all.ps1
   ```

3. 在 GitHub 仓库的 **Settings → Secrets and variables → Actions** 添加：
   - `GITEE_REPO`：`<你的 Gitee 用户名>/deskdock`
   - `GITEE_TOKEN`：Gitee 私人令牌（设置 → 私人令牌，勾选 `projects` 即可）
   之后每次推送 `main` 与标签，`Mirror to Gitee` 工作流都会自动同步镜像；未配置密钥时该工作流会直接跳过，不影响 fork。
4. 建议在 GitHub 的 `main` 分支开启保护：要求 `CI / Build, lint & test (Windows)` 通过、至少 1 人 review、禁止 force push。
5. 发布新版本：修改 `Cargo.toml` 版本号与 `CHANGELOG.md` → 提交 → `git tag -a vX.Y.Z -m "DeskDock vX.Y.Z"` → `git push origin main --follow-tags`。GitHub Release 自动生成后，把同一份 `DeskDock-windows-x64.zip` 与更新日志贴到 Gitee 发行版即可。

> 仓库地址：GitHub 主仓 <https://github.com/Anobod1119/deskdock> · Gitee 镜像 <https://gitee.com/wzh1119/deskdock>。

## 已知限制

- **仅 Windows 11 x64**；启动台、侧栏与图标定位都基于主显示器，暂未实现多屏。
- 启动台为保证英文 / 拼音字母输入稳定，打开时临时解除输入法关联（IME 关闭），因此暂不支持直接输入中文关键词；中文名应用可通过其英文名称或目标可执行文件名搜索（如 `wechat` → 微信）。
- 台前调度只做「分组 + 缩略图 + 切换 / 关闭」，不会像 macOS 那样真正隐藏其他应用的窗口；Windows Terminal、独占全屏游戏等窗口无法抓取缩略图时会显示渐变占位卡片。
- fly-island 联动是窗口级避让与入口集成，不包含其内部功能（见上文说明）。
- 内存数据基于本机单屏 1080p 环境；不同 GPU 驱动、DPI、窗口数量与壁纸可能会带来几 MB 的波动。

## 致谢与许可

- [GPUI](https://github.com/zed-industries/zed/tree/main/crates/gpui)（Zed Industries，Apache-2.0）：GPU 界面框架与 Windows 后端。
- [fly-island](https://github.com/flyl1u/fly-island)（flyl1u，GPL-3.0）：灵感来源与联动伙伴；DeskDock 不包含其代码，仅在运行时通过窗口枚举与可执行文件探测与之互操作。
- 图标为手写 SVG，风格参考 Lucide 线条图标。
- 感谢每一位提交 Issue、PR 与建议的贡献者。

DeskDock 以 [MIT License](LICENSE) 开源。
