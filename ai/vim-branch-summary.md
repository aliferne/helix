# Helix Vim 兼容分支详细交接文档

> 更新于 2026-12-18；分支 `feat_agent_mod_vim`，最近代码提交 `74821837`，文档提交见 `git log -1`。
> 适用对象：接手该分支的新 Session Agent。开始前同时阅读仓库根目录 `AGENTS.md`。

## 1. 背景与总体目标

仓库是 Helix 编辑器源码。用户在 `feat_agent_mod_vim` 分支上希望把 Helix 的键位与操作习惯尽量改成 Vim/Neovim 风格，同时保留 Helix 自身的选择优先架构和独有能力（改绑到 `Alt-*` / `Alt-Space`）。

用户明确要求过：
- **不修改 `master` 分支**，全部工作留在 `feat_agent_mod_vim`。
- 不删除/编辑工作区和 `/tmp` 之外的文件；`.workbuddy/` 不删除。
- **绝不杀用户正在运行的 `vim` 进程**；任何进程清理先询问用户。
- 实现前用真实 Vim/Neovim 与文档实测语义，再写代码、测试和 `book/src/*` 文档。
- 普通模式**不显示选区高亮**，只显示光标；选区高亮只用于可视模式和需要的命令。
- `daw`/`diw` 等 Vim 操作符与 motion、count、dot repeat、text object 尽量和 Vim 一致。
- 多光标采用 vim-multiple-cursors 风格 `<C-n>/<C-p>/<C-x>/<C-c>`，且用户喜欢用 `<Esc>` 取消多光标，而不是 Helix 的 `,`。
- 搜索默认严格区分大小写（`editor.search.smart-case = false`），搜索匹配使用与可视选择相同的高亮样式（`ui.selection`），而不是下划线/`ui.highlight`；`*` 不污染 `/` 寄存器；`<Esc>` 可取消搜索高亮。

## 2. 提交历史

相对 `master` 的 6 个代码提交（由旧到新）：

1. `d4be3147` feat(vim): add Vim visual modes, multi-cursor, macros and docs
2. `9971957c` fix(vim): cancel visual multi-cursor on Esc and fix block word motions
3. `5ebbdc78` fix(vim): make blockwise `$` select to each line's end
4. `9e7c2771` feat(vim): highlight search matches and default to case-sensitive search
5. `b68ef3a7` fix(vim): cancel `<C-n>` multi-cursors on Esc and use selection style for search
6. `74821837` fix(vim): use cursor motions for normal mode and keep `*` out of `/` register

文档提交（`AGENTS.md` + `ai/`）在 `74821837` 之后单独提交。

## 3. 文件与实现总览

### 3.1 `helix-term/src/commands/vim.rs`（核心，约 2558 行）

线程本地状态：
- `VISUAL_STATE`: `VisualKind::{Char, Line, Block}` 与 `VisualState { kind, anchor_line, anchor_col, head_line, head_col }`。
- `LAST_VISUAL_SELECTION`: `gv` 使用的上次完整可视选区 `(DocumentId, Selection, Option<VisualState>)`。
- `VISUAL_LINE_RANGE`: 供 Ex 的 `'<`/`'>` 范围地址使用。
- `LAST_VIM_CHANGE`: `.` repeat 所需的 `VimRepeat`（motion/operator、text object、delete char、substitute char、toggle case char、insert replay 等）。
- `LAST_MACRO_REGISTER`: `@@` 重放上次宏。
- `VIM_MULTI_CURSOR`: 标记当前多光标是否由 Vim `<C-n>` 等命令创建；仅当此标记为 true 时普通/插入 Esc 才把多选收敛为单光标，避免破坏 Helix 自身多选测试工作流。

