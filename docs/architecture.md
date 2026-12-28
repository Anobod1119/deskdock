# Architecture · 架构说明

DeskDock 是一个单进程、原生的 Windows 桌面增强工具：自带的 UI 由 GPUI（Zed 的 GPU UI 框架）渲染；顶部的「灵动岛」不再由 DeskDock 自己绘制，而是把 **fly-island 的原生窗口嵌入**进一个透明的 Win32 宿主窗口。桌面上的「岛」就是 fly-island 本身。

## 进程与窗口

```
deskdock.exe (一个进程)
├─ GPUI 主线程
│   ├─ LaunchpadView      WindowKind::PopUp · Blurred    · 全屏，默认隐藏
│   ├─ StageManagerView   WindowKind::PopUp · Transparent · 左侧贴边 184×(屏高-20)
│   └─ 事件消费 / 动画 / 状态：Entity<AppState>
│
├─ deskdock-host 线程（纯 Win32，无 GPUI 表面）
│   └─ DeskDockIslandHost 窗口，位置 (0,0)，大小 屏宽 × (屏高-100)，透明 + 点击穿透
│        └─ fly-island.exe 的主窗口（WS_CHILD 子窗口，由 guard 线程保持宿主关系）
│
├─ deskdock-host-guard 线程
│   └─ 每 4 ms 检查并恢复子窗口的 WS_CHILD 样式与父子关系
│
├─ deskdock-poser 线程        窗口定位 / 显示隐藏 / 输入法处理 / 台前调度切换
├─ deskdock-hotkeys 线程      Ctrl+Alt+Space / S / I
├─ deskdock-apps 线程         开始菜单扫描 + PrivateExtractIconsW 图标提取
└─ deskdock-stage 线程        EnumWindows 快照 + PrintWindow 缩略图（仅侧栏可见时）
             │  async_channel (BgEvent)
             ▼
      Entity<AppState>  ── observe ──▶  LaunchpadView / StageManagerView
```

- 所有 GPUI 窗口都是 `WindowKind::PopUp`（`WS_EX_TOOLWINDOW | WS_EX_TOPMOST`，带 `WS_EX_NOREDIRECTIONBITMAP` + DirectComposition）：不进任务栏与 Alt+Tab，始终置顶。
- 窗口的实际屏幕位置/尺寸由 `src/win.rs` 里的 `SetWindowPos` 经 poser 线程精确控制（按 DPI 换算）。

## 为什么灵动岛改用 fly-island 内嵌

fly-island 是一个功能完整的 Tauri 2 + React 灵动岛。与其在 DeskDock 里重写一个弱化版，不如直接把它的主窗口嵌进来：

