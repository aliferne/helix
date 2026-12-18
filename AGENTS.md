# AGENTS.md — Helix Vim-compatibility branch handoff

**新 Session 的 Agent 开始工作前，请先阅读本文件和 `ai/vim-branch-summary.md`（详细改动、取舍与后续计划都在那里）。**

## 项目与分支
- 仓库：`/home/ferne/code/self-proj/helix`（Helix 编辑器 Rust 源码）。
- 当前工作分支：`feat_agent_mod_vim`。**绝不要修改或提交到 `master`**。
- 目标：在 Helix 的选择优先（selection-first）架构上，实现接近 Vim/Neovim 的键位与语义；保留 Helix 独有能力但改绑到 `Alt-*` / `Alt-Space`。
- 在 `74821837` 及文档提交之后，当前又新增了 `q:`/`q/`/`q?` 命令/搜索历史窗口和 shell 终端交接（`terminal.rs`/`application.rs`/`typed.rs`/`vim.rs`），见 `git log -3` 和 `ai/vim-branch-summary.md`。
- 此前 Vim 相关改动累计于 `d4be3147`、`9971957c`、`5ebbdc78`、`9e7c2771`、`b68ef3a7`、`74821837`。

## 必须遵守的约束
- **不要改动 `master` 分支**；所有提交留在 `feat_agent_mod_vim`。
- **不要删除/编辑工作区和 `/tmp` 之外的文件**（工作区内可以改代码和文档；`.workbuddy/` 是项目记忆目录，不要删除）。
- **绝对不要杀用户正在运行中的 `vim` 进程**。任何可能需要清理进程的操作必须先询问用户；清理自己启动的测试进程时也要小心区分用户进程。
- 测试必须优先单线程运行，原因见下节；不要无故清理用户进程或改系统配置。
- 实现 Vim 行为前，尽量先用真实 `/usr/bin/vim`、`/usr/bin/nvim` 或 `/usr/share/vim/vim91/doc/*.txt` 验证语义，并补测试与 `book/src/*` 文档。

## 构建与测试
仓库依赖与缓存已复制到 `/tmp/cargo-home`。线程上限较低（`ulimit -u` 通常为 4096），完整集成测试较慢，需单线程：

```bash
cd /home/ferne/code/self-proj/helix
TOKIO_WORKER_THREADS=1 RAYON_NUM_THREADS=1 \
CARGO_HOME=/tmp/cargo-home CARGO_BUILD_JOBS=1 \
CARGO_PROFILE_TEST_DEBUG=0 HELIX_DISABLE_AUTO_GRAMMAR_BUILD=1 \
cargo test --offline -p helix-term --features integration --test integration \
  'test::commands::vim' -- --test-threads=1
```

- 必须加 `--features integration`，否则会得到 0 个测试。
- `HELIX_DISABLE_AUTO_GRAMMAR_BUILD=1` 可避免 build script 线程池耗尽。
- `CARGO_PROFILE_TEST_DEBUG=0` 规避 `rust-lld` OOM（`ulimit -v` 限制）。
- 若 Cargo 解包 registry 失败，缓存/已解包源在 `/tmp/cargo-home`；`.cargo-ok` 内容必须是 `{"v":1}`。
- 格式检查：`cargo fmt --all -- --check`；diff 检查：`git diff --check`。
- 当前 `test::commands::vim` 共 **24** 个集成测试，最近一次全部通过（新增 `vim_cmdwin_command_history`、`vim_cmdwin_search_history`、`vim_cmdwin_bindings`）；最新完整 208 项套件在早先提交 `9e7c2771` 曾 208/208 通过，之后本机用户线程数接近 `ulimit -u 4096` 时完整套件可能因 `tokio`/`nucleo`/`fork` 失败被环境污染（非断言失败），重跑前先确认线程余量。

## 当前功能速览
- `helix-term/src/commands/vim.rs`：Vim operator-pending（`d/c/y/>/</gu/gU/g~/=` 等 + counts + text objects + `.` repeat）、`v/V/C-v` 可视模式（含块选 `I/A`、块选 `$` ragged-right）、`<C-n>/<C-p>/<C-x>/<C-c>` 多光标、`q{reg}`/`qA`/`@{reg}`/`@@` 宏、Vim `*/#` 词搜索及 `n/N`、单词/查找类普通模式移动（单光标语义）、**`q:`/`q/`/`q?` 命令/搜索历史窗口**（Vim 风格：底部全宽 7 行文本 + 状态栏的分屏，左列显示 `:`/`/`/`?` 前缀，并显示相对行号（当前行绝对、其它行相对距离），名称/状态栏显示 `[Command Line]` 而非 `[scratch]`，原 buffer 保留在上方；`<CR>` 执行/搜索，`<Esc>`/`<C-c>`/`:q` 关闭，`:bc` 等关闭 scratch 时自动清理状态）。
- `helix-view` 视图/布局扩展：`View::cmdwin_prefix`、`View::fixed_height`；`Document::is_cmdwin` + `CMDWIN_BUFFER_NAME = "[Command Line]"`；`gutter.rs` 对 cmdwin 强制相对行号并给最后空行编号；`Tree::split_bottom` 在根布局底部插入全宽行，`Tree::recalculate` 的 Horizontal 布局支持固定高度，移除该视图时还原原根布局。
- `helix-term/src/ui/prompt.rs`：命令行/prompt 补全菜单支持方向键：有补全时 `Up/Down` 按列主序上下循环移动选择，`Left/Right` 在当前页列间横向移动同一行；无补全时恢复原有光标/历史行为。`Tab`/`Shift-Tab` 仍保留逐项选择补全。
- `helix-term/src/commands/typed.rs`：自定义 Ex 行范围解析、`:normal`（子集）、可视范围 Ex 命令、`:range!cmd` 过滤、`:!cmd`/`:sh`/`:w !cmd` 走真实终端交接。
- `helix-term/src/terminal.rs` + `application.rs`：shell 命令终端交接请求队列；真实 tty 时 `restore_term` → 子进程 `inherit` stdio + 独立前台进程组 → 等待/按 Enter → `claim` 重绘；非 tty（integration/管道/Windows）回退 pipe 捕获并写入状态栏，不再用 popup 展示 shell 输出。
- `helix-term/src/commands.rs` / `keymap/default.rs` / `ui/editor.rs` / `ui/mod.rs` / `helix-view/src/editor.rs`：键位映射、搜索高亮、普通模式只显示光标、`SearchConfig.smart_case` 默认 `false`、`search_highlight` 与独立 `vim_search_pattern`。
- 文档：`book/src/from-vim.md`、`keymap.md`、`editor.md` 等已更新。

## 当前尚未实现 / 下一步方向（详见 `ai/vim-branch-summary.md`）
- 命令行仍不是完整 Ex（`:s`、`:g`、`:r !cmd`、完整表达式/脚本等未实现）；`q:`/`q/`/`q?` 已实现。
- shell 集成已实现“终端交接”（非 PTY）：`:!cmd`/`:sh`/`:w !cmd` 真实 tty 子进程、独立前台进程组、`Press ENTER` 返回；暂无内嵌终端 buffer（PTY + libvterm）做 `:terminal`。真实 tty 路径依赖本机终端，integration 测试覆盖的是非 tty 回退路径。
- 其他已知边界见 `ai/vim-branch-summary.md` 的「已知限制」与「决策记录」。

## 工作日志
- 详细变更、设计取舍、测试记录：`ai/vim-branch-summary.md`。
- 项目自动记忆：`.workbuddy/memory/YYYY-MM-DD.md`（当前持续到 `2026-12-16.md`）。