主要能力：
- **Vim operator-pending 状态机**：`VimOp::{Delete, Change, Yank, Indent, Unindent, Upper, Lower, SwapCase}`、`VimState`（前后 count、register、显式 count）、`VimStage`（Motion/Goto/Find/TextObject）、`vim_start_operator` / `vim_apply_selection` / `vim_execute_motion` / `vim_execute_textobject`。
- **运算符**：`d/c/y/>/</gu/gU/g~/=`，`dd/cc/yy`、`D/C/S/Y`、`x/X`、`s`、`r`、`~`，`ciw/caw/diw/daw/cw/cW` 等；带 count。`. ` repeat 通过 `VimRepeat` 和 `ui/editor.rs` 的回放逻辑完成（包括插入文本回放）。
- **Text objects**：支持 Vim 别名 `b->(`, `B->{`, `t->x` 及普通括号/引号 surround text object；`m` closest pair；“other char” 通过 `surround::find_nth_pairs_pos`。注意 `vi%` 不是 Vim 标准文本对象，曾误改后按用户反馈撤回；`v%` 使用 Helix `match_brackets` 可正常选中括号块（已加回归测试）。
- **可视模式**：`v` 字符、`V` 行、`<C-v>` 块；`vim_visual_char/line/block`、`vim_visual_left/right/up/down`、行首/行尾/首尾行/单词/查找移动、`I/A` 块插入/追加、`o` flip、`>`/`<` 缩进、`u/U/~` 大小写、`p/P` 粘贴等。退出可视模式 `vim_finish_visual_mode` 对块选使用左上角位置，普通可视使用主选区起点；离开 Select 时 `ui/editor.rs` 保存 `gv` 快照并调用此函数。
- **块选 ragged-right**：`VIM_EOL_COL = usize::MAX / 4` 哨兵列；`<C-v>` 中按 `$` 设置 `head_col = VIM_EOL_COL`，`visual_block_selection` 将每行 `end_col` 截断到各行自身内容长度，实现 Vim ragged-right 块选。之前还修过块/行可视单词移动（`vim_visual_word_impl` 用目标位置而不是过期范围起点，修复 `e` 卡住/不前进）。
- **多光标**：
  - `vim_add_cursor_next`：Normal/单光标 `<C-n>` 先选中光标下单词并进入 Select；后续 `<C-n>` 按当前选中文本全词/转义正则添加下一次出现，继续搜索时避免重复并回绕；支持多选编辑。
  - `vim_add_cursor_prev` `<C-p>`（移除主光标回到上一个）、`vim_skip_cursor` `<C-x>`（跳过当前匹配）、`vim_cancel` `<C-c>`（退出多光标/可视并收敛到单光标）。
  - `VIM_MULTI_CURSOR` 标记 + `take_vim_multi_cursor()`；`normal_mode` 若标记为真则 `vim_collapse_selections`；`vim_finish_visual_mode` / `vim_cancel` 清理标记。
- **宏**：`q{reg}` 录制（`q` 结束并写入小写寄存器）、`qA` 追加，`@{reg}` 回放、`@@` 重放上次宏。
- **搜索**：
  - `vim_search_word_forward`(`*`) / `vim_search_word_backward`(`#`)：按 Vim 文档的“光标附近单词”规则查找（keyword under cursor → 当前行光标后第一个 keyword → 光标下非空符号词 → 当前行光标后第一个非空词）；keyword 用 `\bkeyword\b`，符号词 `regex::escape`；支持 count、wrap；选中精确词本身（不含尾随空格）。
  - `*`/`#` **不写 `/` 寄存器**（用户个人要求，即使 Vim 原版会写入）。词搜索模式存入 `Editor.vim_search_pattern`；`*`/`#` 搜索时设置 `search_highlight` 为当前模式；`n`/`N` 映射到 `vim_search_next`/`vim_search_prev`，从 `vim_search_pattern` 取模式（没有时回退父模块 `search_next_or_prev_impl`）。`vim_search_repeat` 设置高亮并执行 count 次 `search_impl`。
  - 大小写：Vim 文档称 `*` 使用 `'ignorecase'`、忽略 `'smartcase'`；Helix 只有 `smart_case` 开关，因此 `*`/`#` 在 `smart_case = true` 时给模式加内联 `(?i)` 前缀，默认 false 时严格区分大小写。`/` 搜索也把带 `(?i)` 的模式存入 `vim_search_pattern`（按 smart-case 规则计算），使 `n`/`N` 行为一致。
  - `normal_mode`：若进入 `normal_mode` 前已是 Normal 模式（`was_normal`），清空 `search_highlight`，实现 `<Esc>` 取消搜索高亮；从 Insert/Select 退出不误清。
