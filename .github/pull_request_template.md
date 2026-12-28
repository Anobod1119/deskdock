## Summary / 概要

<!-- What does this PR change and why? Link the issue: "Closes #123" -->

## Type of change / 变更类型

- [ ] Bug fix / 修复
- [ ] New feature / 新功能
- [ ] Refactor / 重构
- [ ] Performance / 性能优化
- [ ] Documentation / 文档
- [ ] CI or tooling / 工程与 CI

## How has this been tested? / 测试方式

<!-- Commands you ran, manual checks on Windows, before/after memory numbers if relevant -->

- [ ] `cargo fmt --all -- --check`
- [ ] `cargo clippy --all-targets -- -D warnings`
- [ ] `cargo test --all-targets`
- [ ] `cargo build --release` and launched the app manually

## Screenshots / 截图

<!-- For UI changes, attach before/after screenshots or a short clip. -->

## Checklist / 检查清单

- [ ] My code follows the existing module structure and keeps `unsafe` inside `src/win.rs`.
- [ ] I updated `CHANGELOG.md` under `[Unreleased]` if the change is user-visible.
- [ ] I updated the README (and `README.en.md`) when behaviour, shortcuts, or measured numbers changed.
- [ ] I did not introduce a WebView / Electron runtime or other heavy dependency that breaks the memory budget.