1. **透明宿主窗口**：`deskdock-host` 线程创建一个普通 Win32 弹出窗口，位于 `(0, 0)`、大小 `屏宽 × (屏高−100)`。用 `DwmEnableBlurBehindWindow` 把整个客户区设为模糊/透明区域（与 tao 给 `transparent: true` 窗口使用的技术相同），窗口自身不绘制任何背景，因此桌面与普通窗口完全透出；`WM_NCHITTEST` 在非岛区域返回 `HTTRANSPARENT` 实现点击穿透。
2. **不移动子窗口的 SetParent**：宿主客户区原点正好是屏幕原点 `(0, 0)`，所以 `SetParent(fly, host)` 后 fly-island 的窗口坐标（例如它自己算出的顶部居中舞台 `(410, 0)`）仍然完全正确。fly-island 的 `apply_stage_geometry`、缩放、动画、悬停/点击逻辑都不需要改。
3. **样式冲突与 guard**：fly-island（tao）在每次切换鼠标穿透、焦点或展开状态时会把 `GWL_STYLE` 重写回顶层窗口样式（`WS_POPUP`/标题栏等），Windows 随之可能把子窗口踢出宿主。`deskdock-host-guard` 线程每 4 ms 检查一次：只要发现 `WS_CHILD` 丢失、`WS_POPUP` 出现或父窗口不再是宿主，就立刻 `SetParent` 回来、写回子窗口样式并发 `SWP_FRAMECHANGED`。实测点击展开、切换鼠标进出后仍能保持内嵌。
4. **鼠标路由**：`WM_NCHITTEST` 里，如果光标落在子窗口矩形内且子窗口当前没有 `WS_EX_TRANSPARENT`（fly-island 自己维护这个标志：光标不在岛的形状内时设为透明），就交给 `DefWindowProcW` 让系统把鼠标消息送进子窗口层级；否则返回 `HTTRANSPARENT` 穿透到桌面、台前调度或启动台。`WS_EX_NOACTIVATE` 不能加在宿主上，否则点岛屿时 WebView2 拿不到焦点；取而代之的是把宿主高度设为 `屏高 − 100`——一个「盖满整块屏幕」的前台窗口会被 fly-island 的 game/fullscreen 检测误判为全屏游戏而立刻收起岛屿。
5. **启动 / 退出**：启动时如果检测到 fly-island 已安装但未运行，会先 `taskkill` 掉可能失去窗口的残留实例再重新启动 fly-island，窗口出现后 1.5 秒内自动嵌入。正常退出（宿主窗口收到 `WM_CLOSE`，例如 `taskkill /IM deskdocks.exe` 不带 `/F`，或以后托盘退出）会通过 `BgEvent::QuitRequested` 走 GPUI 的 `App::quit` → `on_app_quit` → `host::shutdown()`：先把 fly-island 窗口 `SetParent(NULL)`、恢复原样式并放回顶部居中，再销毁宿主窗口，因此 **fly-island 会继续独立运行**。
6. **已知边界**：如果 DeskDock 被强制结束（`taskkill /F`、任务管理器结束进程），作为子窗口的 fly-island 主窗口会随宿主销毁；fly-island 进程仍在但没有主窗口，下次启动 DeskDock 会自动清掉残留实例并重启它。

### GPUI 窗口为什么不能当宿主

GPUI 的 Windows 后端使用 `WS_EX_NOREDIRECTIONBITMAP` + DirectComposition 交换链。这类窗口没有重定向表面，子 HWND 会被交换链盖住而不可见（已实测）。因此宿主窗口必须是普通 Win32 窗口，单独一个线程运行消息循环；GPUI 仍负责启动台与台前调度。

## 模块

| 文件 | 职责 |
| --- | --- |
| `src/main.rs` | 入口：通道、后台线程、宿主线程、两个 GPUI 窗口、退出钩子 |
| `src/host.rs` | 纯 Win32 灵动岛宿主线程 + guard 线程：创建透明点击穿透窗口、嵌入/分离 fly-island、处理 `WM_CLOSE`、维护启用状态 |
| `src/state.rs` | `AppState` 与 `BgEvent`（应用、图标、台前调度快照、热键、退出请求）；同步 fly-island 嵌入状态 |
| `src/launchpad.rs` | 启动台视图：搜索、方向键/回车/Esc、7 列应用网格 |
| `src/stage.rs` | 台前调度视图：按进程分组、当前舞台、缩略图、单击置前、`×` 关闭 |
| `src/win.rs` | 全部 `unsafe` Win32 封装：热键、poser 线程定位/显示、窗口枚举与缩略图、图标提取、快捷方式解析、fly-island 发现与重启 |
| `src/theme.rs` | 颜色、渐变等设计令牌 |
| `src/icons.rs` + `assets/icons/*.svg` | 4 个内联 SVG 图标（search / sidebar / close / window） |

## 后台事件（`BgEvent`）

```rust
enum BgEvent {
    Apps(Vec<AppEntry>),                       // 扫描结果（先到，让网格立即可用）
    Icon { index: usize, image: Arc<RenderImage> }, // 图标逐个到达
    Stage(StageSnapshot),                      // 窗口列表 + 前台 exe + 缩略图
    Hotkey(i32),                               // 全局热键 id
    QuitRequested,                             // 宿主窗口收到 WM_CLOSE → 优雅退出
}
```