- **Vim 单词与字符移动（普通模式）**：
  - `vim_move_word_next_start/prev_start/next_end/prev_end` 及 long/WORD 版本；直接字符类扫描实现 Vim 的 keyword / 标点符号组 / 空白（含换行）语义，支持 count，不依赖 Helix `word_move` 返回的选区跨度；目标写成 `Range::point(target)`（`set_selection` 会规范为 1 宽光标）。
  - `vim_find_next_char`/`vim_find_prev_char`/`vim_till_char`/`vim_till_prev_char`：基于 `search::find_nth_char`，通过 `cx.editor.apply_motion` 记录 last motion 支持 `;` 重复；结果只定位单光标，不再留下从原位置到目标位置的 Helix 长选区；支持 `<Enter>` 按行处理（从父模块 `commands.rs` 的 `find_char_line_ending_motion` 逻辑移植改写为单光标）。
  - 目的：修复 `ev`、`bv` 选中整个单词的问题，确保普通模式移动是 Vim 光标语义；`w/b/e/W/B/E/ge/gE/f/F/t/T` 在 `keymap/default.rs` 中均已改为这些命令。操作符系统内部的 motion 计算保持原有实现（已有测试通过）。
- **命令/搜索历史窗口（`q:`/`q/`/`q?`，Vim 分屏形式）**：
  - `Editor.cmdwin: Option<CmdwinState>`（`helix-view/src/editor.rs`）记录 scratch doc、cmdwin view、来源 view/doc 和 `CmdwinKind::{Command,SearchForward,SearchBackward}`；新增 `Editor::new_scratch_document`。
  - 视图/布局：`View::cmdwin_prefix: Option<char>`、`View::fixed_height: Option<u16>`；`Document::is_cmdwin` + `CMDWIN_BUFFER_NAME = "[Command Line]"`（`display_name`、statusline 的 FileName/BaseName/AbsolutePath、bufferline 均显示 `[Command Line]`，不再与源 `[scratch]` 混淆）。`Tree::split_bottom` 在根布局底部插入全宽 Horizontal 子节点（把原根 children 包进保留原布局的 wrapper）；`Tree::recalculate` 的 Horizontal 布局支持固定高度（cmdwin `fixed_height = 7 文本行 + 1 状态栏 = 8`）；`Tree::remove` 在 cmdwin 视图移除后折叠 wrapper 恢复原根布局。
  - 前缀与行号：cmdwin view gutter layout 为 `[Spacer, LineNumbers, Spacer]`（去掉 diagnostics/diff）；`ui/editor.rs::render_gutter` 在 gutter 最左绘制 `:`/`/`/`?` 字符（并计入 `gutter_offset`）。`gutter.rs::line_numbers` 对 `cmdwin_prefix.is_some()` 强制相对行号（Normal/Select 下非当前行显示距离，当前行显示绝对行号，等价 Vim `number relativenumber`），并让 cmdwin 的最后空行显示行号而非 `~`，`line_numbers_width` 按含最后空行的总行数计算宽度。
  - `vim_open_cmdwin` 读取 `:` 或 `/` 历史（`Registers::read` newest-first 反转为 oldest-first，末尾追加空行），创建 scratch doc + 新 View（清空 gutter、设置前缀列与固定高度）并 `tree.split_bottom`；原来 buffer/view 仍留在上方且 selection/scroll 不变；`editor.focus(cmdwin_view)` 把焦点交给 cmdwin，光标初始在最后空行。禁止嵌套（E1292）。
  - `<CR>`：Normal 模式 `ret => vim_cmdwin_execute`；Insert 模式 `ret => vim_insert_enter`（cmdwin 内执行，否则 `insert::insert_newline`）。q: 取当前行，关闭并删除 cmdwin view/scratch doc、恢复焦点后调用 `execute_command_line`；非空且不同于最近历史时 push 到 `:` 寄存器。q///q? 取当前行（不 trim，保留搜索空格），push `/` 历史、设置 `search_highlight`/`vim_search_pattern`（`(?i)` smart-case 规则同 `/`），再 `search_impl` 前/后向搜索。
  - 关闭：`cmdwin_close` → `finish_cmdwin` 关闭 cmdwin view、删除 scratch doc、聚焦 source view；Normal `<Esc>`、`<C-c>`（`vim_cancel`）、`q: 内 :q/:quit/:close/:exit/:xit`（`execute_command_line` 特判）、`<C-w>q`/`:close`（`wclose` 特判，关闭 cmdwin 窗口）均走关闭；Insert `<Esc>` 先回 Normal；Select 退出仍走 `vim_exit_visual`。
  - 状态健壮性：`cmdwin_active(editor)` 校验 state.doc/state.view 仍有效，否则清理残留状态/孤儿 scratch doc 并聚焦 source view；`Editor::close_document` 在关闭 cmdwin scratch（如 `:bc`）时清 state、聚焦 source view；`Editor::close` 在直接关闭 cmdwin 视图时同样清理；修复 `:bc` 后仍报 E1292 的问题。
  - 窗口保留 Helix 每个 view 的 statusline（所以固定高度 8 = 7 行文本 + 状态栏）；未禁止在 cmdwin 里使用 `:e`/分屏等 Helix 命令（Vim 会报 E11），但关闭/切换后会通过 `cmdwin_active` 清理状态。

