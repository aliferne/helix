# Migrating from Vim

- [Quick mapping table](#quick-mapping-table)
  - [Motions](#motions)
  - [Editing](#editing)
  - [Search and replace](#search-and-replace)
  - [LSP and Neovim built-in plugins](#lsp-and-neovim-built-in-plugins)
  - [Text objects, surround and comments](#text-objects-surround-and-comments)
  - [Windows, buffers and pickers](#windows-buffers-and-pickers)
  - [Macros and registers](#macros-and-registers)
- [Helix-specific differences](#helix-specific-differences)
- [Delete/Change Commands](#deletechange-commands)
- [Navigation](#navigation)
- [Line Deletes](#line-deletes)
- [Comment lines, Completion, Search](#comment-lines-completion-search)
- [File actions](#file-actions)

Helix's editing model is strongly inspired from Vim and Kakoune, and a notable
difference from Vim (and the most striking similarity to Kakoune) is that Helix
follows the `selection → action` model. This means that whatever you are
going to act on (a word, a paragraph, a line, etc.) is selected first and the
action itself (delete, change, yank, etc.) comes second. A cursor is simply a
single width selection.

**This branch remaps Helix's default keymap to follow Vim/Neovim conventions**
for all features that have a direct Vim/Neovim counterpart, including the
built-in Neovim 0.11 LSP mappings (`grn`, `gra`, `grr`, `gO`, ...), Comment.nvim
style commenting, and the default `vim-unimpaired`-style `[`/`]` motions.

In addition to plain key remapping, Helix now implements Vim operator-pending
commands (`d`, `c`, `y`, `>`, `<`, `g~`, `gu`, `gU`) with motions, counts and
text objects, so `ciw`, `diw`, `caw`, `cw`, `dd`, `yy`, `D`, `C`, `S`, `yaw`,
`ci(`, `ci"`, `dfx`, `d2j`, `2dd`, etc. work as expected. `.` repeats the last
Vim change (including inserted text for changes such as `ciwfoo<esc>`).
Visual mode has all three Vim variants: characterwise `v`, linewise `V`, and
blockwise `Ctrl-v`, with `d`, `c`, `y`, `p`, `x`, `>`, `<`, `u`, `U`, `~`,
`I`/`A` (block insert/append), `o`, `r` and text objects. `Ctrl-n`/`Ctrl-p`/
`Ctrl-x`/`Ctrl-c` provide vim-multiple-cursors style multi-cursor selection.
Macros use Vim's native `q{reg}` ... `q` and `@{reg}` / `@@` syntax.

Normal mode renders only cursors (no selection highlight); the selection
highlight is shown in visual mode (`v`/`V`/`Ctrl-v`) and while Helix's
selection-first commands are used. Helix's own pickers and minor modes are
available under the `Alt-Space` leader (<kbd>Alt</kbd>+<kbd>Space</kbd>); Space
itself remains Vim's "move right". Helix's selection-first machinery remains
underneath all Vim operators, and Helix-specific multi-cursor helpers stay on
Alt keys.

*Note:* As Helix is inspired by Vim and [Kakoune](https://github.com/mawww/kakoune), some Helix-specific bindings are still different. The content of this page is inspired by [Kakoune Wiki](https://github.com/mawww/kakoune/wiki/Migrating-from-Vim).

NOTE: Unlike vim, `f`, `F`, `t` and `T` are not confined to the current line.

## Quick mapping table

### Motions

| Vim / Neovim | Helix in this branch | Notes |
| --- | --- | --- |
| `h j k l` | `h j k l` | same |
| `w b e W B E` | `w b e W B E` | same |
| `ge` / `gE` | `ge` / `gE` | previous word / WORD end |
| `0` / `^` / `$` | `0` / `^` / `$` | line start / first non-blank / line end |
| `gg` / `G` | `gg` / `G` | file start / last line (`gG` opens the line prompt) |
| `H` / `M` / `L` | `H` / `M` / `L` | top / middle / bottom of the screen |
| `f` `F` `t` `T` | `f` `F` `t` `T` | unlike Vim, not limited to current line |
| `;` | `;` | repeat last motion (`Alt-.` is still an alias) |
| `%` | `%` | matching bracket |
| `\|` | `\|` | go to column |
| `Ctrl-b` / `Ctrl-f` | `Ctrl-b` / `Ctrl-f` | page up / page down |
| `Ctrl-d` / `Ctrl-u` | `Ctrl-d` / `Ctrl-u` | half page down / up |
| `Ctrl-o` / `Ctrl-i` | `Ctrl-o` / `Ctrl-i` | jump backward / forward |
| `g;` | `g;` or `g.` | last modification |
| `gd` / `gD` / `gy` / `gi` | `gd` / `gD` / `gy` / `gi` | LSP definition / declaration / type / implementation |
| `gf` / `gx` | `gf` / `gx` | go to file / URL under cursor |
| `gh` / `gH` | `gh` / `gH` | enter select mode / select current line |

### Editing

| Vim / Neovim | Helix in this branch | Notes |
| --- | --- | --- |
| `i I a A o O` | `i I a A o O` | same |
| `x` | `x` | delete char under cursor (supports count) |
| `X` | `X` | delete char before cursor (supports count) |
| `d` | `d` | delete operator — waits for motion/text object (`dd`, `dw`, `diw`) |
| `D` | `D` | delete to end of line (`d$`) |
| `c` | `c` | change operator — waits for motion/text object (`cc`, `cw`, `ciw`) |
| `C` | `C` | change to end of line (`c$`) |
| `s` | `s` | substitute char(s) under cursor and enter insert mode |
| `S` | `S` | change current line (`cc`) |
| `y` / `Y` | `y` / `Y` | yank operator (`yy`, `yiw`, `y$`) / yank line (`yy`) |
| `p` / `P` | `p` / `P` | paste after / before |
| `.` | `.` | repeat last change (Vim operator or insert) |
| `r` | `r` | replace char(s) with typed char (supports count) |
| `R` | `R` | replace selection with yanked text |
| `~` / `gu` / `gU` / `g~` | `~` / `gu` / `gU` / `g~` | toggle char / lowercase / uppercase / swap-case operators (`gUiw`, `gUU`, `guu`) |
| `u` / `Ctrl-r` | `u` / `Ctrl-r` | undo / redo (`U` is an alias for redo) |
| `>` / `<` | `>` / `<` | indent/unindent operators (`>>`, `>j`, `<<`) ; select mode applies directly |
| `=` | `=` or `gq` | format selection / LSP format |
| `J` | `J` | join lines in selection |
| `Ctrl-a` / `Ctrl-x` | `Ctrl-a` / `Ctrl-x` | increment / decrement |
| `q` / `@` | `q{reg}` / `@{reg}` / `@@` | record into register / replay / repeat last macro |
| `<C-n>` / `<C-p>` / `<C-x>` / `<C-c>` | same | multi-cursor: select word/next occurrence, remove last cursor, skip current match, leave multi-cursor |
| `"+y` / `"+p` | `"+y` / `"+p` | Vim-style clipboard registers also work (`Alt-Space y`/`Alt-Space p` are aliases) |

### Search and replace

| Vim / Neovim | Helix in this branch | Notes |
| --- | --- | --- |
| `/` `?` `n` `N` | `/` `?` `n` `N` | same; all visible matches are highlighted (`hlsearch`/`incsearch`) and matching is case-sensitive by default |
| `*` / `#` | `*` / `#` | search forward/backward for the word nearest the cursor (whole keyword; selects the word itself) without overwriting the `/` register |
| `:%s/foo/bar/g` | `Alt-%` then `Alt-s` `foo<ret>` `cbar<esc>` | `Alt-%` selects whole file, `Alt-s` selects regex matches, `c` changes |
| `:s/foo/bar/g` on selection | `Alt-s` `foo<ret>` `cbar<esc>,` | selection-first workflow; `s` is Vim substitute |

Search is case-sensitive by default like Vim (`editor.search.smart-case = false`);
set `smart-case = true` to make lowercase patterns case-insensitive. The active
search pattern is kept in the `/` register and highlighted in every visible
view using the same selection highlight colour as visual mode (`ui.selection`);
pressing `<Esc>` in normal mode clears the search highlight, and cancelling the
search prompt (`<esc>`) restores the previous highlight.

### LSP and Neovim built-in plugins

| Vim / Neovim | Helix in this branch | Notes |
| --- | --- | --- |
| `K` | `K` | hover documentation (`Alt-Space k` alias) |
| `gd` / `gD` / `gy` / `gi` | `gd` / `gD` / `gy` / `gi` | go to definition / declaration / type / implementation |
| `grn` | `grn` | rename symbol (`Alt-Space r` alias) |
| `gra` | `gra` | code action (`Alt-Space a` alias) |
| `grr` | `grr` | references (`Alt-Space h` selects references) |
| `gri` / `grt` | `gri` / `grt` | implementation / type definition |
| `gO` | `gO` | document symbols (`Alt-Space s` alias) |
| `[d` / `]d` | `[d` / `]d` | previous / next diagnostic |
| `[D` / `]D` | `[D` / `]D` | first / last diagnostic |
| `gcc` (normal) / `gc` (visual) | `gcc` (normal) / `gc` (select) | comment toggle, Comment.nvim style |
| `]f` `[f` `]t` `[t` `]a` `[a` `]c` `[c` | same | tree-sitter-unimpaired style moves |
| `ds` / `cs` / `ys` (vim-surround) | `md` / `mr` / `ms` | Helix match-mode surround commands (`m` submenu) |

### Text objects, surround and comments

Vim text objects work both with operators in normal mode and in select mode:

- `ciw`, `diw`, `caw`, `daw`, `cw`, `yiw`, `yaw`, `dip`, `yip`, `ci(`, `ci"`,
  `di{`, `da[`, `cit`/`cat` (tag) — normal operator + text object
- `vif`, `vaf`, `viw`, `vaw`, etc. — visual text objects in select mode
- `gv` — reselect the last visual selection (and enter select mode); works
  from normal mode or select mode
- `ma<object>` / `mi<object>` — Helix's original match-mode text objects
- `ms<char>` — add surround, `mr<old><new>` — replace surround,
  `md<char>` — delete surround (`m` submenu)

While a Vim operator or text object is pending, the runtime popup lists the
available motions and text objects (including Vim aliases such as `b`/`B`/`t`).

### Windows, buffers and pickers

| Vim / Neovim | Helix in this branch | Notes |
| --- | --- | --- |
| `Ctrl-w s` / `Ctrl-w v` | same | horizontal / vertical split |
| `Ctrl-w h/j/k/l` | same | move between splits |
| `Ctrl-w w` | same | next window |
| `Ctrl-w q` / `Ctrl-w o` | same | close / only window |
| `gn` / `gp` (Helix) | `gn` / `gp` | next / previous buffer (pick them from the `Alt-Space` menu) |
| `Alt-Space f` / `Alt-Space F` | same | file picker / cwd file picker |
| `Alt-Space /` | same | global workspace search |
| `Alt-Space e` | same | file explorer |
| `Alt-Space d` / `Alt-Space D` | same | document / workspace diagnostics picker |

### Macros and registers

| Vim / Neovim | Helix in this branch | Notes |
| --- | --- | --- |
| `"a` | `"a` | select register `a` before yank/delete/paste |
| `qa` ... `q` | `qa` ... `q` | record macro into register `a`; `qA` appends |
| `@a` / `@@` | `@a` / `@@` | replay register `a` / repeat the last macro |
| `q:` / `q/` / `q?` | `q:` / `q/` / `q?` | open command-line / search history window |
| `"_` | `"_` | black-hole register |
| `"+` / `"*` | `"+` / `"*` | system / primary clipboard |

## Vim command-line ranges and Ex commands

When a visual selection is active in select mode (`v` / `V`) and you press `:`,
the command line is prefilled with `'<,'>` and the visual line range is stored
for Vim's `'<` and `'>` marks. Supported range addresses include `'<`, `'>`,
`%`, `.`, `$`, line numbers, and pairs such as `'<,'>`, `%`, or `1,5`.

Supported Ex-style range commands include:

| Vim command | Behaviour in this branch |
| --- | --- |
| `'<,'>normal A;` | Execute Vim normal-mode commands on every line in the range (`normal`/`norm`/`normal!`). Supports insertion commands (`A`, `I`, `i`, `a`, `o`, `O`), deletion (`x`, `D`, `s`, `r`). |
| `'<,'>!tr a-z A-Z` | Filter the selected lines through a shell command, replacing the range with the command output (same as `:pipe`). |
| `'<,'>pipe cmd` | Same filtering via Helix's existing `:pipe` command, now range-aware. |
| `'<,'>w !cat` | Send the range (or whole buffer without a range) to a shell command as stdin; output is shown on the terminal (status line when no tty is available), not in a popup. |
| `:%normal A;` | Apply the normal command to every line in the file. |
| `:!cmd` | Run a shell command on the real terminal, with stdin/stdout/stderr attached to the tty and a `Press ENTER` prompt afterwards; in non-tty contexts output is captured into the status line. |
| `:sh` | Start an interactive shell on the terminal; `:sh cmd` runs `cmd` like `:!cmd`. |

### Command-line window (`q:`, `q/`, `q?`)

`q:` opens the `:` history, `q/` the forward search history and `q?` the
backward search history (search and backward search share the same history)
in a Vim-style command-line window. Like Vim it is a full-width horizontal
split at the very bottom of the screen, 7 text rows high (plus Helix's
statusline), just above the command line, with `:`, `/` or `?` shown in a
one-column gutter to the left of every line. It shows line numbers in a
relative-numbering style (`number relativenumber` in Vim): the cursor line
shows its absolute line number while other lines show their distance from it.
Its statusline/bufferline name is `[Command Line]` (not `[scratch]`, which is
reserved for ordinary Helix scratch buffers). The original buffer stays
visible above it with its cursor and scroll position unchanged, while the
command-line window contains an editable scratch buffer. The history is shown
oldest first with an empty trailing line; the cursor starts on that last
line. Like Vim:

- `<CR>` in normal or insert mode executes the line under the cursor. For
  `q:` the line is executed as an Ex command against the original buffer; for
  `q/`/`q?` it becomes the search pattern in that direction. The window closes
  and the original buffer gets focus again.
- Insert mode can edit history lines before executing them. Only the executed
  line survives; other edits are discarded with the scratch buffer.
- `<Esc>` (normal mode), `<C-c>`, or `:q` typed inside the window close the
  window without executing anything and return to the original buffer.
  `<Esc>` in insert mode first returns to normal mode.
- `<C-w>q` / `:close` closes the command-line window itself; `:bc` on the
  scratch buffer also clears the window instead of leaving stale state.
- A command-line window cannot be opened from within another one (no
  nesting).

For example, run `q:` and edit/execute a previous Ex command, or `q/` and
press `k<CR>` to repeat an older search pattern.

For example, select lines in visual mode and run `:'<,'>normal A;` to append `;`
to each selected line, or `:'<,'>!cc -E -` to preprocess them through `cc -E`.
Other range-aware typed commands use the selected line range as their Helix
selection.

## Helix-specific differences

- **Selection-first underneath:** Helix always has a selection; a cursor is a
  one-character selection. Vim operators are implemented on top so `d`/`c`/`y`
  wait for a motion/text object in normal mode; in select mode (`v`/`V`) the
  current selection is acted on directly.
- **Regex selection is `Alt-s`:** `s` now behaves like Vim substitute
  (change char(s) and enter insert). `Alt-s` selects regex matches for
  multi-cursor editing, and `Alt-%` selects the whole file because `%` is
  matched-bracket.
- **Surround** stays in Helix's match mode (`ms`/`mr`/`md`) because Vim's
  `ys`/`ds`/`cs` operator-pending style conflicts with Helix's built-in
  surround commands; text objects such as `ci(`, `di"`, `da{` do work.
- **Visual block mode and multi-cursor:** `Ctrl-v` enters true blockwise visual
  mode, and `I`/`A` insert/append across the selected lines. In addition,
  vim-multiple-cursors style bindings work in normal and visual mode:
  `Ctrl-n` selects the word under the cursor / adds the next occurrence,
  `Ctrl-p` removes the last cursor, `Ctrl-x` skips the current match and
  `Ctrl-c` leaves multi-cursor/visual mode. `<Esc>` also cancels multi-cursor
  selections (including after leaving insert mode) and returns to a single
  cursor, without needing Helix's `,`. Helix's own multi-cursor helpers
  remain on Alt keys: `Alt-j` (add cursor below), `Alt-C` (add cursor above),
  `Alt-k` / `Alt-K` (keep/remove selections matching regex), `Alt-S` (split
  selection), `Alt-;` (collapse selection), `Alt-'` (flip selection), `Alt-X` /
  `Alt-x` (line bounds).
- **Vim cursor motions:** normal-mode `w`/`b`/`e`/`W`/`B`/`E`/`f`/`F`/`t`/`T`/`ge`/`gE`
  move a single cursor instead of leaving a Helix selection span, so entering
  visual mode afterwards (`ev`, `bv`, ...) starts at the cursor as in Vim.
- **Normal mode has no selection highlight:** like Vim/Neovim, only a cursor is
  drawn in normal mode; the selection colour (`ui.selection`) appears in visual
  mode (`v`, `V`,
  `Ctrl-v`) and while Helix selection-first commands are active.
- **Named marks (`ma`), replace mode (`R`) and the full Ex command set** are
  not implemented; the command-line window (`q:`, `q/`, `q?`), visual marks
  `'<`/`'>` and range Ex commands (`:normal`, `:!`, `:w !`) are supported as
  described above. Use `C-s`/`Alt-Space j` jumplist for named locations,
  `:format`/`=` for formatting, `:reload`, etc.
  `f`/`F`/`t`/`T` motions are not line-confined.

## Delete/Change Commands

delete a word:
* vim: `dw`
* helix: `dw` (Vim operator-pending, also `diw`/`daw`)

change a word:
* vim: `cw` / `ciw`
* helix: `cw` / `ciw` (both Vim operator-pending; `cw` changes to word end, `ciw` changes inside the word)

delete a character:
* vim: `x` / `X`
* helix: `x` / `X` (supports counts, e.g. `3x`)

copy a line:
* vim: `yy`
* helix: `yy` (also `Y`); paste with `p`/`P`

change a line:
* vim: `cc` / `S`
* helix: `cc` / `S` (Vim operator-pending)

global replace:
* vim: `:%s/word/replacement/g<ret>`
* helix: `Alt-%` `Alt-s` `word<ret>` `creplacement<esc>`

Explanation: `Alt-%` selects the entire buffer, `Alt-s` opens a prompt for a regex, `<ret>` validates the regex and reduces the selection to each match (hence, all occurrences of word are selected). `c` deletes the selection contents and enters insert mode, replacement is typed and then `<esc>` goes back to normal mode.

## Navigation

go to first line:
* vim: `gg`
* helix: `gg`

go to last line:
* vim: `G`
* helix: `G`

go to line start:
* vim: `0`
* helix: `0` (or `Home`)

go to line first non-blank character:
* vim: `^`
* helix: `^`

go to line end:
* vim: `$`
* helix: `$` (or `End`)

jump to matching bracket:
* vim: `%`
* helix: `%` (also `mm`)

jump to last modification:
* vim: `g;`
* helix: `g;` (also `g.`)

## Line Deletes

delete to line end:
* vim: `D`
* helix: `D` (also `t<ret>d`)

delete entire line:
* vim: `dd`
* helix: `dd` (Vim operator-pending; `Vd` in select mode also deletes the selected line)

Note: `2dd` deletes two lines, `yy`/`Y` yank the current line, and `cc`/`S`
change it.

## Comment lines, Completion, Search

auto complete:
* vim: `C-x` / `C-n` / `C-p`
* helix: `Ctrl-x` triggers completion; use `Ctrl-n`/`Ctrl-p` inside the menu

comment lines:
* vim: `gcc` (normal) / `gc` (visual)
* helix: `gcc` (normal) / `gc` (select)

search for the word under the cursor:
* vim: `*`
* helix: `*` (or `A-o*n` with tree-sitter/LSP, or `be*n` without)

block selection:
* vim: `C-v`, then expand your selection vertically and horizontally
* helix: `C-v` enters blockwise visual mode (`V` linewise, `v` characterwise); move with `h`/`j`/`k`/`l` or word motions, then use visual operators. `I`/`A` insert/append on every selected line. For multiple free cursors use `C-n`/`C-p`/`C-x`/`C-c` (vim-multiple-cursors style) or Helix's `Alt-j`/`Alt-C` helpers.

search "foo" and replace with "bar" in the current selection:
* vim: `:s/foo/bar/g<ret>`
* helix: `Alt-sfoo<ret>cbar<esc>,`

Explanation: `Alt-s` opens a prompt in the command line for a regex, and selects all matches inside the selection (effectively adding a new cursor on each match). Pressing enter finalises this step, and `c` changes the selections to "bar". When done, `<esc>` returns to normal mode, and `,` keeps only the primary selection. (Bare `s` is now Vim's substitute command.)

## File actions

select the whole file:
* vim: `ggVG`
* helix: `Alt-%` (since `%` matches brackets in this branch)

reload a file from disk:
* vim: `:e<ret>`
* helix: `:reload<ret>` (or `:reload-all<ret>` to reload all the buffers)

run shell command:
* vim: `:!command`
* helix: `:!command` (or `:sh command`; `:sh` alone starts an interactive shell on the terminal. `:w !command` pipes the buffer/range to stdin and shows its output on the terminal; there is no popup.) Use `Alt-Space |` / `:insert-output` to pipe through shell commands as Helix buffer edits.

setting a bookmark (bookmarking a location):
* vim: `ma` to set bookmark with name a. Use `` `a `` to go back to this bookmarked location.
* helix: there are no named bookmarks, but you can save a location in the jumplist with `C-s`, then jump back to that location by opening the jumplist picker with `Alt-Space j`, or back in the jumplist with `C-o` and forward with `C-i`

Helix allows [some limited movement in `insert` mode](https://docs.helix-editor.com/keymap.html#insert-mode) without switching to `normal` mode. `Ctrl-c` also leaves insert mode, like Vim.

Unlike Vim, under Helix, the cursor shape is the same (block) in insert mode and normal mode by default.
This can be adjusted in configuration:

```toml
[editor.cursor-shape]
insert = "bar"
```
