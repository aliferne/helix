use super::*;

use helix_term::{
    commands::MappableCommand,
    keymap::{default as default_keymap, KeyTrie},
};
use helix_view::input::parse_macro;

/// Run `keys` on `input` (using the regular Helix test selection markers) and assert the
/// resulting buffer text. This focuses on edits/motions where the exact final selection is
/// less interesting than the document contents.
fn with_marker(input: &str) -> String {
    if input.contains("#[") {
        input.to_string()
    } else {
        format!("#[|]#{input}")
    }
}

async fn assert_text(input: &str, keys: &str, expected: &str) -> anyhow::Result<()> {
    let expected = LineFeedHandling::Native.apply(expected);
    let input = with_marker(input);
    let mut app = AppBuilder::new().with_input_text(input).build()?;
    test_key_sequence(
        &mut app,
        Some(keys),
        Some(&|app| {
            let text = helix_view::doc!(app.editor).text().to_string();
            assert_eq!(text, expected);
        }),
        false,
    )
    .await
}

fn assert_binding(keymap: &KeyTrie, keys: &str, expected: &str) {
    let keys = parse_macro(keys).unwrap();
    let trie = keymap
        .search(&keys)
        .unwrap_or_else(|| panic!("no binding found for {keys:?} (expected {expected})"));
    let cmd = match trie {
        KeyTrie::MappableCommand(cmd) => cmd,
        KeyTrie::Sequence(_) => panic!("{keys:?} is a command sequence, expected {expected}"),
        KeyTrie::Node(node) => panic!("{keys:?} is a prefix node ({node:?}), expected {expected}"),
    };
    assert_eq!(cmd.name(), expected, "unexpected command for {keys:?}");
}

#[test]
fn vim_default_keymap_bindings() {
    let keymaps = default_keymap();
    let normal = keymaps.get(&helix_view::document::Mode::Normal).unwrap();
    let select = keymaps.get(&helix_view::document::Mode::Select).unwrap();

    // Vim/Neovim flavoured LSP bindings.
    for (keys, expected) in [
        ("grn", "rename_symbol"),
        ("gra", "code_action"),
        ("grr", "goto_reference"),
        ("grR", "select_references_to_symbol_under_cursor"),
        ("gri", "goto_implementation"),
        ("grt", "goto_type_definition"),
        ("grd", "goto_definition"),
        ("grD", "goto_declaration"),
        ("gry", "goto_type_definition"),
        ("gd", "goto_definition"),
        ("gD", "goto_declaration"),
        ("gy", "goto_type_definition"),
        ("gi", "goto_implementation"),
        ("gO", "lsp_or_syntax_symbol_picker"),
        ("K", "hover"),
    ] {
        assert_binding(normal, keys, expected);
    }

    // Basic motions.
    for (keys, expected) in [
        ("0", "goto_line_start"),
        ("^", "goto_first_nonwhitespace"),
        ("$", "goto_line_end"),
        ("G", "goto_last_line"),
        ("gg", "goto_file_start"),
        ("gG", "goto_line"),
        ("ge", "vim_move_word_prev_end"),
        ("gE", "vim_move_word_prev_long_end"),
        ("H", "goto_window_top"),
        ("M", "goto_window_center"),
        ("L", "goto_window_bottom"),
        ("%", "match_brackets"),
        ("|", "goto_column"),
        ("g|", "goto_column"),
        ("<C-r>", "redo"),
        ("q", "vim_record_macro"),
        ("@", "vim_replay_macro"),
        ("<C-n>", "vim_add_cursor_next"),
        ("<C-p>", "vim_add_cursor_prev"),
        ("<C-v>", "vim_visual_block"),
        ("v", "vim_visual_char"),
        ("*", "vim_search_word_forward"),
        ("#", "vim_search_word_backward"),
    ] {
        assert_binding(normal, keys, expected);
    }

    // Vim operators and editing commands.
    for (keys, expected) in [
        ("d", "vim_delete"),
        ("c", "vim_change"),
        ("y", "vim_yank"),
        ("g~", "vim_swap_case"),
        ("gu", "vim_lower"),
        ("gU", "vim_upper"),
        ("<gt>", "vim_indent"),
        ("<lt>", "vim_unindent"),
        ("gv", "vim_visual_last"),
        ("x", "vim_delete_char"),
        ("X", "vim_delete_char_before"),
        ("D", "vim_delete_to_eol"),
        ("C", "vim_change_to_eol"),
        ("S", "vim_change_line"),
        ("Y", "vim_yank_line"),
        ("s", "vim_substitute_char"),
        ("r", "vim_replace_char"),
        ("~", "vim_toggle_case_char"),
        ("V", "vim_visual_line"),
        ("gcc", "toggle_comments"),
    ] {
        assert_binding(normal, keys, expected);
    }

    // Select/visual mode operators and text objects.
    for (keys, expected) in [
        ("d", "delete_selection"),
        ("D", "delete_selection"),
        ("x", "delete_selection"),
        ("X", "delete_selection"),
        ("c", "change_selection"),
        ("C", "change_selection"),
        ("s", "change_selection"),
        ("y", "yank"),
        ("p", "vim_visual_paste"),
        ("P", "vim_visual_paste"),
        ("<gt>", "indent"),
        ("<lt>", "unindent"),
        ("u", "switch_to_lowercase"),
        ("U", "switch_to_uppercase"),
        ("~", "switch_case"),
        ("o", "flip_selections"),
        ("r", "replace"),
        ("V", "vim_visual_line"),
        ("v", "vim_visual_char"),
        ("<C-v>", "vim_visual_block"),
        ("<C-n>", "vim_add_cursor_next"),
        ("<C-p>", "vim_add_cursor_prev"),
        ("<C-x>", "vim_skip_cursor"),
        ("<C-c>", "vim_cancel"),
        ("I", "vim_visual_block_insert"),
        ("A", "vim_visual_block_append"),
        ("gv", "vim_visual_last"),
        ("a", "vim_select_textobject_around"),
        ("i", "vim_select_textobject_inner"),
        ("gc", "toggle_comments"),
    ] {
        assert_binding(select, keys, expected);
    }

    // The LSP reference override on `gra` must not disturb `r` being a plain key node.
    assert!(matches!(
        normal.search(&parse_macro("r").unwrap()),
        Some(KeyTrie::MappableCommand(MappableCommand::Static { .. }))
    ));
}