### 3.2 `helix-term/src/commands/typed.rs`

- 新增自定义 Ex 行范围和命令执行：
  - `VimRangeAddress`/`VimRangeExpr`、`vim_parse_address`、`vim_parse_range_prefix`、`vim_resolve_address`、`vim_resolve_range`、`vim_last_line`、`vim_select_line_range`：支持 `%`、`.`、`$`、`'<`、`'>`、行号、`a,b` / `a;b`。
  - `execute_command_line`：处理数字跳转、范围命令、`:range!cmd`（调用 `shell(..., ShellBehavior::Replace)` 过滤选区行）、`:range w !cmd` 与无范围 `:w !cmd`（调用 `vim_run_write_shell`，通过 `shell_impl_async` 传 stdin 并在 Markdown popup 显示输出）、以及无范围 shell 命令等；持久化范围状态。
  - `normal` 命令（typed command）：在范围行上执行 Vim normal 命令子集（见 `book/src/from-vim.md`：`A/I/i/a/o/O` 、`x/D/s/r` 等）；尚未是完整 Vim `:normal`。
  - `vim_write_shell_command` + `vim_run_write_shell`：改为 `run_shell_on_terminal`，不再在建当前 buffer 中开 shell popup。
  - 无范围 `!cmd`（Vim `:!cmd`）在 `execute_command_line` 顶层识别并交给 `run_shell_on_terminal`；`:sh` 无参数走交互 shell，`:sh cmd`/`run-shell-command` 走命令执行。
  - `run_shell_on_terminal`：真实 tty（`terminal::can_handoff()` 为真）时 push `TerminalRequest` 到全局队列，由 `Application` 事件循环执行；否则（integration、管道、Windows）同步 `shell_impl` 捕获输出，把输出（换行替空格）或 `Command run` 写入状态栏。`:range!cmd`/`:pipe` 仍走 pipe 过滤并写回 buffer。
  - `command_mode` 预填 `'<,'>`（从可视范围进入 `:` 时）。

### 3.3 `helix-term/src/terminal.rs` 与 `application.rs`（shell 终端交接）

