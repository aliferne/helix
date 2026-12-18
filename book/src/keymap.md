## Keymap

- [Normal mode](#normal-mode)
  - [Movement](#movement)
  - [Changes](#changes)
    - [Shell](#shell)
  - [Selection manipulation](#selection-manipulation)
  - [Search](#search)
  - [Minor modes](#minor-modes)
    - [View mode](#view-mode)
    - [Goto mode](#goto-mode)
    - [Match mode](#match-mode)
    - [Window mode](#window-mode)
    - [Space mode](#space-mode)
      - [Popup](#popup)
      - [Completion Menu](#completion-menu)
      - [Signature-help Popup](#signature-help-popup)
    - [Unimpaired](#unimpaired)
- [Insert mode](#insert-mode)
- [Select / extend mode](#select--extend-mode)
- [Picker](#picker)
- [Prompt](#prompt)

> 💡 Mappings marked (**LSP**) require an active language server for the file.

> 💡 Mappings marked (**TS**) require a tree-sitter grammar for the file type.

> ⚠️ Some terminals' default key mappings conflict with Helix's. If any of the mappings described on this page do not work as expected, check your terminal's mappings to ensure they do not conflict. See the [wiki](https://github.com/helix-editor/helix/wiki/Terminal-Support) for known conflicts.

> 💡 This branch changes the default keymap to follow Vim/Neovim conventions
> wherever Helix has a direct counterpart (for example `grn` for rename,
> `gra` for code actions, `K` for hover, `0`/`^`/`$` for line motions).
> Helix-specific commands that have no Vim equivalent are kept on `Alt-*`
> keys, and the Helix picker/menu leader is `Alt-Space` (Space moves right).
> Normal mode draws only a cursor; the selection highlight is used in visual
> mode (`v` character, `V` line, `Ctrl-v` block) and Helix selection-first
> commands. `Ctrl-n`/`Ctrl-p`/`Ctrl-x`/`Ctrl-c` provide vim-multiple-cursors
> style multi-cursor selection, and `q{reg}`/`@{reg}` record and replay macros.
> `q:`/`q/`/`q?` open the command/search history in a 7-line full-width split
> at the bottom (with `:`/`/`/`?` in the left gutter, relative line numbers,
> and `[Command Line]` as its name), like Vim's command-line window; press
> `<CR>` on a line to execute it, `<Esc>` in normal mode or `:q` closes it.
> `:!cmd`/`:sh` run shell commands on the real terminal instead of a popup.
> See [Migrating from Vim](./from-vim.md) for the full mapping table.

## Normal mode

Normal mode is the default mode when you launch helix. You can return to it from other modes by pressing the `Escape` key.

### Movement

> NOTE: Unlike Vim, `f`, `F`, `t` and `T` are not confined to the current line.

> Hereafter, `<n>` represents an integer by typing a sequence of digits.

| Key                   | Description                                        | Command                     |
| -----                 | -----------                                        | -------                     |
| `h`, `Left`           | Move left                                          | `move_char_left`            |
| `j`, `Down`           | Move down                                          | `move_visual_line_down`     |
| `k`, `Up`             | Move up                                            | `move_visual_line_up`       |
| `l`, `Right`          | Move right                                         | `move_char_right`           |
| `w`                   | Move next word start                               | `move_next_word_start`      |
| `b`                   | Move previous word start                           | `move_prev_word_start`      |
| `e`                   | Move next word end                                 | `move_next_word_end`        |
| `W`                   | Move next WORD start                               | `move_next_long_word_start` |
| `B`                   | Move previous WORD start                           | `move_prev_long_word_start` |
| `E`                   | Move next WORD end                                 | `move_next_long_word_end`   |
| `ge`                  | Move previous word end                             | `move_prev_word_end`        |
| `gE`                  | Move previous WORD end                             | `move_prev_long_word_end`   |
| `t`                   | Find till next char                                | `find_till_char`            |
| `f`                   | Find next char                                     | `find_next_char`            |
| `T`                   | Find till previous char                            | `till_prev_char`            |
| `F`                   | Find previous char                                 | `find_prev_char`            |
| `;`                   | Repeat last motion (`f`, `t`, `m`, `[` or `]`)     | `repeat_last_motion`        |
| `Alt-.`               | Repeat last motion (Helix alias)                   | `repeat_last_motion`        |
| `0`                   | Move to the start of the line                      | `goto_line_start`           |
| `^`                   | Move to first non-blank character of the line      | `goto_first_nonwhitespace`  |
| `$`                   | Move to the end of the line                        | `goto_line_end`             |
| `Home`                | Move to the start of the line                      | `goto_line_start`           |
| `End`                 | Move to the end of the line                        | `goto_line_end`             |
| `G`                   | Go to the last line                                | `goto_last_line`            |
| `<n>gg`, `gg`         | Go to line `<n>` or the start of the file          | `goto_file_start`           |
| `H`                   | Go to the top of the screen                        | `goto_window_top`           |
| `M`                   | Go to the middle of the screen                     | `goto_window_center`        |
| `L`                   | Go to the bottom of the screen                     | `goto_window_bottom`        |
| `Ctrl-b`, `PageUp`    | Move page up                                       | `page_up`                   |
| `Ctrl-f`, `PageDown`  | Move page down                                     | `page_down`                 |
| `Ctrl-u`              | Move cursor and page half page up                  | `page_cursor_half_up`       |
| `Ctrl-d`              | Move cursor and page half page down                | `page_cursor_half_down`     |
| `Ctrl-i`              | Jump forward on the jumplist                       | `jump_forward`              |
| `Ctrl-o`              | Jump backward on the jumplist                      | `jump_backward`             |
| `Ctrl-s`              | Save the current selection to the jumplist         | `save_selection`            |

### Changes

| Key         | Description                                                          | Command                   |
| -----       | -----------                                                          | -------                   |
| `r`         | Replace characters with a typed character (supports count)           | `vim_replace_char`        |
| `R`         | Replace with yanked text                                             | `replace_with_yanked`     |
| `K`         | Show documentation for item under cursor (**LSP**)                   | `hover`                   |
| `~`         | Switch case of the character under cursor (supports count)           | `vim_toggle_case_char`    |
| `g~`, `gu`, `gU` | Case operators — wait for a motion/text object (`g~~`, `guu`, `gUU`, `gUiw`) | `vim_swap_case` / `vim_lower` / `vim_upper` |
| `` ` ``     | Set the selected text to lower case                                  | `switch_to_lowercase`     |
| `` Alt-` `` | Set the selected text to upper case                                  | `switch_to_uppercase`     |
| `i`         | Insert before selection                                              | `insert_mode`             |
| `a`         | Insert after selection (append)                                      | `append_mode`             |
| `I`         | Insert at the start of the line                                      | `insert_at_line_start`    |
| `A`         | Insert at the end of the line                                        | `insert_at_line_end`      |
| `o`         | Open new line below selection                                        | `open_below`              |
| `O`         | Open new line above selection                                        | `open_above`              |
| `.`         | Repeat the last change (Vim operator or insert)                      | N/A                       |
| `u`         | Undo change                                                          | `undo`                    |
| `U`         | Redo change                                                          | `redo`                    |
| `Alt-u`     | Move backward in history                                             | `earlier`                 |
| `Alt-U`     | Move forward in history                                              | `later`                   |
| `y`         | Yank operator — waits for a motion/text object (e.g. `yiw`, `yy`, `y$`) | `vim_yank`            |
| `Alt-y`     | Yank selection directly (Helix multi-cursor)                         | `yank`                    |
| `p`         | Paste after selection                                                | `paste_after`             |
| `P`         | Paste before selection                                               | `paste_before`            |
| `"` `<reg>` | Select a register to yank to or paste from                           | `select_register`         |
| `>`         | Indent operator — waits for a motion/text object (`>>`, `>j`, `>ip`) | `vim_indent`              |
| `<`         | Unindent operator — waits for a motion/text object (`<<`, `<j`)     | `vim_unindent`            |
| `=`         | Format selection (**LSP**)                                           | `format_selections`       |
| `d`         | Delete operator — waits for a motion/text object (`dd`, `dw`, `diw`) | `vim_delete`              |
| `c`         | Change operator — waits for a motion/text object (`cc`, `cw`, `ciw`) | `vim_change`              |
| `s`         | Substitute characters under cursor and enter insert mode             | `vim_substitute_char`     |
| `S`         | Change the current line                                              | `vim_change_line`         |
| `x`         | Delete character under cursor (supports count)                       | `vim_delete_char`         |
| `X`         | Delete character before cursor (supports count)                      | `vim_delete_char_before`  |
| `D`         | Delete to the end of the line                                        | `vim_delete_to_eol`       |
| `C`         | Change to the end of the line                                        | `vim_change_to_eol`       |
| `Y`         | Yank the current line                                                | `vim_yank_line`           |
| `Alt-d`     | Delete selection directly, without yanking                           | `delete_selection_noyank` |
| `Alt-c`     | Change selection directly, without yanking                           | `change_selection_noyank` |
| `Ctrl-a`    | Increment object (number) under cursor                               | `increment`               |
| `Ctrl-x`    | Decrement object (number) under cursor                               | `decrement`               |
| `Ctrl-r`    | Redo change (Vim redo; `U` is kept as an alias)                      | `redo`                    |
| `U`         | Redo change (Helix alias)                                            | `redo`                    |
| `q`         | Start/stop macro recording to the selected register                  | `record_macro`            |
| `@`         | Play back a recorded macro from the selected register                | `replay_macro`            |
| `Q`         | Play back a recorded macro (alias)                                   | `replay_macro`            |
| `Ctrl-z`    | Suspend Helix and return to the shell (resume with `fg`)             | `suspend`                 |

#### Vim operators (operator-pending)

`d`, `c`, `y`, `>`, `<`, `g~`, `gu` and `gU` enter Vim operator-pending mode
and wait for a motion or text object. Supported motions include word/WORD
motions (`w`, `W`, `e`, `E`, `b`, `B`, `ge`, `gE`), line/column motions
(`j`, `k`, `0`, `^`, `$`, `|`, `G`, `gg`, `H`, `M`, `L`), character search
(`f`, `F`, `t`, `T`), matching bracket (`%`), and doubled keys for the
current line (`dd`, `cc`, `yy`, `>>`, `<<`, `gUU`, `guu`, `g~~`). Counts work
in Vim style (`2dd`, `d2j`, `3x`, `2cc`, `d2w`), and `.` repeats the last
Vim change including inserted text (for example `ciwX<esc>` then `.`).

Text objects accept Vim aliases and Helix tree-sitter objects:
`iw`/`aw`/`iW`/`aW`, `ip`/`ap`, pairs such as `i(`, `a(`, `i"`, `a"`,
`i{`, `a{`, `i[`, `a[`, `i<`, `a<`, `it`/`at` (tag), and tree-sitter
objects `if`/`af` (function), `ic`/`ac` (comment), `ia`/`aa` (parameter),
`iT`/`aT` (test), `ie`/`ae` (entry), etc. For example: `ciw`, `diw`, `caw`,
`ci(`, `ci"`, `yaw`, `dip`.

#### Shell

| Key     | Description                                                                      | Command               |
| ------  | -----------                                                                      | -------               |
| <code>&#124;</code>     | Go to column (Vim bar; shell pipe moved to `Alt-Space-&#124;`)     | `goto_column`         |
| <code>Alt-Space-&#124;</code> | Pipe each selection through shell command, replacing with output      | `shell_pipe`          |
| <code>Alt-&#124;</code> | Pipe each selection into shell command, ignoring output                          | `shell_pipe_to`       |
| `!`     | Run shell command, inserting output before each selection                        | `shell_insert_output` |
| `Alt-!` | Run shell command, appending output after each selection                         | `shell_append_output` |
| `Alt-$` | Pipe each selection into shell command, keep selections where command returned 0 | `shell_keep_pipe`     |


### Selection manipulation

| Key                      | Description                                                       | Command                              |
| -----                    | -----------                                                       | -------                              |
| `Alt-s`                  | Select all regex matches inside selections (Helix multi-cursor)   | `select_regex`                       |
| `Alt-S`                  | Split selection into sub selections on regex matches              | `split_selection`                    |
| `Alt-N`                  | Split selection on newlines (Helix multi-cursor)                  | `split_selection_on_newline`         |
| `Alt-minus`              | Merge selections                                                  | `merge_selections`                   |
| `Alt-_`                  | Merge consecutive selections                                      | `merge_consecutive_selections`       |
| `&`                      | Align selection in columns                                        | `align_selections`                   |
| `_`                      | Trim whitespace from the selection                                | `trim_selections`                    |
| `Alt-;`                  | Collapse selection onto a single cursor                           | `collapse_selection`                 |
| `Alt-'`                  | Flip selection cursor and anchor                                  | `flip_selections`                    |
| `Alt-:`                  | Ensures the selection is in forward direction                     | `ensure_selections_forward`          |
| `,`                      | Keep only the primary selection                                   | `keep_primary_selection`             |
| `Alt-,`                  | Remove the primary selection                                      | `remove_primary_selection`           |
| `Alt-j`                  | Copy selection onto the next line (Add cursor below)              | `copy_selection_on_next_line`        |
| `Alt-C`                  | Copy selection onto the previous line (Add cursor above)          | `copy_selection_on_prev_line`        |
| `(`                      | Rotate main selection backward                                    | `rotate_selections_backward`         |
| `)`                      | Rotate main selection forward                                     | `rotate_selections_forward`          |
| `Alt-(`                  | Rotate selection contents backward                                | `rotate_selection_contents_backward` |
| `Alt-)`                  | Rotate selection contents forward                                 | `rotate_selection_contents_forward`  |
| `Alt-%`                  | Select entire file (Vim `%` is matching bracket)                  | `select_all`                         |
| `V`                      | Enter visual-line mode and select the current line                | `vim_visual_line`                    |
| `gv`                     | Reselect the last visual selection (Vim)                           | `vim_visual_last`                    |
| `Alt-X`                  | Extend selection to line bounds (line-wise selection)             | `extend_to_line_bounds`              |
| `Alt-x`                  | Shrink selection to line bounds (line-wise selection)             | `shrink_to_line_bounds`              |
| `J`                      | Join lines inside selection                                       | `join_selections`                    |
| `Alt-J`                  | Join lines inside selection and select the inserted space         | `join_selections_space`              |
| `Alt-k`                  | Keep selections matching the regex                                | `keep_selections`                    |
| `Alt-K`                  | Remove selections matching the regex                              | `remove_selections`                  |
| `Ctrl-c`                 | Comment/uncomment the selections                                  | `toggle_comments`                    |
| `gcc` (normal), `gc` (select) | Comment/uncomment the current line/selections (**Comment.nvim** style) | `toggle_comments` |
| `Alt-o`, `Alt-up`        | Expand selection to parent syntax node (**TS**)                   | `expand_selection`                   |
| `Alt-i`, `Alt-down`      | Shrink syntax tree object selection (**TS**)                      | `shrink_selection`                   |
| `Alt-p`, `Alt-left`      | Select previous sibling node in syntax tree (**TS**)              | `select_prev_sibling`                |
| `Alt-n`, `Alt-right`     | Select next sibling node in syntax tree (**TS**)                  | `select_next_sibling`                |
| `Alt-a`                  | Select all sibling nodes in syntax tree (**TS**)                  | `select_all_siblings`                |
| `Alt-I`, `Alt-Shift-down`| Select all children nodes in syntax tree (**TS**)                 | `select_all_children`                |
| `Alt-e`                  | Move to end of parent node in syntax tree (**TS**)                | `move_parent_node_end`               |
| `Alt-b`                  | Move to start of parent node in syntax tree (**TS**)              | `move_parent_node_start`             |

### Search

Search commands all operate on the `/` register by default. To use a different register, use `"<char>`.

| Key   | Description                                 | Command              |
| ----- | -----------                                 | -------              |
| `/`   | Search for regex pattern                    | `search`             |
| `?`   | Search for previous pattern                 | `rsearch`            |
| `n`   | Select next search match                    | `search_next`        |
| `N`   | Select previous search match                | `search_prev`        |
| `*`   | Search forward for the word nearest the cursor (whole keyword) and select its next occurrence; does not modify the `/` register | `vim_search_word_forward` |
| `#`   | Search backward for the word nearest the cursor | `vim_search_word_backward` |
| `Alt-*` | Use current selection as the search pattern | `search_selection` |

Matches of the active search pattern are highlighted in all visible views using
the visual selection style (`ui.selection`). Search is case-sensitive by default
(Vim-compatible); set `editor.search.smart-case = true` to use smart-case matching.
`<Esc>` in normal mode clears the search highlight. `n`/`N` repeat the active
search pattern (from `/` or `*`/`#`).

### Minor modes

These sub-modes are accessible from normal mode and typically switch back to normal mode after a command.

| Key      | Description                                        | Command        |
| -----    | -----------                                        | -------        |
| `v`      | Enter [select (extend) mode](#select--extend-mode) | `select_mode`  |
| `g`      | Enter [goto mode](#goto-mode)                      | N/A            |
| `m`      | Enter [match mode](#match-mode)                    | N/A            |
| `:`      | Enter command mode                                 | `command_mode` |
| `z`      | Enter [view mode](#view-mode)                      | N/A            |
| `Z`      | Enter sticky [view mode](#view-mode)               | N/A            |
| `Ctrl-w` | Enter [window mode](#window-mode)                  | N/A            |
| `Space`  | Enter [space mode](#space-mode)                    | N/A            |

These modes (except command mode) can be configured by
[remapping keys](https://docs.helix-editor.com/remapping.html#minor-modes).

#### View mode

Accessed by typing `z` in [normal mode](#normal-mode).

View mode is intended for scrolling and manipulating the view without changing
the selection. The "sticky" variant of this mode (accessed by typing `Z` in
normal mode) is persistent and can be exited using the escape key. This is
useful when you're simply looking over text and not actively editing it.


| Key                  | Description                                               | Command                 |
| -----                | -----------                                               | -------                 |
| `z`, `c`             | Vertically center the line                                | `align_view_center`     |
| `t`                  | Align the line to the top of the screen                   | `align_view_top`        |
| `b`                  | Align the line to the bottom of the screen                | `align_view_bottom`     |
| `m`                  | Align the line to the middle of the screen (horizontally) | `align_view_middle`     |
| `j`, `down`          | Scroll the view downwards                                 | `scroll_down`           |
| `k`, `up`            | Scroll the view upwards                                   | `scroll_up`             |
| `Ctrl-f`, `PageDown` | Move page down                                            | `page_down`             |
| `Ctrl-b`, `PageUp`   | Move page up                                              | `page_up`               |
| `Ctrl-u`             | Move cursor and page half page up                         | `page_cursor_half_up`   |
| `Ctrl-d`             | Move cursor and page half page down                       | `page_cursor_half_down` |

#### Goto mode

Accessed by typing `g` in [normal mode](#normal-mode).

Jumps to various locations.

| Key   | Description                                      | Command                    |
| ----- | -----------                                      | -------                    |
| `g`   | Go to the start of the file (`gg`)               | `goto_file_start`          |
| `G`   | Go to line number prompt (`gG`)                  | `goto_line`                |
| <code>&lt;n&gt;&#124;</code>  | Go to column number `<n>`      | `goto_column`              |
| `e`   | Move to the previous word end (`ge`, Vim)        | `move_prev_word_end`       |
| `E`   | Move to the previous WORD end (`gE`, Vim)        | `move_prev_long_word_end`  |
| `f`, `x` | Go to files/URLs in selections (`gf`/`gx`)    | `goto_file`                |
| `h`   | Enter select mode (`gh`, Vim)                    | `select_mode`              |
| `H`   | Select current line (`gH`, Vim visual-line)      | `extend_line`              |
| `l`   | Go to the end of the line                        | `goto_line_end`            |
| `s`   | Go to first non-whitespace character of the line | `goto_first_nonwhitespace` |
| `t`   | Go to the top of the screen                      | `goto_window_top`          |
| `b`   | Go to the bottom of the screen                   | `goto_window_bottom`       |
| `d`   | Go to definition (**LSP**)                       | `goto_definition`          |
| `D`   | Go to declaration (**LSP**)                      | `goto_declaration`         |
| `y`   | Go to type definition (**LSP**)                  | `goto_type_definition`     |
| `i`   | Go to implementation (**LSP**)                   | `goto_implementation`      |
| `O`   | Open document symbol picker (**LSP**/TS, Vim `gO`) | `lsp_or_syntax_symbol_picker` |
| `cc`  | Comment/uncomment current line (**Comment.nvim** `gcc`) | `toggle_comments`  |
| `u`   | Make selection lowercase (Vim `gu`)              | `switch_to_lowercase`      |
| `U`   | Make selection uppercase (Vim `gU`)              | `switch_to_uppercase`      |
| `~`   | Swap selection case (Vim `g~`)                   | `switch_case`              |
| `q`   | Format selection (**LSP**, Vim `gq`)             | `format_selections`        |
| `r`   | LSP / references submenu (Vim `gr*`)             | N/A                        |
| `rn`  | Rename symbol (**LSP**, Vim `grn`)                | `rename_symbol`            |
| `ra`  | Apply code action (**LSP**, Vim `gra`)            | `code_action`              |
| `rr`  | Go to references (**LSP**, Vim `grr`)             | `goto_reference`           |
| `rR`  | Select symbol references (**LSP**)                | `select_references_to_symbol_under_cursor` |
| `ri`, `rt`, `rd`, `rD`, `ry` | Go to implementation / type definition / definition / declaration (**LSP**) | `goto_implementation` / `goto_type_definition` / `goto_definition` / `goto_declaration` / `goto_type_definition` |
| `a`   | Go to the last accessed/alternate file           | `goto_last_accessed_file`  |
| `m`   | Go to the last modified/alternate file           | `goto_last_modified_file`  |
| `n`   | Go to next buffer                                | `goto_next_buffer`         |
| `p`   | Go to previous buffer                            | `goto_previous_buffer`     |
| `.`, `;` | Go to last modification in current file (Vim `g;`) | `goto_last_modification` |
| `j`   | Move down textual (instead of visual) line       | `move_line_down`           |
| `k`   | Move up textual (instead of visual) line         | `move_line_up`             |
| `w`   | Show labels at each word and select the word that belongs to the entered labels | `goto_word` |

#### Match mode

Accessed by typing `m` in [normal mode](#normal-mode).

Please refer to the relevant sections for detailed explanations about [surround](./surround.md) and [textobjects](./textobjects.md).

| Key              | Description                                     | Command                    |
| -----            | -----------                                     | -------                    |
| `m`              | Goto matching bracket (**TS**)                  | `match_brackets`           |
| `s` `<char>`     | Surround current selection with `<char>`        | `surround_add`             |
| `r` `<from><to>` | Replace surround character `<from>` with `<to>` | `surround_replace`         |
| `d` `<char>`     | Delete surround character `<char>`              | `surround_delete`          |
| `a` `<object>`   | Select around textobject                        | `select_textobject_around` |
| `i` `<object>`   | Select inside textobject                        | `select_textobject_inner`  |

> 💡 In Vim style, `v` followed by `a<object>` or `i<object>` (for example
> `vaf` or `viw`) also selects around/inside the textobject, because select
> mode binds `a`/`i` to the same textobject commands.

TODO: Mappings for selecting syntax nodes (a superset of `[`).

#### Window mode

Accessed by typing `Ctrl-w` in [normal mode](#normal-mode).

This layer is similar to Vim keybindings as Kakoune does not support windows.

| Key                    | Description                                          | Command           |
| -----                  | -------------                                        | -------           |
| `w`, `Ctrl-w`          | Switch to next window                                | `rotate_view`     |
| `v`, `Ctrl-v`          | Vertical right split                                 | `vsplit`          |
| `s`, `Ctrl-s`          | Horizontal bottom split                              | `hsplit`          |
| `t`, `Ctrl-t`          | Transpose the two adjacent splits                    | `transpose_view`  |
| `f`                    | Go to files/URLs in selections in horizontal splits  | `goto_file_hsplit`|
| `F`                    | Go to files/URLs in selections in vertical splits    | `goto_file_vsplit`|
| `h`, `Ctrl-h`, `Left`  | Move to left split                                   | `jump_view_left`  |
| `j`, `Ctrl-j`, `Down`  | Move to split below                                  | `jump_view_down`  |
| `k`, `Ctrl-k`, `Up`    | Move to split above                                  | `jump_view_up`    |
| `l`, `Ctrl-l`, `Right` | Move to right split                                  | `jump_view_right` |
| `q`, `Ctrl-q`          | Close current window                                 | `wclose`          |
| `o`, `Ctrl-o`          | Only keep the current window, closing all the others | `wonly`           |
| `H`                    | Swap window to the left                              | `swap_view_left`  |
| `J`                    | Swap window downwards                                | `swap_view_down`  |
| `K`                    | Swap window upwards                                  | `swap_view_up`    |
| `L`                    | Swap window to the right                             | `swap_view_right` |
| `ns`, `nCtrl-s`        | New horizontal split with a scratch buffer           | `hsplit_new`      |
| `nv`, `nCtrl-v`        | New vertical split with a scratch buffer             | `vsplit_new`      |

#### Space mode

Accessed by typing `Space` in [normal mode](#normal-mode).

This layer is a kludge of mappings, mostly pickers.

| Key     | Description                                                             | Command                                    |
| -----   | -----------                                                             | -------                                    |
| `f`     | Open file picker at LSP workspace root                                  | `file_picker`                              |
| `F`     | Open file picker at current working directory                           | `file_picker_in_current_directory`         |
| `e`     | Open file explorer at workspace root                                     | `file_explorer`                            |
| `.`     | Open file explorer at current buffer's directory                        | `file_explorer_in_current_buffer_directory`|
| `b`     | Open buffer picker                                                      | `buffer_picker`                            |
| `j`     | Open jumplist picker                                                    | `jumplist_picker`                          |
| `g`     | Open changed file picker                                                | `changed_file_picker`                      |
| `G`     | Debug (experimental)                                                    | N/A                                        |
| `k`     | Show documentation for item under cursor in a [popup](#popup) (**LSP**) | `hover`                                    |
| `s`     | Open document symbol picker (**LSP** or **TS**)                         | `lsp_or_syntax_symbol_picker`              |
| `S`     | Open workspace symbol picker (**LSP** or **TS**)                        | `lsp_or_syntax_workspace_symbol_picker`    |
| `d`     | Open document diagnostics picker (**LSP**)                              | `diagnostics_picker`                       |
| `D`     | Open workspace diagnostics picker (**LSP**)                             | `workspace_diagnostics_picker`             |
| `r`     | Rename symbol (**LSP**)                                                 | `rename_symbol`                            |
| `a`     | Apply code action (**LSP**)                                             | `code_action`                              |
| `h`     | Select symbol references (**LSP**)                                      | `select_references_to_symbol_under_cursor` |
| `'`     | Open last fuzzy picker                                                  | `last_picker`                              |
| `w`     | Enter [window mode](#window-mode)                                       | N/A                                        |
| `c`     | Comment/uncomment selections                                            | `toggle_comments`                          |
| `C`     | Block comment/uncomment selections                                      | `toggle_block_comments`                    |
| `Alt-c` | Line comment/uncomment selections                                       | `toggle_line_comments`                     |
| `p`     | Paste system clipboard after selections                                 | `paste_clipboard_after`                    |
| `P`     | Paste system clipboard before selections                                | `paste_clipboard_before`                   |
| `y`     | Yank selections to clipboard                                            | `yank_to_clipboard`                        |
| `Y`     | Yank main selection to clipboard                                        | `yank_main_selection_to_clipboard`         |
| `R`     | Replace selections by clipboard contents                                | `replace_selections_with_clipboard`        |
| `/`     | Global search in workspace folder                                       | `global_search`                            |
| `?`     | Open command palette                                                    | `command_palette`                          |
| `\|`    | Pipe each selection through shell command                               | `shell_pipe`                               |

> 💡 The Space menu keeps the Helix-specific helpers as convenient aliases.
> The Vim/Neovim-compatible bindings are the primary ones: `grn` rename,
> `gra` code action, `grr` references, `gO` document symbols, `K` hover,
> `gcc`/`gc` comments, and `[d`/`]d` diagnostics. See
> [Migrating from Vim](./from-vim.md).

> 💡 Global search displays results in a fuzzy picker, use `Space + '` to bring it back up after opening a file.

##### Popup

Displays documentation for item under cursor. Remapping currently not supported.

| Key      | Description |
| ----     | ----------- |
| `Ctrl-u` | Scroll up   |
| `Ctrl-d` | Scroll down |

##### Completion Menu

Displays documentation for the selected completion item. Remapping currently not supported.

| Key                         | Description                      |
| ----                        | -----------                      |
| `Shift-Tab`, `Ctrl-p`, `Up` | Previous entry                   |
| `Tab`, `Ctrl-n`, `Down`     | Next entry                       |
| `Enter`                     | Close menu and accept completion |
| `Ctrl-c`                    | Close menu and reject completion |

Any other keypresses result in the completion being accepted.

##### Signature-help Popup

Displays the signature of the selected completion item. Remapping currently not supported.

| Key     | Description        |
| ----    | -----------        |
| `Alt-p` | Previous signature |
| `Alt-n` | Next signature     |

#### Unimpaired

These mappings are in the style of [vim-unimpaired](https://github.com/tpope/vim-unimpaired).

| Key      | Description                                  | Command                 |
| -----    | -----------                                  | -------                 |
| `]d`     | Go to next diagnostic (**LSP**)              | `goto_next_diag`        |
| `[d`     | Go to previous diagnostic (**LSP**)          | `goto_prev_diag`        |
| `]D`     | Go to last diagnostic in document (**LSP**)  | `goto_last_diag`        |
| `[D`     | Go to first diagnostic in document (**LSP**) | `goto_first_diag`       |
| `]f`     | Go to next function (**TS**)                 | `goto_next_function`    |
| `[f`     | Go to previous function (**TS**)             | `goto_prev_function`    |
| `]t`     | Go to next type definition (**TS**)          | `goto_next_class`       |
| `[t`     | Go to previous type definition (**TS**)      | `goto_prev_class`       |
| `]a`     | Go to next argument/parameter (**TS**)       | `goto_next_parameter`   |
| `[a`     | Go to previous argument/parameter (**TS**)   | `goto_prev_parameter`   |
| `]c`     | Go to next comment (**TS**)                  | `goto_next_comment`     |
| `[c`     | Go to previous comment (**TS**)              | `goto_prev_comment`     |
| `]e`     | Go to next entry (**TS**)                    | `goto_next_entry`       |
| `[e`     | Go to previous entry (**TS**)                | `goto_prev_entry`       |
| `]T`     | Go to next test (**TS**)                     | `goto_next_test`        |
| `[T`     | Go to previous test (**TS**)                 | `goto_prev_test`        |
| `]p`     | Go to next paragraph                         | `goto_next_paragraph`   |
| `[p`     | Go to previous paragraph                     | `goto_prev_paragraph`   |
| `]g`     | Go to next change                            | `goto_next_change`      |
| `[g`     | Go to previous change                        | `goto_prev_change`      |
| `]G`     | Go to last change                            | `goto_last_change`      |
| `[G`     | Go to first change                           | `goto_first_change`     |
| `[x`     | Go to next (X)HTML element                   | `goto_next_xml_element` |
| `]x`     | Go to previous (X)HTML element               | `goto_prev_xml_element` |
| `]Space` | Add newline below                            | `add_newline_below`     |
| `[Space` | Add newline above                            | `add_newline_above`     |

## Insert mode

Accessed by typing `i` in [normal mode](#normal-mode).

Insert mode bindings are minimal by default. Helix is designed to
be a modal editor, and this is reflected in the user experience and internal
mechanics. Changes to the text are only saved for undos when
escaping from insert mode to normal mode.

> 💡 New users are strongly encouraged to learn the modal editing paradigm
> to get the smoothest experience.

| Key                                         | Description                 | Command                  |
| -----                                       | -----------                 | -------                  |
| `Escape`, `Ctrl-c`                          | Switch to normal mode       | `normal_mode`            |
| `Ctrl-s`                                    | Commit undo checkpoint      | `commit_undo_checkpoint` |
| `Ctrl-x`                                    | Autocomplete                | `completion`             |
| `Ctrl-r`                                    | Insert a register content   | `insert_register`        |
| `Ctrl-w`, `Alt-Backspace`                   | Delete previous word        | `delete_word_backward`   |
| `Alt-d`, `Alt-Delete`                       | Delete next word            | `delete_word_forward`    |
| `Ctrl-u`                                    | Delete to start of line     | `kill_to_line_start`     |
| `Ctrl-k`                                    | Delete to end of line       | `kill_to_line_end`       |
| `Ctrl-h`, `Backspace`, `Shift-Backspace`    | Delete previous char        | `delete_char_backward`   |
| `Ctrl-d`, `Delete`                          | Delete next char            | `delete_char_forward`    |
| `Ctrl-j`, `Enter`                           | Insert new line             | `insert_newline`         |
| `Tab`                                       | [Smart tab] (configurable)  | `smart_tab`              |
| `Shift-Tab`                                 | Insert tab                  | `insert_tab`             |

[Smart tab]: ./editor.md#editorsmart-tab-section

These keys are not recommended, but are included for new users less familiar
with modal editors.

| Key                                         | Description                 | Command                  |
| -----                                       | -----------                 | -------                  |
| `Up`                                        | Move to previous line       | `move_line_up`           |
| `Down`                                      | Move to next line           | `move_line_down`         |
| `Left`                                      | Backward a char             | `move_char_left`         |
| `Right`                                     | Forward a char              | `move_char_right`        |
| `PageUp`                                    | Move one page up            | `page_up`                |
| `PageDown`                                  | Move one page down          | `page_down`              |
| `Home`                                      | Move to line start          | `goto_line_start`        |
| `End`                                       | Move to line end            | `goto_line_end_newline`  |

As you become more comfortable with modal editing, you may want to disable some
insert mode bindings. You can do this by editing your `config.toml` file.

```toml
[keys.insert]
up = "no_op"
down = "no_op"
left = "no_op"
right = "no_op"
pageup = "no_op"
pagedown = "no_op"
home = "no_op"
end = "no_op"
```

## Select / extend mode

Accessed by typing `v` in [normal mode](#normal-mode).

Select mode echoes Normal mode, but changes any movements to extend
selections rather than replace them. Goto motions are also changed to
extend, so that `v$` extends the selection to the end of the line and
`v0` extends to the start of the line.

Select mode also provides Vim visual-mode operations: `d`/`D`/`x`/`X`
delete the selection, `c`/`C`/`s` change it, `y` yanks it, `p`/`P` replace
it with the selected register, `>`/`<` indent/unindent, `u`/`U`/`~` change
case, `o` flips the selection anchor, and `r` replaces selected characters.
`V` enters visual-line mode (and `V` again leaves it), and `gv` restores the
last visual selection and re-enters select mode.

For Vim-style text objects, select mode binds `a<object>` and `i<object>`
(for example `vif`, `vaf`, `viw`, and Vim aliases such as `vib`, `viB`,
`vit`). The same text objects work with Vim
operators in normal mode (`diw`, `ciw`, `daw`, `ci(`, `ci"`, `yip`, ...).
`gc` in select mode comments the selected lines, and `gcc` in normal mode
comments the current line.

Search is also affected. By default, `n` and `N` will remove the current
selection and select the next instance of the search term. Toggling this
mode before pressing `n` or `N` makes it possible to keep the current
selection. Toggling it on and off during your iterative searching allows
you to selectively add search terms to your selections.

## Picker

Keys to use within picker. Remapping currently not supported.
See the documentation page on [pickers](./pickers.md) for more info.
[Prompt](#prompt) keybinds also work in pickers, except where they conflict with picker keybinds.

| Key                          | Description                                                |
| -----                        | -------------                                              |
| `Shift-Tab`, `Up`, `Ctrl-p`  | Previous entry                                             |
| `Tab`, `Down`, `Ctrl-n`      | Next entry                                                 |
| `PageUp`, `Ctrl-u`           | Page up                                                    |
| `PageDown`, `Ctrl-d`         | Page down                                                  |
| `Home`                       | Go to first entry                                          |
| `End`                        | Go to last entry                                           |
| `Enter`                      | Open selected                                              |
| `Alt-Enter`                  | Open selected in the background without closing the picker |
| `Ctrl-s`                     | Open horizontally                                          |
| `Ctrl-v`                     | Open vertically                                            |
| `Ctrl-t`                     | Toggle preview                                             |
| `Escape`, `Ctrl-c`           | Close picker                                               |

## Prompt

Keys to use within prompt, Remapping currently not supported.

| Key                                         | Description                                                             |
| -----                                       | -------------                                                           |
| `Escape`, `Ctrl-c`                          | Close prompt                                                            |
| `Alt-b`, `Ctrl-Left`                        | Backward a word                                                         |
| `Ctrl-b`                                    | Backward a char (or move completion selection left when completions are shown) |
| `Alt-f`, `Ctrl-Right`                       | Forward a word                                                          |
| `Ctrl-f`                                    | Forward a char (or move completion selection right when completions are shown) |
| `Ctrl-e`, `End`                             | Move prompt end                                                         |
| `Ctrl-a`, `Home`                            | Move prompt start                                                       |
| `Ctrl-w`, `Alt-Backspace`, `Ctrl-Backspace` | Delete previous word                                                    |
| `Alt-d`, `Alt-Delete`, `Ctrl-Delete`        | Delete next word                                                        |
| `Ctrl-u`                                    | Delete to start of line                                                 |
| `Ctrl-k`                                    | Delete to end of line                                                   |
| `Backspace`, `Ctrl-h`, `Shift-Backspace`    | Delete previous char                                                    |
| `Delete`, `Ctrl-d`                          | Delete next char                                                        |
| `Ctrl-s`                                    | Insert a word under doc cursor, may be changed to Ctrl-r Ctrl-w later   |
| `Ctrl-p`                                    | Select previous history                                                 |
| `Ctrl-n`                                    | Select next history                                                     |
| `Up`                                        | Move completion selection up when completions are shown (otherwise previous history) |
| `Down`                                      | Move completion selection down when completions are shown (otherwise next history) |
| `Left`                                      | Move completion selection to the previous column when completions are shown (otherwise backward a char) |
| `Right`                                     | Move completion selection to the next column when completions are shown (otherwise forward a char) |
| `Ctrl-r`                                    | Insert the content of the register selected by following input char     |
| `Tab`                                       | Select next completion item                                             |
| `BackTab`                                   | Select previous completion item                                         |
| `Enter`                                     | Open selected                                                           |

When the completion box is visible, the arrow keys also move the highlighted
completion spatially (`Up`/`Down` through the column-major list, `Left`/`Right`
between grid columns), while `Tab`/`Shift-Tab` cycle sequentially.