#[tokio::test(flavor = "multi_thread")]
async fn vim_word_operators() -> anyhow::Result<()> {
    // ciw (and the cw special-case which does not eat trailing whitespace).
    assert_text("foo #[b|]#ar baz\n", "ciwqux<esc>", "foo qux baz\n").await?;
    assert_text("foo #[b|]#ar baz\n", "cwqux<esc>", "foo qux baz\n").await?;
    assert_text("foo #[b|]#ar baz\n", "diw", "foo  baz\n").await?;
    assert_text("foo #[b|]#ar baz\n", "daw", "foo baz\n").await?;

    // Word motions with counts (both before and after the operator).
    assert_text("one two three four\n", "d2w", "three four\n").await?;
    assert_text("one two three four\n", "2dw", "three four\n").await?;
    assert_text("one #[t|]#wo three\n", "dw", "one three\n").await?;
    // `dw` on the last word of a line must not join the next line.
    assert_text("one #[t|]#wo\nnext\n", "dw", "one \nnext\n").await?;
    assert_text("foo bar #[b|]#az\n", "db", "foo baz\n").await?;
    assert_text("foo #[b|]#ar baz\n", "de", "foo  baz\n").await?;
    assert_text("foo #[b|]#ar baz\n", "dW", "foo baz\n").await?;

    // Esc / unknown motion cancel an operator without modifying the buffer.
    assert_text("one two\n", "d<esc>", "one two\n").await?;
    assert_text("one two\n", "dZ", "one two\n").await?;

    // Find-char motions.
    assert_text("abcxdef\n", "dfx", "def\n").await?;
    assert_text("abcxdef\n", "dtx", "xdef\n").await?;
    assert_text("abx#[d|]#ef\n", "dFx", "abef\n").await?;
    assert_text("abx#[d|]#ef\n", "dTx", "abxef\n").await?;
    assert_text("abcxdef\n", "dfz", "abcxdef\n").await?;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn vim_line_operators_and_counts() -> anyhow::Result<()> {
    assert_text("one\n#[t|]#wo\nthree\n", "dd", "one\nthree\n").await?;
    assert_text("one\ntwo\nthree\n", "2dd", "three\n").await?;
    assert_text("one\n#[t|]#wo\nthree\n", "dj", "one\n").await?;
    assert_text("one\ntwo\n#[t|]#hree\n", "dk", "one\n").await?;
    assert_text("one\ntwo\n#[t|]#hree\nfour\n", "dG", "one\ntwo\n").await?;
    assert_text("one\ntwo\n#[t|]#hree\nfour\n", "dgg", "four\n").await?;

    // Linewise text-object motions.
    assert_text("one\n#[t|]#wo\nthree\n", "d_", "one\nthree\n").await?;
    assert_text("one\ntwo\nthree\n", "2d_", "three\n").await?;

    // D / C / S / Y.
    assert_text("foo #[b|]#ar\nnext\n", "D", "foo \nnext\n").await?;
    assert_text("foo #[b|]#ar\nnext\n", "Cqux<esc>", "foo qux\nnext\n").await?;
    assert_text("one\n  #[t|]#wo\nthree\n", "Squx<esc>", "one\nqux\nthree\n").await?;
    assert_text(
        "one\n  #[t|]#wo\nthree\n",
        "ccqux<esc>",
        "one\nqux\nthree\n",
    )
    .await?;
    assert_text("one\n#[t|]#wo\nthree\n", "yyjP", "one\ntwo\ntwo\nthree\n").await?;

    // Count-aware substitutions.
    assert_text("ab#[c|]#d\n", "x", "abd\n").await?;
    assert_text("abcd\n", "3x", "d\n").await?;
    assert_text("ab#[c|]#d\n", "X", "acd\n").await?;
    assert_text("a#[b|]#cd\n", "sX<esc>", "aXcd\n").await?;
    assert_text("a#[b|]#cd\n", "2sX<esc>", "aXd\n").await?;
    assert_text("#[a|]#bcd\n", "rX", "Xbcd\n").await?;
    assert_text("abcdef\n", "3rX", "XXXdef\n").await?;
    assert_text("a#[b|]#c\n", "~", "aBc\n").await?;

    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn vim_text_objects() -> anyhow::Result<()> {
    assert_text("foo(#[b|]#ar) baz\n", "ci(X<esc>", "foo(X) baz\n").await?;
    assert_text("foo(#[b|]#ar) baz\n", "di(", "foo() baz\n").await?;
    assert_text("foo(#[b|]#ar) baz\n", "da(", "foo baz\n").await?;

    assert_text(
        "let s = \"h#[e|]#llo\";\n",
        "ci\"X<esc>",
        "let s = \"X\";\n",
    )
    .await?;
    assert_text("let s = \"h#[e|]#llo\";\n", "da\"", "let s = ;\n").await?;
    assert_text("func(#[a|]#, b)\n", "ci(X<esc>", "func(X)\n").await?;
    assert_text("func(#[a|]#, b)\n", "da(", "func\n").await?;

    assert_text("foo[#[b|]#ar] baz\n", "di[", "foo[] baz\n").await?;
    assert_text("foo{#[b|]#ar} baz\n", "ci{X<esc>", "foo{X} baz\n").await?;
    assert_text("foo<#[b|]#ar> baz\n", "di<lt>", "foo<> baz\n").await?;
    assert_text("foo(#[b|]#ar) baz\n", "di[", "foo(bar) baz\n").await?;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn vim_case_operators() -> anyhow::Result<()> {
    assert_text("foo bar\n", "gUiw", "FOO bar\n").await?;
    assert_text("FOO bar\n", "guiw", "foo bar\n").await?;
    assert_text("Foo bar\n", "g~iw", "fOO bar\n").await?;
    assert_text("foo Bar\n", "gUU", "FOO BAR\n").await?;
    assert_text("FOO Bar\n", "guu", "foo bar\n").await?;
    assert_text("Foo Bar\n", "g~~", "fOO bAR\n").await?;
    assert_text("foo bar\n", "gU2w", "FOO BAR\n").await?;

    // Select mode case switches.
    assert_text("foo bar\n", "viwU", "FOO bar\n").await?;
    assert_text("FOO bar\n", "viwu", "foo bar\n").await?;
    assert_text("Foo bar\n", "viw~", "fOO bar\n").await?;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn vim_indent_and_match_bracket() -> anyhow::Result<()> {
    assert_text(
        "one\n#[t|]#wo\nthree\n",
        ":indent-style 2<ret><gt>j",
        "one\n  two\n  three\n",
    )
    .await?;
    assert_text(
        "one\n#[t|]#wo\nthree\n",
        ":indent-style 2<ret><gt><gt>",
        "one\n  two\nthree\n",
    )
    .await?;
    assert_text(
        "one\n  #[t|]#wo\n  three\n",
        ":indent-style 2<ret><lt>j",
        "one\ntwo\nthree\n",
    )
    .await?;
    assert_text(
        "one\n  #[t|]#wo\nthree\n",
        ":indent-style 2<ret><lt><lt>",
        "one\ntwo\nthree\n",
    )
    .await?;

    assert_text("foo#[(|]#bar) baz\n", "d%", "foo baz\n").await?;
    assert_text("foo#[(|]#bar) baz\n", "c%X<esc>", "fooX baz\n").await?;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn vim_visual_mode_operations() -> anyhow::Result<()> {
    // V selects the current line, j extends it linewise.
    assert_text("one\n#[t|]#wo\nthree\n", "Vd", "one\nthree\n").await?;
    assert_text("one\ntwo\nthree\n", "Vjd", "three\n").await?;
    assert_text(
        "one\n#[t|]#wo\nthree\n",
        ":indent-style 2<ret>V<gt>",
        "one\n  two\nthree\n",
    )
    .await?;

    // viw / vaw text objects.
    assert_text("foo #[b|]#ar baz\n", "viwd", "foo  baz\n").await?;
    assert_text("foo #[b|]#ar baz\n", "vawd", "foo baz\n").await?;
    assert_text("foo #[b|]#ar baz\n", "viwrX", "foo XXX baz\n").await?;

    // Visual paste replaces the selection with the unnamed register contents.
    assert_text(
        "foo #[b|]#ar\nbaz qux\n",
        "yiw:2<ret>viwp",
        "foo bar\nbar qux\n",
    )
    .await?;
    assert_text(
        "foo #[b|]#ar\nbaz qux\n",
        "yiw:2<ret>viwd",
        "foo bar\n qux\n",
    )
    .await?;

    // Visual case operators (Vim's `u`/`U`/`~` in visual mode).
    assert_text("foo bar\n", "viwU", "FOO bar\n").await?;
    assert_text("FOO bar\n", "viwu", "foo bar\n").await?;
    assert_text("Foo bar\n", "viw~", "fOO bar\n").await?;

    // Vim visual-line toggle (`V` in select mode leaves visual mode).
    assert_text("foo\nbar\n", "V<esc>", "foo\nbar\n").await?;

    // `%` in visual mode selects the enclosing bracket block.
    assert_text("foo#[(|]#bar) baz\n", "v%d", "foo baz\n").await?;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn vim_dot_repeat() -> anyhow::Result<()> {
    // Motion-based delete repeats.
    assert_text("one two three\n", "dw.", "three\n").await?;

    // Text-object delete repeats.
    assert_text("foo bar baz\n", "daw.", "baz\n").await?;

    // Change operator repeats the inserted text as well.
    assert_text("foo #[b|]#ar baz\n", "ciwqux<esc>w.", "foo qux qux\n").await?;
    assert_text(
        "foo #[b|]#ar baz end\n",
        "ciwqux<esc>w.<esc>w.",
        "foo qux qux qux\n",
    )
    .await?;
    assert_text("a b c\n", "sX<esc>w.", "X X c\n").await?;
    assert_text("abcd\n", "x.", "cd\n").await?;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn vim_visual_last_selection() -> anyhow::Result<()> {
    // `gv` restores the last visual selection and re-enters select mode.
    test(("foo #[b|]#ar baz\n", "viw<esc>gv", "foo #[bar|]# baz\n")).await?;

    // Leaving visual mode with a yank also records the visual area.
    test(("foo #[b|]#ar baz\n", "viwy<esc>gv", "foo #[bar|]# baz\n")).await?;

    // Pressing gv while already in visual mode reselects the same area.
    test(("foo #[b|]#ar baz\n", "viw<esc>gvgv", "foo #[bar|]# baz\n")).await?;

    // Entering the command line from visual mode records the selection as well.
    test(("foo #[b|]#ar baz\n", "viw:<esc>gv", "foo #[bar|]# baz\n")).await?;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn vim_visual_textobject_aliases() -> anyhow::Result<()> {
    // Vim aliases in visual/select mode: ib, iB, ab, etc.
    assert_text("foo(#[b|]#ar) baz\n", "vibd", "foo() baz\n").await?;
    assert_text("foo(#[b|]#ar) baz\n", "vabd", "foo baz\n").await?;
    assert_text("foo{#[b|]#ar} baz\n", "viBd", "foo{} baz\n").await?;
    assert_text("foo[#[b|]#ar] baz\n", "vi]d", "foo[] baz\n").await?;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn vim_runtime_popup_hints() -> anyhow::Result<()> {
    // Operator-pending hints now describe the Vim motions/text objects.
    let mut app = AppBuilder::new()
        .with_input_text(with_marker("foo bar\n"))
        .build()?;
    test_key_sequences(
        &mut app,
        vec![
            (
                Some("d"),
                Some(&|app| {
                    let info = app.editor.autoinfo.as_ref().expect("delete popup");
                    assert!(info.title.contains("Delete"), "title: {}", info.title);
                    assert!(info.text.contains("w / W / e / E / b / B"));
                    assert!(info.text.contains("i / a <object>"));
                }),
            ),
            (
                Some("i"),
                Some(&|app| {
                    let info = app.editor.autoinfo.as_ref().expect("text object popup");
                    assert!(
                        info.title.contains("text object inside"),
                        "title: {}",
                        info.title
                    );
                    assert!(info.text.contains("b / ( / )"));
                    assert!(info.text.contains("t / x"));
                }),
            ),
            (Some("<esc>"), None),
            (Some("<esc>"), None),
        ],
        false,
    )
    .await?;

    // The visual/select-mode text object popup uses the same Vim key list.
    let mut app = AppBuilder::new()
        .with_input_text(with_marker("foo #[b|]#ar baz\n"))
        .build()?;
    test_key_sequences(
        &mut app,
        vec![
            (Some("v"), None),
            (
                Some("i"),
                Some(&|app| {
                    let info = app
                        .editor
                        .autoinfo
                        .as_ref()
                        .expect("visual text object popup");
                    assert!(info.title.contains("around") || info.title.contains("Text object"));
                    assert!(info.text.contains("b / ( / )"));
                }),
            ),
            (Some("w"), None),
            (Some("<esc>"), None),
        ],
        false,
    )
    .await?;

    // `g` after an operator shows the g-motion keys.
    let mut app = AppBuilder::new()
        .with_input_text(with_marker("foo bar\n"))
        .build()?;
    test_key_sequences(
        &mut app,
        vec![
            (
                Some("dg"),
                Some(&|app| {
                    let info = app.editor.autoinfo.as_ref().expect("goto popup");
                    assert!(info.title.contains("g + motion"), "title: {}", info.title);
                    assert!(info.text.contains("gg"));
                    assert!(info.text.contains("ge / gE"));
                }),
            ),
            (Some("<esc>"), None),
        ],
        false,
    )
    .await?;

    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn vim_search_case_and_highlight() -> anyhow::Result<()> {
    // Search is case-sensitive by default (`editor.search.smart-case = false`).
    test((
        "#[|]# INSERTN\ninsertn\n",
        "/insertn<ret>",
        " INSERTN\n#[insertn|]#\n",
    ))
    .await?;

    // The setting still works when explicitly enabled.
    let mut config = test_config();
    config.editor.search.smart_case = true;
    test_with_config(
        AppBuilder::new().with_config(config),
        (
            "#[|]# INSERTN\ninsertn\n",
            "/insertn<ret>",
            " #[INSERTN|]#\ninsertn\n",
        ),
    )
    .await?;

    // `/` keeps the accepted pattern for highlighting visible matches and
    // restores the previous highlight when a new search is cancelled.
    let mut app = AppBuilder::new()
        .with_input_text(with_marker("foo bar foo\n"))
        .build()?;
    test_key_sequences(
        &mut app,
        vec![
            (
                Some("/foo<ret>"),
                Some(&|app| {
                    assert_eq!(app.editor.search_highlight.as_deref(), Some("foo"));
                    let (view, doc) = helix_view::current_ref!(app.editor);
                    let overlay = helix_term::ui::EditorView::doc_search_highlights(
                        app.editor.search_highlight.as_deref().unwrap(),
                        doc,
                        helix_view::graphics::Rect::new(0, 0, 80, 24),
                        doc.view_offset(view.id).anchor,
                        &app.editor.theme,
                        app.editor.config().search.smart_case,
                    )
                    .expect("search overlay");
                    let selection_style = app
                        .editor
                        .theme
                        .find_highlight_exact("ui.selection")
                        .expect("ui.selection theme scope");
                    match overlay {
                        helix_core::syntax::OverlayHighlights::Homogeneous {
                            highlight,
                            ranges,
                        } => {
                            assert_eq!(highlight, selection_style);
                            assert_eq!(ranges, vec![0..3, 8..11]);
                        }
                        _ => panic!("expected homogeneous search overlay"),
                    }
                }),
            ),
            (
                Some("/bar<esc>"),
                Some(&|app| {
                    assert_eq!(app.editor.search_highlight.as_deref(), Some("foo"));
                }),
            ),
        ],
        false,
    )
    .await?;

    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn vim_star_search_word() -> anyhow::Result<()> {
    // `*` searches forward for the next whole keyword and selects exactly the
    // word (like `viw`, without trailing whitespace).
    test((
        "#[f|]#oo bar foo baz foo\n",
        "*",
        "foo bar #[foo|]# baz foo\n",
    ))
    .await?;

    // `2*` jumps to the second next occurrence.
    test((
        "#[f|]#oo bar foo baz foo\n",
        "2*",
        "foo bar foo baz #[foo|]#\n",
    ))
    .await?;

    // Case-sensitive by default, and `n` repeats the generated search.
    test(("#[f|]#oo bar Foo foo\n", "*", "foo bar Foo #[foo|]#\n")).await?;
    test(("#[f|]#oo bar foo\n", "*n", "#[foo|]# bar foo\n")).await?;

    // Whole keywords only: `foobar` is not matched when searching `foo`.
    test(("#[f|]#oo bar foobar\n", "*", "#[foo|]# bar foobar\n")).await?;

    // Word selection rules from Vim's docs: keyword under cursor is preferred;
    // punctuation uses the next keyword on the line or the symbol word.
    test(("x #[-|]#> y -> z\n", "*", "x -> #[y|]# -> z\n")).await?;
    test(("x #[-|]#>\n", "*", "x #[->|]#\n")).await?;

    // `*` sets the `/` register and highlight; `<Esc>` clears the highlight.
    let mut app = AppBuilder::new()
        .with_input_text(with_marker("#[f|]#oo bar foo\n"))
        .build()?;
    test_key_sequences(
        &mut app,
        vec![
            (
                Some("*"),
                Some(&|app| {
                    assert_eq!(app.editor.search_highlight.as_deref(), Some("\\bfoo\\b"));
                    assert!(
                        app.editor.registers.first('/', &app.editor).is_none(),
                        "* must not overwrite the / register"
                    );
                    let (view, doc) = helix_view::current_ref!(app.editor);
                    let primary = doc.selection(view.id).primary();
                    assert_eq!((primary.from(), primary.to()), (8, 11));
                }),
            ),
            (
                Some("<esc>"),
                Some(&|app| {
                    assert_eq!(app.editor.search_highlight, None);
                }),
            ),
        ],
        false,
    )
    .await?;

    // `#` searches backward for the word nearest to the cursor.
    test(("foo #[f|]#oo bar foo\n", "#", "#[foo|]# foo bar foo\n")).await?;

    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn vim_normal_motions_use_cursor_semantics() -> anyhow::Result<()> {
    // Normal-mode motions only move the cursor; entering visual mode afterwards
    // starts at the cursor character instead of keeping a Helix word range.
    test(("#[f|]#oo bar\n", "ev", "fo#[o|]# bar\n")).await?;
    test(("#[f|]#oo bar\n", "wv", "foo #[b|]#ar\n")).await?;
    test(("foo #[b|]#ar baz\n", "bv", "#[f|]#oo bar baz\n")).await?;
    test(("foo b#[a|]#r baz\n", "bv", "foo #[b|]#ar baz\n")).await?;
    test(("#[f|]#oo bar baz\n", "fbv", "foo #[b|]#ar baz\n")).await?;
    test(("#[f|]#oo bar baz\n", "fov", "f#[o|]#o bar baz\n")).await?;
    test(("#[f|]#oo bar\n", "lv", "f#[o|]#o bar\n")).await?;
    test(("foo bar #[b|]#az\n", "gev", "foo ba#[r|]# baz\n")).await?;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn vim_gc_comment_bindings() -> anyhow::Result<()> {
    // Normal mode requires the doubled `gcc`.
    assert_text("let x = 1;\n", ":lang rust<ret>gcc", "// let x = 1;\n").await?;
    // Select mode uses `gc` (and supports a linewise visual selection).
    assert_text(
        "one\ntwo\nthree\n",
        ":lang rust<ret>Vjgc",
        "// one\n// two\nthree\n",
    )
    .await?;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn ex_visual_range_prefill_and_filter() -> anyhow::Result<()> {
    // Entering `:` from a visual selection prefills `'<,'>`, so typing the command
    // directly runs against the selected line range.
    assert_text(
        "one\ntwo\nthree\n",
        "Vj:normal A;<ret>",
        "one;\ntwo;\nthree\n",
    )
    .await?;

    // The `!` filter only parses as a range command when the visual range is prefilled.
    assert_text(
        "one\ntwo\nthree\n",
        "Vj:!tr a-z A-Z<ret>",
        "ONE\nTWO\nthree\n",
    )
    .await?;

    // Visual selection can be backward and start/end mid-line; whole touched lines
    // are used for the range.
    assert_text(
        "one\ntwo\nthree\n",
        "GVk:normal A;<ret>",
        "one\ntwo;\nthree;\n",
    )
    .await?;

    // Partial-line visual selection addresses only that line.
    assert_text(
        "one\ntwo\nthree\n",
        "jviw:normal A;<ret>",
        "one\ntwo;\nthree\n",
    )
    .await?;

    // Shell write from a visual range: output is captured (no popup in the
    // current buffer) and the buffer must stay untouched.
    let mut app = AppBuilder::new()
        .with_input_text(with_marker("one\ntwo\nthree\n"))
        .build()?;
    test_key_sequence(
        &mut app,
        Some("Vj:w !tr a-z A-Z<ret>"),
        Some(&|app| {
            assert_eq!(
                helix_view::doc!(app.editor).text().to_string(),
                "one\ntwo\nthree\n"
            );
            assert_status_not_error(&app.editor);
            assert_eq!(
                app.editor.status_msg.as_ref().map(|(msg, _)| msg.as_ref()),
                Some("ONE TWO")
            );
        }),
        false,
    )
    .await?;

    // Bare `:!cmd` and `:sh cmd` run without touching the buffer. In the
    // integration test environment there is no tty, so output is captured into
    // the status line instead of being shown in a popup.
    let mut app = AppBuilder::new()
        .with_input_text(with_marker("keep\n"))
        .build()?;
    test_key_sequences(
        &mut app,
        vec![
            (
                Some(":!echo shelltest<ret>"),
                Some(&|app| {
                    assert_eq!(helix_view::doc!(app.editor).text().to_string(), "keep\n");
                    assert_status_not_error(&app.editor);
                    assert_eq!(
                        app.editor.status_msg.as_ref().map(|(msg, _)| msg.as_ref()),
                        Some("shelltest")
                    );
                }),
            ),
            (
                Some(":sh echo shelltest2<ret>"),
                Some(&|app| {
                    assert_eq!(helix_view::doc!(app.editor).text().to_string(), "keep\n");
                    assert_status_not_error(&app.editor);
                    assert_eq!(
                        app.editor.status_msg.as_ref().map(|(msg, _)| msg.as_ref()),
                        Some("shelltest2")
                    );
                }),
            ),
        ],
        false,
    )
    .await?;

    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn ex_line_ranges_and_shell_filters() -> anyhow::Result<()> {
    assert_text(
        "one\ntwo\nthree\n",
        ":1,2normal A;<ret>",
        "one;\ntwo;\nthree\n",
    )
    .await?;
    assert_text(
        "one\ntwo\nthree\n",
        ":2,3normal A;<ret>",
        "one\ntwo;\nthree;\n",
    )
    .await?;
    assert_text(
        "one\ntwo\nthree\n",
        ":2;3normal A;<ret>",
        "one\ntwo;\nthree;\n",
    )
    .await?;
    assert_text(
        "one\ntwo\nthree\n",
        ":2normal A;<ret>",
        "one\ntwo;\nthree\n",
    )
    .await?;
    assert_text(
        "one\ntwo\nthree\n",
        ":1normal A;<ret>",
        "one;\ntwo\nthree\n",
    )
    .await?;
    assert_text(
        "one\ntwo\nthree\n",
        ":$normal A;<ret>",
        "one\ntwo\nthree;\n",
    )
    .await?;
    assert_text(
        "one\ntwo\nthree\n",
        "j:.,$normal A;<ret>",
        "one\ntwo;\nthree;\n",
    )
    .await?;
    assert_text(
        "one\ntwo\nthree\n",
        ":%normal A;<ret>",
        "one;\ntwo;\nthree;\n",
    )
    .await?;

    // Whole-buffer and range shell filters.
    assert_text(
        "one\ntwo\nthree\n",
        ":%!tr a-z A-Z<ret>",
        "ONE\nTWO\nTHREE\n",
    )
    .await?;
    assert_text(
        "one\ntwo\nthree\n",
        ":2,3!tr a-z A-Z<ret>",
        "one\nTWO\nTHREE\n",
    )
    .await?;
    assert_text(
        "one\ntwo\nthree\n",
        ":2,3pipe tr a-z A-Z<ret>",
        "one\nTWO\nTHREE\n",
    )
    .await?;

    // Range syntax errors must not modify the buffer.
    assert_text("one\ntwo\n", ":1,2normal Z<ret>", "one\ntwo\n").await?;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn ex_normal_command_actions() -> anyhow::Result<()> {
    // Insert actions: A/I/i/a preserve trailing whitespace in the argument.
    assert_text("foo\nbar\n", ":%normal A;<ret>", "foo;\nbar;\n").await?;
    assert_text("foo\nbar\n", ":%normal I<gt> <ret>", "> foo\n> bar\n").await?;
    assert_text("  foo\nbar\n", ":%normal I<gt> <ret>", "  > foo\n> bar\n").await?;
    assert_text("foo\nbar\n", ":%normal i<gt> <ret>", "> foo\n> bar\n").await?;
    assert_text("ab\ncd\n", ":%normal a;<ret>", "a;b\nc;d\n").await?;

    // Open-line actions.
    assert_text("one\ntwo\n", ":1normal oNEW<ret>", "one\nNEW\ntwo\n").await?;
    assert_text("one\ntwo\n", ":2normal ONEW<ret>", "one\nNEW\ntwo\n").await?;

    // Delete / substitute / replace actions.
    assert_text("abc\ndef\n", ":%normal x<ret>", "bc\nef\n").await?;
    assert_text("abc\ndef\n", ":%normal D<ret>", "\n\n").await?;
    assert_text("abc\ndef\n", ":%normal sX<ret>", "Xbc\nXef\n").await?;
    assert_text("abc\ndef\n", ":%normal rX<ret>", "Xbc\nXef\n").await?;

    // Aliases are accepted.
    assert_text("foo\nbar\n", ":%norm A;<ret>", "foo;\nbar;\n").await?;
    assert_text("foo\nbar\n", ":%normal! A;<ret>", "foo;\nbar;\n").await?;
    assert_text("foo\nbar\n", ":%norm! A;<ret>", "foo;\nbar;\n").await?;

    // An unsupported action sets an error and leaves the buffer unchanged.
    let mut app = AppBuilder::new()
        .with_input_text(with_marker("foo\nbar\n"))
        .build()?;
    test_key_sequence(
        &mut app,
        Some(":%normal Z<ret>"),
        Some(&|app| {
            let (msg, severity) = app.editor.get_status().expect("expected an error status");
            assert_eq!(*severity, helix_core::diagnostic::Severity::Error);
            assert!(
                msg.contains("unsupported :normal command"),
                "unexpected status: {msg}"
            );
            assert_eq!(
                helix_view::doc!(app.editor).text().to_string(),
                "foo\nbar\n"
            );
        }),
        false,
    )
    .await?;

    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn vim_visual_line_and_block() -> anyhow::Result<()> {
    // `V` selects whole lines and `j` extends the linewise selection.
    assert_text("one\n#[t|]#wo\nthree\n", "Vjd", "one\n").await?;
    assert_text("one\n#[t|]#wo\nthree\n", "Vky", "one\ntwo\nthree\n").await?;

    // Blockwise visual selection: `<C-v>` then j/l creates a rectangle.
    assert_text("#[a|]#bcd\nefgh\n", "<C-v>jlld", "d\nh\n").await?;
    assert_text("#[a|]#bcd\nefgh\n", "<C-v>jlcX<esc>", "Xcd\nXgh\n").await?;

    // Block insert/append insert on every selected line.
    assert_text("ab\ncd\n", "<C-v>jIX<esc>", "Xab\nXcd\n").await?;
    assert_text("ab\ncd\n", "<C-v>j$AX<esc>", "abX\ncdX\n").await?;

    // Esc leaves visual mode and places the cursor at the start of the selection.
    test(("foo #[b|]#ar\n", "viw<esc>", "foo #[b|]#ar\n")).await?;

    // Esc cancels blockwise multi-cursor selections and leaves one cursor at
    // the top-left corner of the block.
    let mut app = AppBuilder::new()
        .with_input_text(with_marker("#[a|]#bcd\nefgh\n"))
        .build()?;
    test_key_sequence(
        &mut app,
        Some("<C-v>jl<esc>"),
        Some(&|app| {
            assert_eq!(app.editor.mode(), helix_view::document::Mode::Normal);
            let (view, doc) = helix_view::current_ref!(app.editor);
            let selection = doc.selection(view.id);
            assert_eq!(selection.len(), 1);
            assert_eq!(selection.primary().from(), 0);
        }),
        false,
    )
    .await?;

    // Word motions extend blockwise selections forward across words.
    assert_text("#[f|]#oo bar baz\n", "<C-v>eed", " baz\n").await?;
    assert_text("#[f|]#oo bar\nbaz qux\n", "<C-v>ejd", " bar\n qux\n").await?;

    // Vim's `$` in blockwise visual mode selects to the end of each line,
    // even when the current line is shorter than the longest selected line.
    assert_text(
        "#[l|]#ongest line here\nshort\nmedium\n",
        "<C-v>jj$d",
        "\n\n\n",
    )
    .await?;
    assert_text("a#[b|]#cdefgh\nxy\n123\n", "<C-v>jj$d", "a\nx\n1\n").await?;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn vim_multi_cursor() -> anyhow::Result<()> {
    // `<C-n>` selects the word under the cursor, then adds the next occurrence.
    assert_text(
        "#[f|]#oo bar foo baz foo\n",
        "<C-n><C-n>cqux<esc>",
        "qux bar qux baz foo\n",
    )
    .await?;

    // `<C-p>` drops the most recently added cursor.
    assert_text(
        "#[f|]#oo bar foo baz foo\n",
        "<C-n><C-n><C-n><C-p>cqux<esc>",
        "qux bar qux baz foo\n",
    )
    .await?;

    // `<C-x>` skips the current match and moves on to the next one.
    assert_text(
        "#[f|]#oo bar foo baz foo\n",
        "<C-n><C-n><C-x>cqux<esc>",
        "qux bar foo baz qux\n",
    )
    .await?;

    // `I` and `A` insert at the start/end of every multi-cursor selection.
    assert_text(
        "foo bar foo\n",
        "<C-n><C-n>Iqux<esc>",
        "quxfoo bar quxfoo\n",
    )
    .await?;
    assert_text(
        "foo bar foo\n",
        "<C-n><C-n>Aqux<esc>",
        "fooqux bar fooqux\n",
    )
    .await?;

    // `<C-c>` exits multi-cursor/visual mode and keeps only the primary cursor.
    let mut app = AppBuilder::new()
        .with_input_text(with_marker("#[f|]#oo bar foo\n"))
        .build()?;
    test_key_sequence(
        &mut app,
        Some("<C-n><C-n><C-c>"),
        Some(&|app| {
            assert_eq!(app.editor.mode(), helix_view::document::Mode::Normal);
            let (view, doc) = helix_view::current_ref!(app.editor);
            assert_eq!(doc.selection(view.id).len(), 1);
        }),
        false,
    )
    .await?;

    // `<Esc>` also cancels multi-cursor mode down to one cursor.
    let mut app = AppBuilder::new()
        .with_input_text(with_marker("#[f|]#oo bar foo\n"))
        .build()?;
    test_key_sequence(
        &mut app,
        Some("<C-n><C-n><esc>"),
        Some(&|app| {
            assert_eq!(app.editor.mode(), helix_view::document::Mode::Normal);
            let (view, doc) = helix_view::current_ref!(app.editor);
            assert_eq!(doc.selection(view.id).len(), 1);
        }),
        false,
    )
    .await?;

    // Leaving insert mode after multi-cursor editing also collapses to the
    // primary cursor, so `<Esc>` cancels it without needing `,`.
    let mut app = AppBuilder::new()
        .with_input_text(with_marker("#[f|]#oo bar foo\n"))
        .build()?;
    test_key_sequence(
        &mut app,
        Some("<C-n><C-n>cqux<esc>"),
        Some(&|app| {
            assert_eq!(app.editor.mode(), helix_view::document::Mode::Normal);
            let (view, doc) = helix_view::current_ref!(app.editor);
            assert_eq!(doc.text().to_string(), "qux bar qux\n");
            assert_eq!(doc.selection(view.id).len(), 1);
        }),
        false,
    )
    .await?;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn vim_macros() -> anyhow::Result<()> {
    // `qa ... q` records, `@a` replays, and `@@` repeats the last macro.
    assert_text("#[|]#abc\n", "qaihello<esc>q@a", "hellohelloabc\n").await?;
    assert_text("#[|]#abc\n", "qaihi<esc>q@a@@", "hihihiabc\n").await?;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn vim_cmdwin_command_history() -> anyhow::Result<()> {
    // `q:` opens a scratch buffer containing `:` history (oldest first) plus
    // an empty trailing line with the cursor on it. `<CR>` executes the line
    // under the cursor against the original buffer and closes the window.
    let mut app = AppBuilder::new()
        .with_input_text(with_marker("foo\n"))
        .build()?;
    app.editor.registers.push(':', "normal A;".to_string())?;
    let source_doc = helix_view::view!(app.editor).doc;
    let source_view = helix_view::view!(app.editor).id;
    test_key_sequences(
        &mut app,
        vec![
            (
                Some("q:"),
                Some(&|app| {
                    let state = app.editor.cmdwin.expect("cmdwin active");
                    assert_eq!(app.editor.tree.views().count(), 2);
                    assert_eq!(app.editor.documents.len(), 2);

                    // Vim-like form: a 7-row (plus statusline) full-width split
                    // at the bottom, above it the original buffer still visible.
                    let cmdwin_view = app.editor.tree.get(state.view);
                    let source_view_state = app.editor.tree.get(source_view);
                    assert_eq!(cmdwin_view.fixed_height, Some(8));
                    assert_eq!(cmdwin_view.area.height, 8);
                    assert_eq!(
                        source_view_state.area.y + source_view_state.area.height,
                        cmdwin_view.area.y
                    );
                    assert_eq!(cmdwin_view.area.width, source_view_state.area.width);
                    assert_eq!(cmdwin_view.cmdwin_prefix, Some(':'));
                    assert_eq!(source_view_state.doc, source_doc);
                    assert_eq!(
                        app.editor.documents[&source_doc].text().to_string(),
                        "foo\n"
                    );

                    let (view, doc) = helix_view::current_ref!(app.editor);
                    assert_eq!(view.id, state.view);
                    assert_eq!(doc.id(), state.doc);
                    assert_ne!(doc.id(), source_doc);
                    assert!(app.editor.is_cmdwin_doc(doc.id()));
                    assert!(!app.editor.is_cmdwin_doc(source_doc));
                    assert_eq!(doc.display_name(), "[Command Line]");
                    assert_eq!(
                        app.editor.documents[&source_doc].display_name(),
                        "[scratch]"
                    );
                    assert_eq!(view.inner_area(doc).height, 7);
                    assert_eq!(doc.text().to_string(), "normal A;\n");

                    // Line numbers are shown in the cmdwin gutter and use Vim's
                    // hybrid relative numbering: non-current lines relative,
                    // current line absolute.
                    assert!(view.gutters().iter().any(|gutter| matches!(
                        gutter,
                        helix_view::editor::GutterType::LineNumbers
                    )));
                    let mut line_gutter = helix_view::editor::GutterType::LineNumbers.style(
                        &app.editor,
                        doc,
                        view,
                        &app.editor.theme,
                        true,
                    );
                    let mut out = String::new();
                    line_gutter(0, false, true, &mut out);
                    assert_eq!(out.trim(), "1");
                    out.clear();
                    line_gutter(1, true, true, &mut out);
                    assert_eq!(out.trim(), "2");

                    assert_eq!(
                        doc.selection(view.id)
                            .primary()
                            .cursor(doc.text().slice(..)),
                        doc.text().len_chars()
                    );
                    assert_eq!(app.editor.mode(), helix_view::document::Mode::Normal);
                }),
            ),
            (
                Some("k<ret>"),
                Some(&|app| {
                    assert!(app.editor.cmdwin.is_none());
                    assert_eq!(app.editor.mode(), helix_view::document::Mode::Normal);
                    assert_eq!(app.editor.tree.views().count(), 1);
                    assert_eq!(helix_view::view!(app.editor).id, source_view);
                    assert_eq!(helix_view::doc!(app.editor).text().to_string(), "foo;\n");
                    assert_eq!(
                        app.editor.registers.first(':', &app.editor).as_deref(),
                        Some("normal A;")
                    );
                    assert_eq!(app.editor.documents.len(), 1);
                }),
            ),
        ],
        false,
    )
    .await?;

    // Insert mode can edit the trailing line; `<CR>` in Insert mode executes it.
    assert_text("foo\n", "q:inormal A!<ret>", "foo!\n").await?;

    // `<Esc>` in Normal mode cancels the window and restores the source buffer.
    let mut app = AppBuilder::new()
        .with_input_text(with_marker("foo\n"))
        .build()?;
    app.editor.registers.push(':', "normal A;".to_string())?;
    test_key_sequence(
        &mut app,
        Some("q:<esc>"),
        Some(&|app| {
            assert!(app.editor.cmdwin.is_none());
            assert_eq!(app.editor.documents.len(), 1);
            assert_eq!(helix_view::doc!(app.editor).text().to_string(), "foo\n");
        }),
        false,
    )
    .await?;

    // `:q` typed from inside the command-line window only closes the window.
    let mut app = AppBuilder::new()
        .with_input_text(with_marker("foo\n"))
        .build()?;
    app.editor.registers.push(':', "normal A;".to_string())?;
    test_key_sequence(
        &mut app,
        Some("q::q<ret>"),
        Some(&|app| {
            assert!(app.editor.cmdwin.is_none());
            assert_eq!(app.editor.documents.len(), 1);
            assert_eq!(app.editor.tree.views().count(), 1);
            assert_eq!(helix_view::doc!(app.editor).text().to_string(), "foo\n");
        }),
        false,
    )
    .await?;

    // Closing the scratch buffer with `:bc` from inside the window must clear
    // the command-line window state; reopening `q:` must not claim it is still
    // open (E1292).
    let mut app = AppBuilder::new()
        .with_input_text(with_marker("foo\n"))
        .build()?;
    app.editor.registers.push(':', "normal A;".to_string())?;
    test_key_sequences(
        &mut app,
        vec![
            (
                Some("q::bc<ret>"),
                Some(&|app| {
                    assert!(app.editor.cmdwin.is_none());
                    assert_eq!(app.editor.documents.len(), 1);
                    assert_eq!(app.editor.tree.views().count(), 1);
                    assert_eq!(helix_view::doc!(app.editor).text().to_string(), "foo\n");
                    assert_status_not_error(&app.editor);
                }),
            ),
            (
                Some("q:"),
                Some(&|app| {
                    assert!(app.editor.cmdwin.is_some());
                    assert_eq!(app.editor.documents.len(), 2);
                    assert_eq!(app.editor.tree.views().count(), 2);
                }),
            ),
            (
                Some("<esc>"),
                Some(&|app| {
                    assert!(app.editor.cmdwin.is_none());
                    assert_eq!(app.editor.documents.len(), 1);
                    assert_eq!(app.editor.tree.views().count(), 1);
                }),
            ),
        ],
        false,
    )
    .await?;

    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn vim_cmdwin_search_history() -> anyhow::Result<()> {
    // `q/` executes a forward search from the search history.
    let mut app = AppBuilder::new()
        .with_input_text(with_marker("one\ntwo\none\n"))
        .build()?;
    app.editor.registers.push('/', "two".to_string())?;
    test_key_sequences(
        &mut app,
        vec![
            (
                Some("q/"),
                Some(&|app| {
                    let state = app.editor.cmdwin.expect("cmdwin active");
                    assert_eq!(app.editor.tree.get(state.view).cmdwin_prefix, Some('/'));
                    assert!(app.editor.cmdwin.is_some());
                    let (_, doc) = helix_view::current_ref!(app.editor);
                    assert_eq!(doc.text().to_string(), "two\n");
                }),
            ),
            (
                Some("k<ret>"),
                Some(&|app| {
                    assert!(app.editor.cmdwin.is_none());
                    let (view, doc) = helix_view::current_ref!(app.editor);
                    let text = doc.text().slice(..);
                    assert_eq!(
                        doc.selection(view.id).primary().slice(text).to_string(),
                        "two"
                    );
                    assert_eq!(app.editor.search_highlight.as_deref(), Some("two"));
                    assert_eq!(app.editor.vim_search_pattern.as_deref(), Some("two"));
                    assert_eq!(
                        app.editor.registers.first('/', &app.editor).as_deref(),
                        Some("two")
                    );
                    assert_eq!(app.editor.documents.len(), 1);
                }),
            ),
        ],
        false,
    )
    .await?;

    // `q?` searches backward using the shared search history.
    let mut app = AppBuilder::new()
        .with_input_text(with_marker("one\ntwo\n#[o|]#ne\n"))
        .build()?;
    app.editor.registers.push('/', "one".to_string())?;
    test_key_sequences(
        &mut app,
        vec![
            (
                Some("q?"),
                Some(&|app| {
                    let state = app.editor.cmdwin.expect("cmdwin active");
                    assert_eq!(app.editor.tree.get(state.view).cmdwin_prefix, Some('?'));
                }),
            ),
            (
                Some("k<ret>"),
                Some(&|app| {
                    assert!(app.editor.cmdwin.is_none());
                    let (view, doc) = helix_view::current_ref!(app.editor);
                    let text = doc.text().slice(..);
                    let selection = doc.selection(view.id);
                    assert_eq!(selection.primary().slice(text).to_string(), "one");
                    assert_eq!(text.char_to_line(selection.primary().from()), 0);
                    assert_eq!(app.editor.documents.len(), 1);
                    assert_eq!(app.editor.tree.views().count(), 1);
                }),
            ),
        ],
        false,
    )
    .await?;

    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn vim_cmdwin_bindings() -> anyhow::Result<()> {
    let keymaps = default_keymap();
    let normal = keymaps.get(&helix_view::document::Mode::Normal).unwrap();
    let insert = keymaps.get(&helix_view::document::Mode::Insert).unwrap();
    assert_binding(normal, "<ret>", "vim_cmdwin_execute");
    assert_binding(insert, "<ret>", "vim_insert_enter");
    assert_binding(normal, "q", "vim_record_macro");
    Ok(())
}