- 新增 `terminal::TerminalRequest` 全局队列（`shell`, `command: Option<String>`, `stdin: Option<String>`, `display`, `wait_after_exit`）与 `can_handoff()`（非 Windows、非 integration 且 stdin/stdout 都是 tty）。
- `Application` 事件循环在每轮事件处理后若队列非空则 `handle_terminal_requests` → `run_terminal_request` 并重绘：
  1. `restore_term()`（退出 raw/alt screen/鼠标/扩展）；
  2. 临时忽略 `SIGTTOU`/`SIGTTIN`；
  3. `std::process::Command` 启动 `shell[0] shell[1..] cmd`（交互 shell 则只启动 `shell[0]`），stdout/stderr 继承 tty，stdin 默认继承、`Some(input)` 时 pipe 并由线程写入；`pre_exec` + 父进程双重 `setpgid(0,0)` 放入独立进程组，`tcsetpgrp` 交给子进程前台；
  4. `child.wait()`；回收前台进程组到 Helix；恢复信号处理；
  5. 成功时打印 `Press ENTER or type command to continue` 并 `read_line` 等回车；
  6. `terminal.claim()`（重试 10 次）、`compositor.resize`、`terminal.clear`、`needs_redraw`，回到事件循环重绘。
- 这样 `Ctrl-C` 只发给前台子进程，不会触发 Helix 自己的 SIGINT 退出逻辑；`:!`/`:sh`/`:w !` 都是 Vim 风格真实终端体验，不做 `SIGTSTP` 挂起。
- `normal_mode` 增加 cmdwin 分支：Insert → 回 Normal；Normal → `vim_cmdwin_cancel`；Select → `vim_exit_visual`。

### 3.4 `helix-term/src/commands.rs`

- 静态命令表注册 Vim 命令（operator、可视、多光标、宏、文本对象、Vim 搜索/移动/查找等）。
- `normal_mode`：Select 退出走 `vim_exit_visual`；`was_normal` 时清空 `search_highlight`；调用 `take_vim_multi_cursor()` 且标记为真时 `vim_collapse_selections`。
- `searcher`：使用 `ui::raw_regex_prompt`；保存 `previous_highlight`，Validate 更新 `last_search_register`/`search_highlight`/`vim_search_pattern`；Update 更新 `search_highlight`；Abort 回调恢复 previous highlight。
- `search_next_or_prev_impl`：搜索时更新 `search_highlight` 和带 `(?i)` 的 `vim_search_pattern`。
- `search_selection_impl` / `make_search_word_bounded`：在写入 `/` 寄存器/高亮的同时同步 `vim_search_pattern`。
- 注意：Helix 父模块的 `search_impl`、`shell_impl_async`、`shell`、`run_shell_command` 等仍在原处。

### 3.4 `helix-term/src/ui/mod.rs` 与 `ui/editor.rs`

- `raw_regex_prompt` 新增 `on_abort: impl Fn(&mut Context)` 参数；`regex_prompt` 传空回调保持兼容。
- 空输入（非 Abort）与 Abort 都恢复 `saved_selection` 和 view offset 并调用 `on_abort(cx)`；`PromptEvent::Abort` 分支恢复快照并回调，保证 `/` 取消恢复旧高亮。
- `ui/editor.rs`：
  - 普通模式渲染只绘制光标 span（无选区色）；Select/Insert 才绘制选区。
  - `doc_search_highlights(pattern, doc, inner, anchor, theme, smart_case)`：在可见视口范围构建正则、查找匹配，返回 `OverlayHighlights::Homogeneous`；主题使用 `ui.selection`（fallback `ui.cursor`），即搜索匹配与可视选择同高亮，不使用 `ui.highlight` 下划线。
  - 离开 Select 时调用 `vim_commit_visual_selection` / `vim_finish_visual_mode` / `vim_clear_visual_state`。
  - `.` repeat 集成 `vim_has_last_change` / `vim_last_change_enters_insert` / `vim_repeat_last_change`。

### 3.5 `helix-view/src/editor.rs`

- `SearchConfig.smart_case` 文档与 `Default` 改为 `false`（Vim 兼容默认区分大小写；可配置回 true）。
- `Editor` 新增：
  - `pub search_highlight: Option<String>`：当前用于渲染搜索高亮的模式。
  - `pub vim_search_pattern: Option<String>`：Vim `n`/`N` 使用的最近模式，独立于 `/` 寄存器，避免 `*` 污染 `/`；smart-case 导致的不敏感模式以 `(?i)` 内联 flag 存储。

