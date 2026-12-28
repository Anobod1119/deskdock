# 贡献指南 · Contributing to DeskDock

感谢你愿意参与 DeskDock！无论是修 Bug、加功能、改进文档还是分享使用体验，都非常欢迎。

## 目录

- [行为准则](#行为准则)
- [开发环境](#开发环境)
- [本地运行与测试](#本地运行与测试)
- [代码约定](#代码约定)
- [提交与分支约定](#提交与分支约定)
- [Pull Request 流程](#pull-request-流程)
- [发布流程（维护者）](#发布流程维护者)
- [仓库与镜像维护](#仓库与镜像维护)

## 行为准则

参与本项目即表示你同意遵守 [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md)。请保持友善、就事论事。

## 开发环境

- **系统**：Windows 11（x64）。DeskDock 目前只支持 Windows，其他平台的构建会被跳过。
- **Rust**：1.101.0 或更新（见 `Cargo.toml` 中的 `rust-version`）。`rust-toolchain.toml` 已固定工具链，使用 rustup 时执行 `rustup show` 会自动安装。
- **C++ 生成工具**：安装 Visual Studio Build Tools 2022，勾选「使用 C++ 的桌面开发」。GPUI 在 Windows 上使用 Direct3D 11 / Direct2D / DirectWrite 渲染，且部分依赖带 C/C++ 构建脚本。
- **推荐**：[fly-island](https://github.com/flyl1u/fly-island) 作为被嵌入的灵动岛本体；不安装时启动台与台前调度仍可运行。

```powershell
rustup show            # 自动安装 rust-toolchain.toml 中的 1.101.0
cargo build            # debug 构建
cargo run              # 启动 DeskDock
```

> 首次构建需要编译 GPUI 及渲染后端，耗时几分钟属于正常现象。

## 本地运行与测试

```powershell
cargo fmt --all -- --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --all-targets --locked
cargo build --release --locked
```

手工验收清单（提交界面相关改动前请逐项确认）：

- [ ] 本机装有 fly-island 时：DeskDock 启动后自动找到并嵌入 fly-island 窗口（`[DeskDockIslandHost]` 为宿主），点击岛可展开 / 收起，桌面其他区域点击穿透正常。
- [ ] 按 `Ctrl+Alt+Space` 打开启动台，Esc 关闭，输入可过滤应用，方向键 / Enter 打开选中项。
- [ ] 台前调度侧栏列出已打开的窗口缩略图，单击卡片可将对应窗口置前，`Ctrl+Alt+S` 可开关侧栏，`Ctrl+Alt+I` 可隐藏 / 显示宿主（岛）。
- [ ] 向 `DeskDockIslandHost` 窗口发送 `WM_CLOSE` 可优雅退出：fly-island 被分离并继续作为独立顶层窗口运行。
- [ ] 任务管理器「内存」列中 `deskdock.exe` 的读数空闲 / 打开启动台均在 40 MB 以内（release 构建，见 [README](README.md#内存实测)）。

## 代码约定

- 所有 `unsafe` Win32 调用集中在 `src/win.rs` 与 `src/host.rs`（宿主线程必须直接操作 Win32），其他模块只使用安全封装；如必须新增 `unsafe`，请在 PR 中说明原因。
- 模块划分保持现状：`host.rs`（Win32 灵动岛宿主 + guard 线程 + fly-island 嵌入/分离）、`launchpad.rs`（启动台）、`stage.rs`（台前调度）、`state.rs`（共享状态与后台事件）、`win.rs`（Win32 封装）、`theme.rs`（设计令牌）、`icons.rs`（内联 SVG）。
- 后台线程只通过 `async_channel` 向 GPUI 主线程发送 `BgEvent`（宿主线程通过 `HostCmd` 通道接收嵌入/分离/显示隐藏/退出命令），不要在后台线程直接访问 `Entity` 或 GPUI 窗口。
- 使用 `cargo fmt` 格式化；`clippy` 不允许出现警告。
- 新的界面颜色、圆角、字号优先复用 `src/theme.rs` 中的 token，保证启动台与台前调度观感一致。
- 新增 SVG 图标放在 `assets/icons/<name>.svg`，在 `src/icons.rs` 注册，单色图标使用 `currentColor`。
- 不在 DeskDock 进程内引入 WebView / Electron 等重型运行时；新增依赖请说明对内存和包体的影响。灵动岛由独立进程 fly-island 提供，只做窗口宿主与协调。
- 用户可见的文案以简体中文为主，必要处保持英文原词（如 Launchpad、Stage Manager）。

## 提交与分支约定

- 主分支为 `main`，始终保持可构建、可运行。
- 从 `main` 切出短生命周期分支：`feat/…`、`fix/…`、`docs/…`、`refactor/…`、`chore/…`。
- 提交信息采用 [Conventional Commits](https://www.conventionalcommits.org/zh-hans/)：
  - `feat(island): expand on hover with 170ms intent delay`
  - `fix(stage): skip cloaked UWP windows`
  - `docs: add memory measurement method`
- 一个 PR 只做一件事；较大的改动请先开 Issue 或 Discussion 对齐方案。
- 合并方式：默认 **Squash and merge**，PR 标题即最终提交信息。

## Pull Request 流程

1. 同步 `main` 并基于它创建分支。
2. 完成修改，补充或更新测试、`CHANGELOG.md`（`[Unreleased]` 小节）和文档。
3. 在本地跑完上面的检查命令，并在 Windows 上手工验收。
4. 提交 PR，按模板填写概要、测试方式与截图（界面改动必须附前后对比图或短视频）。
5. 维护者会尽快 review；合并后 GitHub Actions 会自动构建产物，`main` 变动会自动同步到 Gitee 镜像（如已配置密钥）。

## 发布流程（维护者）

1. 更新 `Cargo.toml` 的 `version` 与 `CHANGELOG.md`，把 `[Unreleased]` 改为新版本号并补上日期，提交 `chore(release): vX.Y.Z`。
2. 打标签并推送：

   ```powershell
   git tag -a vX.Y.Z -m "DeskDock vX.Y.Z"
   git push origin main --follow-tags
   ```

3. GitHub Actions 的 `Release` 工作流会编译 release 版本，生成 `DeskDock-windows-x64.zip`、校验文件并创建 GitHub Release。
4. `Mirror to Gitee` 工作流会把 `main` 和标签同步到 Gitee；在 Gitee「发行版」页面手动上传同一份 zip，并粘贴 `CHANGELOG.md` 对应段落即可。
5. 发布后检查：README 的版本徽章与内存数据、Release 附件、Gitee 镜像是否同步完成。

## 仓库与镜像维护

- **GitHub** 是主仓库；**Gitee** 是只读镜像（Issues 与 PR 请尽量在 GitHub 提出；Gitee 侧也会查看）。
- 推送需同时更新两个远端时，可先配置好 `origin`（GitHub）与 `gitee` 远端后运行：

  ```powershell
  ./scripts/push-all.ps1            # 推送 main 与所有标签到 origin 和 gitee
  ```

- GitHub Actions 同步 Gitee 需要在仓库 Secrets 中配置 `GITEE_TOKEN`（Gitee 私人令牌，勾选 `projects` 权限）与 `GITEE_REPO`（如 `wzh1119/deskdock`）。未配置时该工作流会跳过，不影响其他 CI。
- 分支保护建议：`main` 必须通过 `CI / Build, lint & test (Windows)` 检查，至少一名维护者批准；禁止直接推送。
- 安全相关问题请不要公开开 Issue，按 [SECURITY.md](SECURITY.md) 私下报告。

再次感谢你的贡献！ 🎉
