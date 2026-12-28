# Architecture · 架构说明

DeskDock 是一个单进程、原生的 Windows 桌面应用：没有 WebView、没有 Electron、没有前端构建链。
一个 `deskdock.exe` 进程同时承载三个无边框置顶窗口：灵动岛、启动台、台前调度侧栏，全部由 GPUI（Zed 的 GPU UI 框架）渲染到 DirectComposition。

## 进程与窗口

```
┌──────────────────────────── deskdock.exe (一个进程) ────────────────────────────┐
│  GPUI main thread                                                              │
│   ├─ IslandView      WindowKind::PopUp · Transparent · 顶部居中 (320×40 ↔ 440×560) │
│   ├─ LaunchpadView   WindowKind::PopUp · Blurred    · 全屏，默认隐藏               │
│   └─ StageManagerView WindowKind::PopUp · Transparent · 左侧贴边 184×(屏高-20)     │
│                                                                                │
│  background threads (std::thread)                                              │
│   ├─ deskdock-hotkeys  RegisterHotKey + GetMessageW → BgEvent::Hotkey           │
│   ├─ deskdock-apps     Start Menu *.lnk 扫描 + SHGetImageList(JUMBO) 图标提取     │
│   ├─ deskdock-stage    EnumWindows 快照 + PrintWindow 缩略图（仅侧栏开启时）        │
│   └─ deskdock-media    Windows SMTC 媒体会话轮询与播放控制                         │
└────────────────────────────────────────────────────────────────────────────────┘
          │ async_channel (BgEvent)                      ▲ async_channel (MediaCmd)
          ▼                                              │
   Entity<AppState>  ── observe ──▶  三个 View 重新渲染
```

- `WindowKind::PopUp` 在 GPUI 的 Windows 后端上等价于 `WS_EX_TOOLWINDOW | WS_EX_TOPMOST`：不出现在任务栏与 Alt+Tab，并且始终置顶。所有窗口都关闭了标题栏与缩放。
- 窗口的实际屏幕位置/尺寸由 `src/win.rs` 里的 `SetWindowPos` 精确控制（按 DPI 换算）：小岛顶部居中、侧栏贴左、启动台铺满主屏。窗口尺寸变化直接触发 GPUI 的重排与重绘。

## 模块

| 文件 | 职责 |
| --- | --- |
| `src/main.rs` | 入口：创建通道、启动后台线程、打开三个窗口、事件循环 |
| `src/state.rs` | `AppState`：时钟/电池/内存读数、应用列表、窗口快照与缩略图、媒体信息、fly-island 状态；处理 `BgEvent` |
| `src/island.rs` | 灵动岛视图。悬停意图延迟 → 逐帧动画改变窗口尺寸（16 ms 一步，锚点顶部居中），紧凑胶囊与展开仪表盘两套布局 |
| `src/launchpad.rs` | 启动台视图。搜索过滤、方向键/回车/Esc、7 列应用网格、真实 shell 图标或渐变占位图标 |
| `src/stage.rs` | 台前调度视图。按进程路径把窗口分组，当前前台应用作为「当前舞台」，其余作为卡片；点击置前，右上角 × 关闭 |
| `src/media.rs` | SMTC（`GlobalSystemMediaTransportControlsSessionManager`）封装，WinRT 异步操作在专用线程阻塞读取 |
| `src/win.rs` | **全部 `unsafe` Win32 代码**：窗口放置、窗口枚举/预览、图标提取、快捷方式解析、ShellExecute、全局热键、系统信息、fly-island 发现 |
| `src/theme.rs` | 颜色、渐变、文案工具等设计令牌 |
| `src/icons.rs` + `assets/icons/*.svg` | 内联 SVG 图标（编译期 `include_bytes!`） |

## 后台事件（`BgEvent`）

```rust
enum BgEvent {
    Apps(Vec<AppEntry>),                       // 扫描结果（先到，让网格立即可用）
    Icon { index: usize, image: Arc<RenderImage> }, // 图标逐个到达
    Stage(StageSnapshot),                      // 窗口列表 + 前台 exe + 缩略图
    Media(MediaInfo),                          // 曲目/歌手/播放状态（仅变化时发送）
    Hotkey(i32),                               // 全局热键 id
}
```

GPUI 主线程通过一个 `cx.spawn` 循环读取 `bg_rx` 并调用 `AppState::handle_event`；各 View 在 `new` 时 `cx.observe(&state, …)`，状态变化时自动重绘。后台线程从不触碰 `Entity` 或窗口句柄。

## 关键实现细节

### 灵动岛动画

窗口本身要跟着内容变尺寸（否则透明区域会挡住桌面点击），所以动画循环直接在 GPUI 前台任务里逐步修改 `progress`，每步用三次缓出曲线把 `(320×40) → (440×560)` 的插值尺寸通过 `SetWindowPos` 写到窗口上，同时 `cx.notify()` 重绘内容。`progress` 跨过 0.5 时在紧凑/展开两套内容之间切换。

交互状态机：

- 悬停胶囊 `170 ms` → 自动展开（不固定）。
- 鼠标离开展开面板 `420 ms` → 收起（除非被图钉固定）。
- 图钉或折叠按钮在展开面板的右上角。

### 启动台图标