### 3.6 `helix-term/src/keymap/default.rs`

- Normal 模式：`v/V/C-v`、`<C-n>/<C-p>`、`q`/`@`、`*`/`#`、`n`/`N`、Vim 运算符与 motion、Vim find；Helix 原生菜单/多光标辅助移到 `Alt-Space` / `Alt-*`（如 `Alt-j` copy_selection_on_next_line、`Alt-C`、`Alt-k/K`、`Alt-s` select_regex、`Alt-%` select_all、`A-.` repeat 等）。
- Select 模式：`h/j/k/l/space`、`w/b/e/W/B/E` 等走 `vim_visual_*`，`d/c/y/p/x/...` 操作选区，`a/i` 文本对象，`I/A` 块插入/追加，`v/V/C-v` 切换可视类型，`<Esc>` `exit_select_mode`，`<C-n>/...` 多光标；`n/N` 仍为 Helix `extend_search_next/prev`。
- Insert 模式：`esc`/`C-c` -> `normal_mode`，`C-r` insert_register 等。
- Vim 搜索/移动绑定：`f/F/t/T` -> `vim_find_*`/`vim_till_*`；`w/b/e/W/B/E` -> `vim_move_word_*`；`ge/gE` -> `vim_move_word_prev_end/prev_long_end`；`*`/`#` -> `vim_search_word_forward/backward`；`n/N` -> `vim_search_next/prev`。

### 3.7 文档与测试

- 文档更新：`book/src/from-vim.md`、`keymap.md`、`lsp.md`、`pickers.md`、`jumplist.md`、`commands.md`、`surround.md`、`textobjects.md`、`editor.md`。
- `helix-term/tests/test/commands/vim.rs`：24 个 Vim 集成测试，包括：
  `vim_default_keymap_bindings`、`vim_word_operators`、`vim_line_operators_and_counts`、`vim_text_objects`、`vim_case_operators`、`vim_indent_and_match_bracket`、`vim_visual_mode_operations`、`vim_dot_repeat`、`vim_visual_last_selection`、`vim_visual_textobject_aliases`、`vim_runtime_popup_hints`、`vim_search_case_and_highlight`、`vim_star_search_word`、`vim_normal_motions_use_cursor_semantics`、`vim_gc_comment_bindings`、`ex_visual_range_prefill_and_filter`、`ex_line_ranges_and_shell_filters`、`ex_normal_command_actions`、`vim_visual_line_and_block`、`vim_multi_cursor`、`vim_macros`、`vim_cmdwin_command_history`、`vim_cmdwin_search_history`、`vim_cmdwin_bindings`。
- 受键位/语义变化影响的 Helix 自带测试已适配（Space 菜单改 `Alt-Space`、注释 `gcc`、宏语法、Esc 折叠选区、insert 测试等）；后续改键位时注意 `helix-term/tests/test/commands/insert.rs`、`movement.rs`、`splits.rs`、`write.rs`、`commands.rs` 等。
- Prompt 补全菜单交互（`helix-term/src/ui/prompt.rs`）：记录最近一次渲染的网格 `completion_cols`/`completion_rows`；有补全列表时 `Up`/`Down` 在列主序列表上下循环移动选中项，`Left`/`Right` 在当前页按列横向移动同一行；无补全时保留原有 `Up`/`Down` 历史、`Left`/`Right` 光标移动；`Tab`/`Shift-Tab` 仍保留逐项选择补全。新增集成测试 `prompt_completion_arrow_navigation`（`tests/test/command_line.rs`，覆盖方向键空间移动及 Tab/Shift-Tab 逐项循环），文档更新在 `book/src/keymap.md` Prompt 表格。

## 4. 重要取舍与决策记录