GPUI 主线程通过一个 `cx.spawn` 循环读取 `bg_rx` 并调用 `AppState::handle_event`；各 View 在 `new` 时 `cx.observe(&state, …)`，状态变化时自动重绘。后台线程从不触碰 `Entity` 或窗口句柄。

## 关键实现细节

### 启动台图标

1. `IShellLinkW::Load` + `GetPath` / `GetIconLocation` 解析 `.lnk` 的目标可执行文件、图标位置与索引（`%VAR%` 会被展开）；
2. `PrivateExtractIconsW(icon_path, index, 56, 56, …)` 取出 56 px `HICON`，`DrawIconEx` 画进 56×56 的 32 位顶向下 DIB，转成 BGRA 后直接构造 `RenderImage`；
3. 失败时退回 `SHGetFileInfoW(SHGFI_ICON | SHGFI_LARGEICON)` 的经典小图标；再失败则显示渐变占位块。

> 不要用 `SHGetImageList(SHIL_JUMBO)`：系统 JUMBO 图像列表在第一次取图标后会在**本进程**缓存 256×256 位图（约 256 KB/个），183 个应用会长期多占约 42 MB。

图标在后台线程逐个发送，启动台不必等全部图标就绪。

### 台前调度缩略图

- 每 `1.5 s` 用 `EnumWindows` 快照窗口（过滤不可见、DWM cloaked、工具窗口、开始菜单/搜索等 shell 表面、自己的窗口）。
- 对最多 10 个未最小化窗口调用 `PrintWindow(PW_RENDERFULLCONTENT)`，按 `DWMWA_EXTENDED_FRAME_BOUNDS` 裁掉 DWM 不可见边框，三角滤波缩到 `336×210` 以内；近全黑的失败抓取会被丢弃。
- 侧栏关闭时 `stage_active` 原子标志为 false，线程跳过抓取，仅更新窗口列表。

### 玻璃与材质

- 启动台窗口使用 `WindowBackgroundAppearance::Blurred`（`SetWindowCompositionAttribute` 亚克力模糊）+ DirectComposition 透明表面叠加半透明染色层。
- 台前调度侧栏使用 `Transparent` + 深色渐变、白色细描边与低透明度色晕。
- 灵动岛的材质由 fly-island 自己绘制（液态玻璃等），DeskDock 只提供透明宿主。

### fly-island 发现

`find_fly_island_window` 在顶层窗口里筛选 `fly-island.exe` 且位置靠上、宽高足够（≥600×200）的舞台窗口，忽略 tao 的 16×16 辅助窗口；已嵌入的子窗口由 `host::hosted_fly` 直接返回。

## 内存预算

| 组成部分 | 说明 |
| --- | --- |
| deskdock.exe 私有工作集 | 任务管理器「内存」列的口径；空闲约 26.8 MB、打开启动台约 35.2–37.7 MB、使用后约 37 MB |
| deskdock.exe 总工作集 | 私有页 + 可共享页（D3D11 / DirectComposition / GPU 用户态驱动 / DirectWrite 字体缓存等），约 80–91 MB |
| fly-island.exe / WebView2 | 灵动岛本体，独立进程（约 100 MB 级别），不计入 DeskDock 的 <40 MB 指标 |

控制内存的手段：灵动岛不再由 GPUI 渲染（少一个 GPUI 窗口与视图）、删除了 SMTC 媒体轮询线程、不嵌入浏览器内核、不打包字体、图标 56 px 直接提取（约 12 KB/个，无系统 JUMBO 缓存）、缩略图 ≤ 336×210 且随窗口关闭清理、宿主为纯 Win32 窗口（无额外交换链）。具体实测见 README「内存实测」。