1. 用 `IShellLinkW::Load` + `GetPath` / `GetIconLocation` 解析 `.lnk` 的目标可执行文件、图标位置与图标索引（`%VAR%` 会被展开）；
2. `PrivateExtractIconsW(icon_path, index, 64, 64, …)` 直接按需要的尺寸取出 64 px `HICON`，`DrawIconEx` 画进 64×64 的 32 位顶向下 DIB；
3. 转换为 BGRA 后直接构造 `RenderImage`（不经过 PNG 编解码），以 `Arc` 共享给 GPUI；
4. 取不到图标位置或直接提取失败时，退回 `SHGetFileInfoW(SHGFI_ICON | SHGFI_LARGEICON)` 的经典 32 px 图标；再失败则由界面用渐变占位块。

> 不要用 `SHGetImageList(SHIL_JUMBO)`：系统 JUMBO 图像列表在第一次取图标后会在**本进程**缓存 256×256 位图（约 256 KB/个）。183 个应用会因此长期多占约 42 MB 内存。`PrivateExtractIconsW` 取出的 `HICON` 由我们 `DestroyIcon`，不会留下系统级缓存。

图标在后台线程逐个发送，启动台不必等全部图标就绪。

### 台前调度缩略图

- 每 `1.5 s` 用 `EnumWindows` 快照窗口（过滤不可见、DWM cloaked、工具窗口、开始菜单/搜索等 shell 表面、自己的窗口）。
- 对最多 10 个未最小化窗口调用 `PrintWindow(PW_RENDERFULLCONTENT)`，按 `DWMWA_EXTENDED_FRAME_BOUNDS` 裁掉 DWM 不可见边框，三角滤波缩到 `336×210` 以内。
- 侧栏关闭时 `stage_active` 原子标志为 false，线程跳过抓取，仅更新窗口列表。

> `PrintWindow` 对少数受保护/硬件加速窗口可能返回空白，此时界面回退到应用渐变占位卡片。若目标窗口无响应，抓取线程可能等待，但不影响 GPUI 主线程。

### 玻璃与材质

- 启动台窗口使用 `WindowBackgroundAppearance::Blurred`：GPUI 的 Windows 后端调用 `SetWindowCompositionAttribute(ACCENT_ENABLE_ACRYLICBLURBEHIND)`，再由 DirectComposition 的透明表面叠加半透明染色层。
- 小岛与侧栏使用 `Transparent` + 深色渐变、白色描边、彩色光晕叠加层，所有卡片为圆角裁切。
- 所有覆盖层窗口没有系统边框和系统阴影，阴影由内容层的描边/渐变模拟。

### fly-island 联动

fly-island 是 Tauri 2 + React + WebView2 应用（GPL-3.0），不是可链接的库；它会在运行时自行移动/缩放自己的窗口以贴合它的岛形布局，并且内存主要来自 WebView2 的多进程。因此 DeskDock **不**把 fly-island 的 HWND 强行 `SetParent` 进小岛面板（那会与它的定位逻辑冲突并把内存预算推高）。联动方式是：

1. 通过 `EnumWindows` 查找可见的 `fly-island.exe` 顶层窗口，判断是否运行；
2. 在常见安装位置或 `DESKDOCK_FLY_ISLAND` 环境变量中查找可执行文件；
3. 小岛展开卡片里提供「启动 / 下载 / 聚焦」按钮；
4. fly-island 运行时，DeskDock 自动把紧凑胶囊停靠到 fly-island 窗口左侧（`place_island(…, beside)`），两者不重叠；此时展开面板仍可正常使用，并在需要时置于最前。

## 内存预算

| 组成部分 | 说明 |
| --- | --- |
| deskdock.exe 私有工作集 | 任务管理器「内存」列的口径；空闲约 27.2 MB、展开灵动岛约 35.7 MB、打开启动台约 36.1–37.1 MB（均 < 40 MB） |
| deskdock.exe 总工作集 | 私有页 + 可共享页（D3D11 / DirectComposition / GPU 用户态驱动 / DirectWrite 字体缓存等），约 84–95 MB；共享页同时被其他进程使用，不计入任务管理器内存列 |
| WebView2 / fly-island | 仅在用户自行安装并启动 fly-island 时存在，属于独立进程，不计入 DeskDock |

设计上控制内存的手段：

- 不嵌入浏览器内核、不打包字体；
- 图标按 64 px 用 `PrivateExtractIconsW` 直接提取成 BGRA 原始数据（约 16 KB/个），不触发系统 JUMBO 图标列表的 256 KB/个进程内缓存；
- 缩略图 ≤ 336×210，随窗口关闭自动清理；侧栏隐藏时停止抓图；
- 展开/收起动画只在过渡期间以 16 ms 步进请求帧，静止时只有 1 Hz 的时钟/内存刷新与 1.5 s 一次的窗口快照；
- 进程内「MB 内存」读数通过一次 `NtQuerySystemInformation(SystemProcessInformation)` 调用读取自身进程的 `WorkingSetPrivateSize`（即私有工作集；失败时退回 `GetProcessMemoryInfo` 的总工作集）。不引入 PDH，因为实测 PDH 运行时本身会让进程多占约 8 MB。

具体实测数据与说明见 README「内存实测」一节。