1. **Helix selection-first 隐藏显示**：普通模式内部仍存在 Helix 选区范围（1 宽光标或命令遗留选区），但渲染层 `doc_selection_highlights` 在 Normal 模式只画光标；选区高亮只在 Select/可视模式和需要的命令出现。满足用户“普通模式下去除选区颜色”的要求。
2. **保留 Helix 独有功能但挪键位**：`Alt-Space` 打开原来的 Space 菜单；`Space` 是 Vim 右移。`s` 变为 Vim substitute（选字符进入插入），Helix 的 `select_regex` 挪到 `Alt-s`；`%` 是括号匹配，全选挪到 `Alt-%`；多光标辅助留在 `Alt-*`。
3. **Esc 多光标收敛的作用域**：用户希望 `<Esc>` 取消 `<C-n>` 多光标而非按 `,`。但 Helix 自身多选区工作流（例如 `Alt-j`/测试中的多选区插入后 Esc）需要保留选区。最终用线程本地 `VIM_MULTI_CURSOR` 标记仅在 Vim `<C-n>` 创建/扩展后为真时收敛；`normal_mode`、`vim_finish_visual_mode`、`vim_cancel` 清理标记。`<C-c>` `vim_cancel` 保持总是收敛到主光标（旧行为）。
4. **可视模式语义**：实现真正的 `v` 字符、`V` 行、`<C-v>` 块选；`<Esc>` 折叠选择；`gv` 恢复上次可视选区并重入 Select；`v%` 使用现有 `match_brackets` 工作（用户确认 `vi%` 不需要，之前为 `vi%` 做的 `%` 文本对象改动已撤回）。
5. **块选 `$` / 块单词移动**：块选 `$` 使用 `VIM_EOL_COL` 哨兵列实现每行到各自行尾的 ragged-right 选择；块/行可视单词移动使用实际目标位置而非旧范围起点，避免 `e` 卡住。
6. **搜索高亮显示**：用户明确不喜欢“单词底下下划线”或 `ui.highlight` 在某些主题看不清，要求像 `v` 正常选择一样的背景高亮 → 使用 `ui.selection`（fallback `ui.cursor`）。`/` 实时搜索高亮，接受后保留，Abort/清空输入恢复之前状态；Normal `<Esc>` 清空 `search_highlight`（包括 `*` 产生的高亮）。
7. **搜索大小写默认**：因 `/insertn` 误匹配 `INSERTN` 等，`editor.search.smart-case` 默认改为 `false`（严格区分）；仍可显式设 `true` 开启 smart-case。文档同步修改。
8. **`*`/`#` 语义与 `/` 寄存器**：
   - 按 Vim 文档查找光标附近词：keyword under cursor → 当前行后第一个 keyword → 光标下 non-blank 符号词 → 当前行后第一个 non-blank 符号词；整 keyword 边界；支持 count/wrap；精确选中单词（viw 而不是含尾随空格）。
   - 用户明确认为 **`*` 不应污染 `/` 寄存器**（与 Vim 原生略有不同）：模式存 `Editor.vim_search_pattern`，`n`/`N` 改走 `vim_search_next`/`vim_search_prev`；`/` 寄存器保持用户原值。
   - Vim 文档说明 `*`/`#` 用 `ignorecase` 而非 `smartcase`；Helix 只有 `smart_case` 开关，因此 `smart_case=true` 时用 `(?i)` 内联，默认 false 严格。
9. **普通模式 motion 必须是单光标语义**：用户发现 `ev`/`bv` 选中整个单词，指出 Helix 的“移动留下选区跨度”语义未清除。最终将 `w/b/e/W/B/E/ge/gE` 改为直接字符类扫描（keyword vs 标点组 vs 空白/换行）单光标目标；`f/F/t/T` 改为单光标并记录 last motion 供 `;`。`%`、`0/^/$`、`G/gg` 等原有 Helix 命令也基本返回 `Range::point`，`set_selection` 会 `ensure_invariants` 规范到最小 1 宽。操作符系统内部 motion 仍用原实现，测试保持通过。
10. **Ex/命令行与 shell 集成（已实现部分）**：
   - Helix 命令行是 typed-command 分发 + prompt（有签名/补全），不是 Vim Ex 解释器。我们加的 Ex range/`:normal`/`:range!`/`:w !`/`:!` 是有限兼容层，不代表完整 Ex。
   - **已实现 `q:`/`q/`/`q?` 命令行窗口**（Vim 风格底部全宽小分屏 scratch buffer + 左列前缀）和**终端交接 shell 执行**（见 3.3）：`:!cmd`/`:sh`/`:w !cmd` 在真实 tty 上把终端交给前台子进程，stdout/stderr 直接进终端；非 tty 回退同步 pipe 捕获并写状态栏；不再用 popup 展示 shell 结果。`:range!`/`:pipe` 过滤仍用 pipe（需要 stdin/stdout 捕获）。
   - 仍未做：完整 Ex（`:s`、`:g`、`:r !cmd`、表达式/脚本）；内嵌终端 buffer（PTY + libvterm）做 `:terminal`；Vim 的 E11 限制（cmdwin 中禁止切 buffer/开窗口等）未完整实现，只做了关闭/状态清理。`q:` 的 `<C-c>` 采用用户确认过的“取消关闭窗口”（Vim 原版是回到命令行模式保留当前行）；Insert `<Esc>` 回 Normal、Normal `<Esc>` 关闭是便利化取舍。

## 5. 已知限制与后续建议

- `:normal` 仅实现常用子集；没有 `:s`、`:g`、`:r !cmd`、完整表达式、用户命令、脚本；`q:`/`q/`/`q?` 已实现，视觉为底部全宽 7 行文本 + 状态栏分屏、左 gutter 显示 `:`/`/`/`?` 前缀 + 相对行号，状态栏/缓冲区名 `[Command Line]`，原 buffer 保留在上方。`:bc`/`:q`/`<Esc>` 等均清理 cmdwin 状态；在 cmdwin 中执行 `:e`/分屏等 Helix 窗口/缓冲区命令未像 Vim 一样报 E11，靠 `cmdwin_active`/close hooks 兜底清理。
- shell 终端交接仅 Unix 真实 tty；Windows/integration/重定向 stdio 回退为同步 pipe 捕获并写状态栏（无颜色/交互/流式）。`:range!`/`:pipe` 这类过滤器仍需要 stdin/stdout pipe，不走终端交接；交互 shell `:sh` 使用 `shell[0]`。终端交接与进程组/信号逻辑需要用户终端实际手测（integration 测试覆盖回退路径和 cmdwin buffer 行为）。
- `:!` 非零退出码当前只让子进程直接输出错误，不额外显示 `shell returned N`；回退路径会用 error 状态显示。
- `vim_search_pattern` 用 `(?i)` 内联存储 smart-case 状态；改 `smart_case` 配置后旧模式的内联 flag 不会自动重算，后续如要更精确可考虑存储 `(pattern, ignore_case)` 结构或在 n/N 重算。注意 `doc_search_highlights` 从 `search_highlight` 字符串重建正则时也会尊重内联 flag。
- `vim_find_char` 的 line-ending `<Enter>` 分支和 `;` repeat 已移植但不如普通字符测试覆盖充分，后续可补测试。
- 完整 208 项集成测试在早先提交 `9e7c2771` 曾全部通过；之后受用户环境线程数接近 `ulimit -u 4096` 影响，全量运行出现 `tokio`/`nucleo` 创建线程失败（非断言失败），最终代码后已通过全部 24 个 Vim 测试及关键回归测试。后续新 Session 测试时先检查线程余量、坚持 `--test-threads=1`；如全量失败先看是否 `Resource temporarily unavailable`。
- **本机构建注意**：`/tmp` 是 10M tmpfs，无法放 `CARGO_HOME` 或 rustc 临时文件；本次会话将 `~/.cargo` 复制到 `target/cargo-home` 并把未解包 crate 手动解包（`.cargo-ok` 写 `{"v":1}`），同时设置 `TMPDIR=target/tmp`。如果后续环境仍无 `/tmp/cargo-home`，可用同样方式或调整环境后运行测试。
- 新改动继续遵守：不动 `master`、不杀用户 vim、不改工作区/`/tmp` 之外文件、`.workbuddy/` 不删，完成测试后 `cargo fmt --all -- --check` 并提交到 `feat_agent_mod_vim`。
