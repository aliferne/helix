//! Vim-compatible operator-pending commands.
//!
//! Helix is selection-first, while Vim uses operators (`d`, `c`, `y`, ...)
//! that wait for a motion or text object. These commands implement a small
//! Vim operator state machine on top of Helix's key callback mechanism. The
//! selected motion/textobject range is then passed to the normal Helix
//! editing commands, so multi-cursor selections and existing commands keep
//! working.

use super::*;
use helix_view::editor::{CmdwinKind, CmdwinState};
use std::cell::{Cell, RefCell};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VisualKind {
    Char,
    Line,
    Block,
}

#[derive(Clone, Copy, Debug)]
pub struct VisualState {
    kind: VisualKind,
    anchor_line: usize,
    anchor_col: usize,
    head_line: usize,
    head_col: usize,
}

thread_local! {
    static LAST_VIM_CHANGE: RefCell<Option<VimRepeat>> = const { RefCell::new(None) };
    // Line range of the most recent visual selection, used for Vim's `'<` and `'>` marks.
    static VISUAL_LINE_RANGE: RefCell<Option<(usize, usize)>> = const { RefCell::new(None) };
    // Full selection of the last visual-mode selection, used by Vim's `gv`.
    static LAST_VISUAL_SELECTION: RefCell<Option<(DocumentId, Selection, Option<VisualState>)>> =
        const { RefCell::new(None) };
    // Current visual-mode kind and, for line/block modes, the anchor/head coordinates.
    static VISUAL_STATE: RefCell<Option<VisualState>> = const { RefCell::new(None) };
    static LAST_MACRO_REGISTER: Cell<Option<char>> = const { Cell::new(None) };
    // Whether the current multi-cursor selection was created by `<C-n>`-style
    // vim-multiple-cursors commands. Esc only collapses these selections so
    // Helix's own multi-selection workflows keep their existing behavior.
    static VIM_MULTI_CURSOR: Cell<bool> = const { Cell::new(false) };
}

fn set_vim_multi_cursor(active: bool) {
    VIM_MULTI_CURSOR.with(|cell| cell.set(active));
}

pub fn take_vim_multi_cursor() -> bool {
    VIM_MULTI_CURSOR.with(|cell| cell.replace(false))
}

pub fn vim_clear_visual_state() {
    VISUAL_STATE.with(|cell| *cell.borrow_mut() = None);
}

fn vim_visual_kind() -> Option<VisualKind> {
    VISUAL_STATE.with(|cell| cell.borrow().map(|state| state.kind))
}

fn vim_visual_state() -> Option<VisualState> {
    VISUAL_STATE.with(|cell| *cell.borrow())
}

fn set_visual_state(state: Option<VisualState>) {
    VISUAL_STATE.with(|cell| *cell.borrow_mut() = state);
}

pub fn set_visual_line_range(start_line: usize, end_line: usize) {
    let (start, end) = if start_line <= end_line {
        (start_line, end_line)
    } else {
        (end_line, start_line)
    };
    VISUAL_LINE_RANGE.with(|cell| *cell.borrow_mut() = Some((start, end)));
}

pub fn get_visual_line_range() -> Option<(usize, usize)> {
    VISUAL_LINE_RANGE.with(|cell| *cell.borrow())
}

/// Capture the visual selection before an event exits Select mode.
pub fn vim_visual_snapshot(
    editor: &Editor,
) -> Option<(DocumentId, Selection, Option<VisualState>)> {
    let state = vim_visual_state();
    let (view, doc) = current_ref!(editor);
    Some((doc.id(), doc.selection(view.id).clone(), state))
}

/// Commit a visual-selection snapshot taken when visual/select mode was exited.
pub fn vim_commit_visual_selection(snapshot: Option<(DocumentId, Selection, Option<VisualState>)>) {
    if let Some(snapshot) = snapshot {
        LAST_VISUAL_SELECTION.with(|cell| *cell.borrow_mut() = Some(snapshot));
    }
}

/// Collapse the selection when leaving visual mode, like Vim's `<Esc>`.
/// Multiple cursors (multi-cursor or block selection) are reduced to a single
/// cursor so `<Esc>` cancels them without needing Helix's `,`.
pub fn vim_finish_visual_mode(editor: &mut Editor) {
    let state = vim_visual_state();
    {
        let (view, doc) = current!(editor);
        let text = doc.text().slice(..);
        let pos = match state {
            Some(VisualState {
                kind: VisualKind::Block,
                anchor_line,
                anchor_col,
                head_line,
                head_col,
            }) => {
                let line = anchor_line.min(head_line).min(last_real_line(&text));
                let line_start = text.line_to_char(line);
                let content_len = line_end_char_index(&text, line).saturating_sub(line_start);
                line_start + anchor_col.min(head_col).min(content_len)
            }
            _ => doc.selection(view.id).primary().from(),
        };
        doc.set_selection(view.id, Selection::point(pos));
    }
    set_vim_multi_cursor(false);
    vim_clear_visual_state();
}

/// Vim `gv`: reselect the last visual selection and re-enter select (visual) mode.
pub fn vim_visual_last(cx: &mut Context) {
    let stored = LAST_VISUAL_SELECTION.with(|cell| cell.borrow().clone());
    let Some((doc_id, selection, state)) = stored else {
        cx.editor.set_status("No previous visual selection");
        return;
    };

    let (view, doc) = current!(cx.editor);
    if doc.id() != doc_id {
        cx.editor
            .set_status("No previous visual selection in this buffer");
        return;
    }

    let len = doc.text().len_chars();
    let ranges: SmallVec<[Range; 1]> = selection
        .iter()
        .filter_map(|range| {
            let from = range.from().min(len);
            let to = range.to().min(len);
            (from <= to).then(|| Range::new(from, to).with_direction(range.direction()))
        })
        .collect();
    if ranges.is_empty() {
        return;
    }

    let primary = selection.primary_index().min(ranges.len() - 1);
    doc.set_selection(view.id, Selection::new(ranges, primary));
    cx.editor.mode = Mode::Select;
    set_visual_state(state);
}

#[derive(Clone, Copy, Debug)]
enum VimRepeat {
    Motion {
        op: VimOp,
        motion: VimMotion,
        count: usize,
        explicit_count: bool,
    },
    TextObject {
        op: VimOp,
        around: bool,
        ch: char,
        count: usize,
    },
    DeleteChars {
        forward: bool,
        count: usize,
    },
    SubstituteChar {
        count: usize,
    },
    ToggleCaseChar {
        count: usize,
    },
}

fn vim_set_last_change(repeat: VimRepeat) {
    LAST_VIM_CHANGE.with(|cell| *cell.borrow_mut() = Some(repeat));
}

pub fn vim_clear_last_change() {
    LAST_VIM_CHANGE.with(|cell| *cell.borrow_mut() = None);
}

pub fn vim_has_last_change() -> bool {
    LAST_VIM_CHANGE.with(|cell| cell.borrow().is_some())
}

pub fn vim_last_change_enters_insert() -> bool {
    LAST_VIM_CHANGE.with(|cell| {
        cell.borrow()
            .map(|repeat| match repeat {
                VimRepeat::Motion { op, .. } | VimRepeat::TextObject { op, .. } => {
                    op == VimOp::Change
                }
                VimRepeat::SubstituteChar { .. } => true,
                _ => false,
            })
            .unwrap_or(false)
    })
}

pub fn vim_repeat_last_change(cx: &mut Context) {
    let repeat = LAST_VIM_CHANGE.with(|cell| *cell.borrow());
    let Some(repeat) = repeat else {
        return;
    };
    match repeat {
        VimRepeat::Motion {
            op,
            motion,
            count,
            explicit_count,
        } => {
            let state = VimState {
                op,
                count,
                extra_count: 0,
                extra_digits: false,
                explicit_count,
                register: None,
            };
            vim_execute_motion(cx, state, motion);
        }
        VimRepeat::TextObject {
            op,
            around,
            ch,
            count,
        } => {
            let state = VimState {
                op,
                count,
                extra_count: 0,
                extra_digits: false,
                explicit_count: false,
                register: None,
            };
            vim_execute_textobject(cx, state, around, ch);
        }
        VimRepeat::DeleteChars { forward, count } => {
            cx.count = NonZeroUsize::new(count);
            vim_delete_char_impl(
                cx,
                if forward {
                    Direction::Forward
                } else {
                    Direction::Backward
                },
            );
        }
        VimRepeat::SubstituteChar { count } => {
            cx.count = NonZeroUsize::new(count);
            vim_substitute_char(cx);
        }
        VimRepeat::ToggleCaseChar { count } => {
            cx.count = NonZeroUsize::new(count);
            vim_toggle_case_char(cx);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum VimOp {
    Delete,
    Change,
    Yank,
    Indent,
    Unindent,
    Upper,
    Lower,
    SwapCase,
}

impl VimOp {
    /// The doubled key that means "operate on the current line" (`dd`, `cc`,
    /// `yy`, `>>`, `<<`, `guu`, `gUU`, `g~~`).
    fn line_key(self) -> Option<char> {
        match self {
            VimOp::Delete => Some('d'),
            VimOp::Change => Some('c'),
            VimOp::Yank => Some('y'),
            VimOp::Indent => Some('>'),
            VimOp::Unindent => Some('<'),
            VimOp::Upper => Some('U'),
            VimOp::Lower => Some('u'),
            VimOp::SwapCase => Some('~'),
        }
    }

    fn label(self) -> &'static str {
        match self {
            VimOp::Delete => "Delete",
            VimOp::Change => "Change",
            VimOp::Yank => "Yank",
            VimOp::Indent => "Indent",
            VimOp::Unindent => "Unindent",
            VimOp::Upper => "Uppercase",
            VimOp::Lower => "Lowercase",
            VimOp::SwapCase => "Swap case",
        }
    }
}

static VIM_OPERATOR_HELP: [(&str, &str); 12] = [
    ("w / W / e / E / b / B", "word / WORD motion"),
    ("ge / gE", "previous word / WORD end"),
    ("j / k / + / -", "line down / up"),
    (
        "0 / ^ / $ / |",
        "line start / first non-blank / line end / column",
    ),
    ("_ / G / gg", "current line / last line / first line"),
    ("H / M / L", "window top / middle / bottom"),
    ("f / F / t / T", "find / till character"),
    ("%", "matching bracket"),
    ("i / a <object>", "inside / around text object"),
    ("dd / cc / yy", "linewise delete / change / yank"),
    ("> / < / g~", "indent / unindent / swap case"),
    ("gu / gU", "lowercase / uppercase"),
];

static VIM_GOTO_HELP: [(&str, &str); 4] = [
    ("gg", "first line"),
    ("ge / gE", "previous word end / WORD end"),
    ("g_", "current line"),
    ("<Esc>", "cancel operator"),
];

static VIM_FIND_HELP: [(&str, &str); 2] = [
    ("<character>", "character to find on the current line"),
    ("<Esc>", "cancel operator"),
];

static VIM_TEXTOBJECT_HELP: [(&str, &str); 15] = [
    ("w / W", "word / WORD"),
    ("p", "paragraph"),
    ("b / ( / )", "parentheses"),
    ("B / { / }", "braces"),
    ("[ / ]", "square brackets"),
    ("< / >", "angle brackets"),
    ("t / x", "HTML/XML tag (tree-sitter)"),
    ("f", "function (tree-sitter)"),
    ("a", "argument/parameter (tree-sitter)"),
    ("c", "comment (tree-sitter)"),
    ("T", "test (tree-sitter)"),
    ("e", "entry (tree-sitter)"),
    ("m", "closest surrounding pair (tree-sitter)"),
    ("g", "diff change"),
    ("any other char", "surrounding pair"),
];

fn vim_textobject_info(around: bool) -> Info {
    Info::new(
        if around {
            "Text object (around)"
        } else {
            "Text object (inside)"
        },
        &VIM_TEXTOBJECT_HELP,
    )
}

fn vim_normalize_textobject_char(original_ch: char) -> char {
    match original_ch {
        'b' => '(',
        'B' => '{',
        't' => 'x', // tag / (X)HTML element
        _ => original_ch,
    }
}

fn vim_textobject_supported(ch: char) -> bool {
    !ch.is_ascii_alphanumeric()
        || matches!(
            ch,
            'w' | 'W' | 'p' | 'f' | 'a' | 'c' | 'T' | 'e' | 'x' | 'm' | 'g'
        )
}

#[derive(Clone, Copy, Debug)]
enum VimMotion {
    NextWordStart,
    NextWordEnd,
    PrevWordStart,
    PrevWordEnd,
    NextWORDStart,
    NextWORDEnd,
    PrevWORDStart,
    PrevWORDEn,
    LineDown,
    LineUp,
    Line,
    LineStart,
    FirstNonBlank,
    LineEnd,
    GotoColumn,
    GotoFirstLine,
    GotoLastLine,
    MatchBracket,
    ScreenTop,
    ScreenCenter,
    ScreenBottom,
    FindChar { forward: bool, till: bool, ch: char },
}

#[derive(Clone, Copy, Debug)]
enum VimStage {
    Motion,
    Goto,
    Find { forward: bool, till: bool },
    TextObject { around: bool },
}

#[derive(Clone, Copy, Debug)]
struct VimState {
    op: VimOp,
    /// Count typed before the operator (defaults to 1).
    count: usize,
    /// Count typed after the operator.
    extra_count: usize,
    extra_digits: bool,
    explicit_count: bool,
    register: Option<char>,
}

impl VimState {
    fn total_count(&self) -> usize {
        let extra = if self.extra_digits {
            self.extra_count.max(1)
        } else {
            1
        };
        self.count.saturating_mul(extra).max(1)
    }
}

pub fn vim_delete(cx: &mut Context) {
    vim_start_operator(cx, VimOp::Delete);
}

pub fn vim_change(cx: &mut Context) {
    vim_start_operator(cx, VimOp::Change);
}

pub fn vim_yank(cx: &mut Context) {
    vim_start_operator(cx, VimOp::Yank);
}

pub fn vim_indent(cx: &mut Context) {
    vim_start_operator(cx, VimOp::Indent);
}

pub fn vim_unindent(cx: &mut Context) {
    vim_start_operator(cx, VimOp::Unindent);
}

pub fn vim_upper(cx: &mut Context) {
    vim_start_operator(cx, VimOp::Upper);
}

pub fn vim_lower(cx: &mut Context) {
    vim_start_operator(cx, VimOp::Lower);
}

pub fn vim_swap_case(cx: &mut Context) {
    vim_start_operator(cx, VimOp::SwapCase);
}

pub fn vim_delete_to_eol(cx: &mut Context) {
    vim_apply_fixed(cx, VimOp::Delete, VimMotion::LineEnd);
}

pub fn vim_change_to_eol(cx: &mut Context) {
    vim_apply_fixed(cx, VimOp::Change, VimMotion::LineEnd);
}

pub fn vim_change_line(cx: &mut Context) {
    vim_apply_fixed(cx, VimOp::Change, VimMotion::Line);
}

pub fn vim_yank_line(cx: &mut Context) {
    vim_apply_fixed(cx, VimOp::Yank, VimMotion::Line);
}

pub fn vim_delete_char(cx: &mut Context) {
    vim_delete_char_impl(cx, Direction::Forward);
}

pub fn vim_delete_char_before(cx: &mut Context) {
    vim_delete_char_impl(cx, Direction::Backward);
}

fn vim_delete_char_impl(cx: &mut Context, direction: Direction) {
    let count = cx.count().max(1);
    let register = cx.register;
    let (view, doc) = current!(cx.editor);
    let text = doc.text().slice(..);
    let mut ranges: SmallVec<[Range; 1]> = SmallVec::new();

    for range in doc.selection(view.id).iter() {
        let pos = range.from();
        let range = match direction {
            Direction::Forward => {
                let end = graphemes::nth_next_grapheme_boundary(text, pos, count);
                if end > pos {
                    Range::new(pos, end)
                } else {
                    continue;
                }
            }
            Direction::Backward => {
                let start = graphemes::nth_prev_grapheme_boundary(text, pos, count);
                if pos > start {
                    Range::new(start, pos)
                } else {
                    continue;
                }
            }
        };
        ranges.push(range);
    }

    if ranges.is_empty() {
        return;
    }

    let selection = Selection::new(ranges, 0);
    doc.set_selection(view.id, selection);
    cx.register = register;
    cx.count = None;
    vim_set_last_change(VimRepeat::DeleteChars {
        forward: direction == Direction::Forward,
        count,
    });
    super::delete_selection(cx);
}

pub fn vim_substitute_char(cx: &mut Context) {
    let count = cx.count().max(1);
    let register = cx.register;
    let (view, doc) = current!(cx.editor);
    let text = doc.text().slice(..);
    let mut ranges: SmallVec<[Range; 1]> = SmallVec::new();

    for range in doc.selection(view.id).iter() {
        let pos = range.from();
        let end = graphemes::nth_next_grapheme_boundary(text, pos, count);
        if end > pos {
            ranges.push(Range::new(pos, end));
        }
    }

    if ranges.is_empty() {
        return;
    }

    let selection = Selection::new(ranges, 0);
    doc.set_selection(view.id, selection);
    cx.register = register;
    cx.count = None;
    vim_set_last_change(VimRepeat::SubstituteChar { count });
    super::change_selection(cx);
}

pub fn vim_replace_char(cx: &mut Context) {
    let count = cx.count().max(1);
    if count <= 1 {
        super::replace(cx);
        return;
    }

    let (view, doc) = current!(cx.editor);
    let text = doc.text().slice(..);
    let mut ranges: SmallVec<[Range; 1]> = SmallVec::new();
    for range in doc.selection(view.id).iter() {
        let pos = range.from();
        let end = graphemes::nth_next_grapheme_boundary(text, pos, count);
        if end > pos {
            ranges.push(Range::new(pos, end));
        }
    }
    if ranges.is_empty() {
        return;
    }
    doc.set_selection(view.id, Selection::new(ranges, 0));
    cx.count = None;
    super::replace(cx);
}

pub fn vim_visual_paste(cx: &mut Context) {
    let register = cx.register;
    super::delete_selection_noyank(cx);
    cx.register = register;
    cx.count = None;
    super::paste_before(cx);
}

pub fn vim_visual_char(cx: &mut Context) {
    if cx.editor.mode == Mode::Select {
        if vim_visual_kind() == Some(VisualKind::Char) {
            vim_exit_visual(cx);
            return;
        }
        // Switching from line/block visual to character visual keeps the selection.
        let state = vim_visual_state().map(|mut state| {
            state.kind = VisualKind::Char;
            state
        });
        set_visual_state(state);
        return;
    }

    super::select_mode(cx);
    let (view, doc) = current!(cx.editor);
    let text = doc.text().slice(..);
    let range = doc.selection(view.id).primary();
    let (anchor_line, anchor_col, head_line, head_col) = {
        let anchor_line = text.char_to_line(range.from());
        let head_line = text.char_to_line(range.to());
        (
            anchor_line,
            range.from() - text.line_to_char(anchor_line),
            head_line,
            range.to() - text.line_to_char(head_line),
        )
    };
    set_visual_state(Some(VisualState {
        kind: VisualKind::Char,
        anchor_line,
        anchor_col,
        head_line,
        head_col,
    }));
}

fn visual_line_selection(text: &RopeSlice, anchor_line: usize, head_line: usize) -> Selection {
    let range = linewise_range(text, anchor_line, head_line);
    let mut ranges: SmallVec<[Range; 1]> = SmallVec::new();
    ranges.push(range);
    Selection::new(ranges, 0)
}

const VIM_EOL_COL: usize = usize::MAX / 4;

fn visual_block_selection(text: &RopeSlice, state: VisualState) -> Selection {
    let last = last_real_line(text);
    let min_line = state.anchor_line.min(state.head_line).min(last);
    let max_line = state.anchor_line.max(state.head_line).min(last);
    let min_col = state.anchor_col.min(state.head_col);
    let max_col = state.anchor_col.max(state.head_col);

    let mut ranges: SmallVec<[Range; 1]> = SmallVec::new();
    for line in min_line..=max_line {
        let line_start = text.line_to_char(line);
        let line_end = line_end_char_index(text, line);
        let content_len = line_end.saturating_sub(line_start);
        let start_col = min_col.min(content_len);
        // `VIM_EOL_COL` (set by `$` in blockwise visual mode) means "extend
        // each line to its own end of line", like Vim's ragged-right block
        // selection instead of a fixed rectangle width.
        let end_col = max_col.saturating_add(1).min(content_len).max(start_col);
        let start = line_start + start_col;
        let end = line_start + end_col;
        ranges.push(if start < end {
            Range::new(start, end)
        } else {
            Range::point(start)
        });
    }
    let primary = state
        .head_line
        .saturating_sub(min_line)
        .min(ranges.len().saturating_sub(1));
    Selection::new(ranges, primary)
}

fn apply_visual_state(cx: &mut Context, state: VisualState) {
    let (view, doc) = current!(cx.editor);
    let text = doc.text().slice(..);
    let selection = match state.kind {
        VisualKind::Line => visual_line_selection(&text, state.anchor_line, state.head_line),
        VisualKind::Block => visual_block_selection(&text, state),
        VisualKind::Char => return,
    };
    doc.set_selection(view.id, selection);
    set_visual_state(Some(state));
}

pub fn vim_visual_line(cx: &mut Context) {
    if cx.editor.mode == Mode::Select && vim_visual_kind() == Some(VisualKind::Line) {
        vim_exit_visual(cx);
        return;
    }

    let (view, doc) = current!(cx.editor);
    let text = doc.text().slice(..);
    let pos = doc.selection(view.id).primary().cursor(text);
    let line = text.char_to_line(pos).min(last_real_line(&text));
    let state = VisualState {
        kind: VisualKind::Line,
        anchor_line: line,
        anchor_col: 0,
        head_line: line,
        head_col: 0,
    };
    let selection = visual_line_selection(&text, line, line);
    doc.set_selection(view.id, selection);
    cx.editor.mode = Mode::Select;
    set_visual_state(Some(state));
}

pub fn vim_visual_block(cx: &mut Context) {
    if cx.editor.mode == Mode::Select && vim_visual_kind() == Some(VisualKind::Block) {
        vim_exit_visual(cx);
        return;
    }

    let (view, doc) = current!(cx.editor);
    let text = doc.text().slice(..);
    let pos = doc.selection(view.id).primary().cursor(text);
    let line = text.char_to_line(pos).min(last_real_line(&text));
    let line_start = text.line_to_char(line);
    let content_len = line_end_char_index(&text, line).saturating_sub(line_start);
    let col = pos
        .saturating_sub(line_start)
        .min(content_len.saturating_sub(1));
    let state = VisualState {
        kind: VisualKind::Block,
        anchor_line: line,
        anchor_col: col,
        head_line: line,
        head_col: col,
    };
    let selection = visual_block_selection(&text, state);
    doc.set_selection(view.id, selection);
    cx.editor.mode = Mode::Select;
    set_visual_state(Some(state));
}

pub fn vim_exit_visual(cx: &mut Context) {
    vim_finish_visual_mode(cx.editor);
    cx.editor.mode = Mode::Normal;
}

fn vim_last_visual_line(cx: &Context) -> usize {
    let (_, doc) = current_ref!(cx.editor);
    let text = doc.text().slice(..);
    last_real_line(&text)
}

fn vim_visual_line_content_len(cx: &Context, line: usize) -> usize {
    let (_, doc) = current_ref!(cx.editor);
    let text = doc.text().slice(..);
    let line = line.min(last_real_line(&text));
    let line_start = text.line_to_char(line);
    line_end_char_index(&text, line).saturating_sub(line_start)
}

fn vim_visual_vertical(cx: &mut Context, down: bool) {
    match vim_visual_kind() {
        Some(VisualKind::Line) | Some(VisualKind::Block) => {
            let Some(mut state) = vim_visual_state() else {
                return;
            };
            let last = vim_last_visual_line(cx);
            state.head_line = if down {
                state.head_line.saturating_add(cx.count()).min(last)
            } else {
                state.head_line.saturating_sub(cx.count())
            };
            apply_visual_state(cx, state);
        }
        _ => {
            if down {
                super::extend_visual_line_down(cx);
            } else {
                super::extend_visual_line_up(cx);
            }
        }
    }
}

pub fn vim_visual_down(cx: &mut Context) {
    vim_visual_vertical(cx, true);
}

pub fn vim_visual_up(cx: &mut Context) {
    vim_visual_vertical(cx, false);
}

pub fn vim_visual_left(cx: &mut Context) {
    match vim_visual_kind() {
        Some(VisualKind::Block) => {
            let Some(mut state) = vim_visual_state() else {
                return;
            };
            if state.head_col >= VIM_EOL_COL {
                let content_len = vim_visual_line_content_len(cx, state.head_line);
                state.head_col = content_len.saturating_sub(1).saturating_sub(cx.count());
            } else {
                state.head_col = state.head_col.saturating_sub(cx.count());
            }
            apply_visual_state(cx, state);
        }
        Some(VisualKind::Line) => {}
        _ => super::extend_char_left(cx),
    }
}

pub fn vim_visual_right(cx: &mut Context) {
    match vim_visual_kind() {
        Some(VisualKind::Block) => {
            let Some(mut state) = vim_visual_state() else {
                return;
            };
            let content_len = vim_visual_line_content_len(cx, state.head_line);
            let max_col = content_len.saturating_sub(1);
            state.head_col = state.head_col.saturating_add(cx.count()).min(max_col);
            apply_visual_state(cx, state);
        }
        Some(VisualKind::Line) => {}
        _ => super::extend_char_right(cx),
    }
}

pub fn vim_visual_line_start(cx: &mut Context) {
    match vim_visual_kind() {
        Some(VisualKind::Block) => {
            let Some(mut state) = vim_visual_state() else {
                return;
            };
            state.head_col = 0;
            apply_visual_state(cx, state);
        }
        Some(VisualKind::Line) => {}
        _ => super::extend_to_line_start(cx),
    }
}

pub fn vim_visual_first_nonwhitespace(cx: &mut Context) {
    match vim_visual_kind() {
        Some(VisualKind::Block) => {
            let Some(mut state) = vim_visual_state() else {
                return;
            };
            let offset = {
                let (_, doc) = current_ref!(cx.editor);
                let text = doc.text().slice(..);
                let line = state.head_line.min(last_real_line(&text));
                text.line(line).first_non_whitespace_char().unwrap_or(0)
            };
            state.head_col = offset;
            apply_visual_state(cx, state);
        }
        Some(VisualKind::Line) => {}
        _ => super::extend_to_first_nonwhitespace(cx),
    }
}

pub fn vim_visual_line_end(cx: &mut Context) {
    match vim_visual_kind() {
        Some(VisualKind::Block) => {
            let Some(mut state) = vim_visual_state() else {
                return;
            };
            // In Vim, `$` in blockwise visual mode selects to the end of each
            // line ("end of line" is a special column, not the current line's
            // last character).
            state.head_col = VIM_EOL_COL;
            apply_visual_state(cx, state);
        }
        Some(VisualKind::Line) => {}
        _ => super::extend_to_line_end(cx),
    }
}

pub fn vim_visual_first_line(cx: &mut Context) {
    match vim_visual_kind() {
        Some(VisualKind::Line) | Some(VisualKind::Block) => {
            let Some(mut state) = vim_visual_state() else {
                return;
            };
            state.head_line = 0;
            apply_visual_state(cx, state);
        }
        _ => super::extend_to_file_start(cx),
    }
}

pub fn vim_visual_last_line(cx: &mut Context) {
    match vim_visual_kind() {
        Some(VisualKind::Line) | Some(VisualKind::Block) => {
            let Some(mut state) = vim_visual_state() else {
                return;
            };
            state.head_line = vim_last_visual_line(cx);
            apply_visual_state(cx, state);
        }
        _ => super::extend_to_last_line(cx),
    }
}

fn vim_visual_word_impl(
    cx: &mut Context,
    char_cmd: fn(&mut Context),
    move_fn: fn(RopeSlice, Range, usize) -> Range,
    is_end: bool,
) {
    match vim_visual_kind() {
        Some(VisualKind::Line) | Some(VisualKind::Block) => {
            let Some(mut state) = vim_visual_state() else {
                return;
            };
            let count = cx.count();
            let (new_line, new_col) = {
                let (_, doc) = current_ref!(cx.editor);
                let text = doc.text().slice(..);
                let line = state.head_line.min(last_real_line(&text));
                let line_start = text.line_to_char(line);
                let content_len = line_end_char_index(&text, line).saturating_sub(line_start);
                let col = state
                    .head_col
                    .min(content_len.saturating_sub(1))
                    .min(content_len);
                let pos = line_start + col;
                let range = move_fn(text, Range::point(pos), count);
                // Helix word motions return a selection from the old position
                // to the destination. `head` is the destination for `w`/`b`
                // style motions, while `e` style motions put the cursor on the
                // last character of the result selection.
                let new_pos = if is_end {
                    range.cursor(text)
                } else {
                    range.head
                }
                .min(text.len_chars().saturating_sub(1));
                let new_line = text.char_to_line(new_pos);
                let new_col = new_pos.saturating_sub(text.line_to_char(new_line));
                (new_line, new_col)
            };
            state.head_line = new_line;
            if state.kind == VisualKind::Block {
                state.head_col = new_col;
            }
            apply_visual_state(cx, state);
        }
        _ => char_cmd(cx),
    }
}

pub fn vim_visual_word_next_start(cx: &mut Context) {
    vim_visual_word_impl(
        cx,
        super::extend_next_word_start,
        movement::move_next_word_start,
        false,
    );
}

pub fn vim_visual_word_prev_start(cx: &mut Context) {
    vim_visual_word_impl(
        cx,
        super::extend_prev_word_start,
        movement::move_prev_word_start,
        false,
    );
}

pub fn vim_visual_word_next_end(cx: &mut Context) {
    vim_visual_word_impl(
        cx,
        super::extend_next_word_end,
        movement::move_next_word_end,
        true,
    );
}

pub fn vim_visual_word_next_long_start(cx: &mut Context) {
    vim_visual_word_impl(
        cx,
        super::extend_next_long_word_start,
        movement::move_next_long_word_start,
        false,
    );
}

pub fn vim_visual_word_prev_long_start(cx: &mut Context) {
    vim_visual_word_impl(
        cx,
        super::extend_prev_long_word_start,
        movement::move_prev_long_word_start,
        false,
    );
}

pub fn vim_visual_word_next_long_end(cx: &mut Context) {
    vim_visual_word_impl(
        cx,
        super::extend_next_long_word_end,
        movement::move_next_long_word_end,
        true,
    );
}

fn vim_visual_cursor_selection_insert(cx: &mut Context, start: bool) {
    // vim-multiple-cursors style: a word selected with `<C-n>` can be
    // inserted before/after at every cursor with `I`/`A`. For a normal
    // visual selection keep Helix's line-start/line-end insert behaviour.
    let multi_word = {
        let (view, doc) = current_ref!(cx.editor);
        let selection = doc.selection(view.id);
        selection.len() > 1 && selection.iter().all(|range| range.len() > 1)
    };
    if !multi_word {
        if start {
            super::insert_at_line_start(cx);
        } else {
            super::insert_at_line_end(cx);
        }
        return;
    }

    let (view, doc) = current!(cx.editor);
    let selection = doc.selection(view.id).clone();
    let ranges: SmallVec<[Range; 1]> = selection
        .iter()
        .map(|range| Range::point(if start { range.from() } else { range.to() }))
        .collect();
    let primary = selection.primary_index().min(ranges.len() - 1);
    doc.set_selection(view.id, Selection::new(ranges, primary));
    cx.editor.mode = Mode::Insert;
    vim_clear_visual_state();
}

pub fn vim_visual_block_insert(cx: &mut Context) {
    match vim_visual_kind() {
        Some(VisualKind::Block) => {}
        Some(VisualKind::Char) | Some(VisualKind::Line) => {
            vim_visual_cursor_selection_insert(cx, true);
            return;
        }
        None => return,
    }
    let Some(state) = vim_visual_state() else {
        return;
    };
    let (view, doc) = current!(cx.editor);
    let text = doc.text().slice(..);
    let last = last_real_line(&text);
    let min_line = state.anchor_line.min(state.head_line).min(last);
    let max_line = state.anchor_line.max(state.head_line).min(last);
    let min_col = state.anchor_col.min(state.head_col);
    let mut ranges: SmallVec<[Range; 1]> = SmallVec::new();
    for line in min_line..=max_line {
        let line_start = text.line_to_char(line);
        let content_len = line_end_char_index(&text, line).saturating_sub(line_start);
        ranges.push(Range::point(line_start + min_col.min(content_len)));
    }
    let primary = state
        .head_line
        .saturating_sub(min_line)
        .min(ranges.len() - 1);
    let selection = Selection::new(ranges, primary);
    doc.set_selection(view.id, selection);
    cx.editor.mode = Mode::Insert;
    vim_clear_visual_state();
}

pub fn vim_visual_block_append(cx: &mut Context) {
    match vim_visual_kind() {
        Some(VisualKind::Block) => {}
        Some(VisualKind::Char) | Some(VisualKind::Line) => {
            vim_visual_cursor_selection_insert(cx, false);
            return;
        }
        None => return,
    }
    let Some(state) = vim_visual_state() else {
        return;
    };
    let (view, doc) = current!(cx.editor);
    let text = doc.text().slice(..);
    let last = last_real_line(&text);
    let min_line = state.anchor_line.min(state.head_line).min(last);
    let max_line = state.anchor_line.max(state.head_line).min(last);
    let max_col = state.anchor_col.max(state.head_col);
    let mut ranges: SmallVec<[Range; 1]> = SmallVec::new();
    for line in min_line..=max_line {
        let line_start = text.line_to_char(line);
        let content_len = line_end_char_index(&text, line).saturating_sub(line_start);
        ranges.push(Range::point(line_start + (max_col + 1).min(content_len)));
    }
    let primary = state
        .head_line
        .saturating_sub(min_line)
        .min(ranges.len() - 1);
    let selection = Selection::new(ranges, primary);
    doc.set_selection(view.id, selection);
    cx.editor.mode = Mode::Insert;
    vim_clear_visual_state();
}

fn vim_word_under_cursor(text: RopeSlice, pos: usize) -> Option<(usize, usize)> {
    if text.len_chars() == 0 {
        return None;
    }
    let len = text.len_chars();
    let pos = pos.min(len - 1);
    let is_word = |i: usize| text.get_char(i).is_some_and(char_is_word);
    if !is_word(pos) {
        return None;
    }
    let mut start = pos;
    while start > 0 && is_word(start - 1) {
        start -= 1;
    }
    let mut end = pos + 1;
    while end < len && is_word(end) {
        end += 1;
    }
    Some((start, end))
}

fn vim_occurrence_regex(selection_text: &str) -> String {
    let whole_word = !selection_text.is_empty() && selection_text.chars().all(char_is_word);
    let escaped = helix_core::regex::escape(selection_text);
    if whole_word {
        format!(r"\b{escaped}\b")
    } else {
        escaped
    }
}

fn vim_find_occurrences(text: RopeSlice, pattern: &str) -> Vec<(usize, usize)> {
    let Ok(regex) = helix_core::regex::Regex::new(pattern) else {
        return Vec::new();
    };
    let full = text.to_string();
    regex
        .find_iter(&full)
        .map(|m| (text.byte_to_char(m.start()), text.byte_to_char(m.end())))
        .collect()
}

/// Vim-multiple-cursors style `<C-n>`: select the word under the cursor, or
/// add the next occurrence of the current selection.
pub fn vim_add_cursor_next(cx: &mut Context) {
    let (view, doc) = current!(cx.editor);
    let text = doc.text().slice(..);
    let selection = doc.selection(view.id).clone();
    let primary = selection.primary();
    let initial_word =
        cx.editor.mode == Mode::Normal || (selection.len() == 1 && primary.len() <= 1);

    if initial_word {
        let Some((start, end)) = vim_word_under_cursor(text, primary.from()) else {
            return;
        };
        let anchor_line = text.char_to_line(start);
        let head_line = text.char_to_line(end);
        let anchor_col = start - text.line_to_char(anchor_line);
        let head_col = end - text.line_to_char(head_line);
        doc.set_selection(view.id, Selection::single(start, end));
        cx.editor.mode = Mode::Select;
        set_vim_multi_cursor(true);
        set_visual_state(Some(VisualState {
            kind: VisualKind::Char,
            anchor_line,
            anchor_col,
            head_line,
            head_col,
        }));
        return;
    }

    let base = primary.fragment(text).to_string();
    if base.is_empty() {
        return;
    }
    let pattern = vim_occurrence_regex(&base);
    let matches = vim_find_occurrences(text, &pattern);
    let selected: Vec<(usize, usize)> = selection
        .iter()
        .map(|range| (range.from(), range.to()))
        .collect();
    let after = selection.iter().map(|range| range.to()).max().unwrap_or(0);
    let next = matches
        .iter()
        .copied()
        .find(|(start, _)| {
            *start >= after
                && !selected
                    .iter()
                    .any(|(selected_start, _)| selected_start == start)
        })
        .or_else(|| {
            matches.iter().copied().find(|(start, _)| {
                !selected
                    .iter()
                    .any(|(selected_start, _)| selected_start == start)
            })
        });
    if let Some((start, end)) = next {
        let new_selection = selection.push(Range::new(start, end));
        doc.set_selection(view.id, new_selection);
        set_vim_multi_cursor(true);
    }
}

/// Vim-multiple-cursors style `<C-p>`: remove the primary selection and make
/// the previous selection primary again.
pub fn vim_add_cursor_prev(cx: &mut Context) {
    let (view, doc) = current!(cx.editor);
    let selection = doc.selection(view.id).clone();
    if selection.len() <= 1 {
        return;
    }
    let primary_idx = selection.primary_index();
    let ranges: SmallVec<[Range; 1]> = selection
        .iter()
        .copied()
        .enumerate()
        .filter(|(index, _)| *index != primary_idx)
        .map(|(_, range)| range)
        .collect();
    let len = ranges.len();
    let new_primary = if primary_idx == 0 {
        len - 1
    } else {
        (primary_idx - 1).min(len - 1)
    };
    doc.set_selection(view.id, Selection::new(ranges, new_primary));
}

/// Vim-multiple-cursors style `<C-x>`: skip the current match and select the
/// next one instead.
pub fn vim_skip_cursor(cx: &mut Context) {
    let (view, doc) = current!(cx.editor);
    let text = doc.text().slice(..);
    let selection = doc.selection(view.id).clone();
    if selection.len() <= 1 {
        return;
    }
    let primary_idx = selection.primary_index();
    let primary = selection.primary();
    let base = primary.fragment(text).to_string();
    if base.is_empty() {
        return;
    }
    let pattern = vim_occurrence_regex(&base);
    let matches = vim_find_occurrences(text, &pattern);
    let remaining: SmallVec<[Range; 1]> = selection
        .iter()
        .copied()
        .enumerate()
        .filter(|(index, _)| *index != primary_idx)
        .map(|(_, range)| range)
        .collect();
    let remaining_ranges: Vec<(usize, usize)> = remaining
        .iter()
        .map(|range| (range.from(), range.to()))
        .collect();
    let after = primary.to();
    let next = matches
        .iter()
        .copied()
        .find(|(start, _)| {
            *start >= after
                && !remaining_ranges
                    .iter()
                    .any(|(selected_start, _)| selected_start == start)
        })
        .or_else(|| {
            matches.iter().copied().find(|(start, _)| {
                !remaining_ranges
                    .iter()
                    .any(|(selected_start, _)| selected_start == start)
            })
        });

    let remaining_selection = Selection::new(
        remaining,
        primary_idx.min(remaining_ranges.len().saturating_sub(1)),
    );
    let new_selection = match next {
        Some((start, end)) => remaining_selection.push(Range::new(start, end)),
        None => remaining_selection,
    };
    doc.set_selection(view.id, new_selection);
}

fn vim_span(
    text: RopeSlice,
    line_start: usize,
    line_end: usize,
    idx: usize,
    pred: impl Fn(char) -> bool,
) -> (usize, usize) {
    let mut start = idx;
    while start > line_start && pred(text.char(start - 1)) {
        start -= 1;
    }
    let mut end = idx + 1;
    while end < line_end && pred(text.char(end)) {
        end += 1;
    }
    (start, end)
}

/// Find the word used by Vim's `*`/`#`: first keyword under the cursor, then
/// the next keyword on the line, then the non-blank (symbol) word under the
/// cursor, then the next non-blank word on the line.
/// Returns `(start, end, is_keyword)`.
fn vim_word_for_search(text: RopeSlice, cursor: usize) -> Option<(usize, usize, bool)> {
    if text.len_chars() == 0 {
        return None;
    }
    let cursor = cursor.min(text.len_chars() - 1);
    let line = text.char_to_line(cursor);
    let line_start = text.line_to_char(line);
    let line_end = line_end_char_index(&text, line).max(line_start);
    if line_start == line_end {
        return None;
    }
    let cursor = cursor.min(line_end - 1);

    // 1. Keyword under the cursor.
    if char_is_word(text.char(cursor)) {
        let (start, end) = vim_span(text, line_start, line_end, cursor, char_is_word);
        return Some((start, end, true));
    }

    // 2. First keyword after the cursor in the current line.
    if let Some(idx) = ((cursor + 1).min(line_end)..line_end).find(|&i| char_is_word(text.char(i)))
    {
        let (start, end) = vim_span(text, line_start, line_end, idx, char_is_word);
        return Some((start, end, true));
    }

    // 3. Non-blank (symbol) word under the cursor.
    if !text.char(cursor).is_whitespace() {
        let is_symbol = |ch: char| !ch.is_whitespace() && !char_is_word(ch);
        let (start, end) = vim_span(text, line_start, line_end, cursor, is_symbol);
        return Some((start, end, false));
    }

    // 4. First non-blank word after the cursor in the current line.
    if let Some(idx) =
        ((cursor + 1).min(line_end)..line_end).find(|&i| !text.char(i).is_whitespace())
    {
        let is_symbol = |ch: char| !ch.is_whitespace() && !char_is_word(ch);
        let (start, end) = vim_span(text, line_start, line_end, idx, is_symbol);
        return Some((start, end, false));
    }

    None
}

fn vim_build_search_regex(pattern: &str, is_crlf: bool) -> Result<rope::Regex, String> {
    rope::RegexBuilder::new()
        .syntax(rope::Config::new().multi_line(true).crlf(is_crlf))
        .build(pattern)
        .map_err(|err| format!("Invalid regex: {err}"))
}

pub fn vim_search_word_forward(cx: &mut Context) {
    vim_search_word(cx, Direction::Forward);
}

pub fn vim_search_word_backward(cx: &mut Context) {
    vim_search_word(cx, Direction::Backward);
}

fn vim_search_word(cx: &mut Context, direction: Direction) {
    let count = cx.count();
    let (word, is_keyword, is_crlf) = {
        let (view, doc) = current_ref!(cx.editor);
        let text = doc.text().slice(..);
        let cursor = doc.selection(view.id).primary().cursor(text);
        let Some((start, end, is_keyword)) = vim_word_for_search(text, cursor) else {
            cx.editor.set_error("No word under cursor");
            return;
        };
        (
            text.slice(start..end).to_string(),
            is_keyword,
            doc.line_ending == helix_core::LineEnding::Crlf,
        )
    };

    let escaped = regex::escape(&word);
    let mut pattern = if is_keyword {
        format!("\\b{escaped}\\b")
    } else {
        escaped
    };
    let config = cx.editor.config();
    let scrolloff = config.scrolloff;
    let wrap_around = config.search.wrap_around;
    // Vim's `*`/`#` use 'ignorecase' and ignore 'smartcase'; Helix has a
    // single smart-case option, so use it as the case-insensitive switch here.
    if config.search.smart_case {
        pattern = format!("(?i){pattern}");
    }
    let regex = match vim_build_search_regex(&pattern, is_crlf) {
        Ok(regex) => regex,
        Err(err) => {
            cx.editor.set_error(err);
            return;
        }
    };

    // Keep `*`/`#` out of the `/` register; `n`/`N` use this pattern instead.
    cx.editor.vim_search_pattern = Some(pattern.clone());
    cx.editor.search_highlight = Some(pattern);
    for _ in 0..count {
        super::search_impl(
            cx.editor,
            &regex,
            Movement::Move,
            direction,
            scrolloff,
            wrap_around,
            false,
        );
    }
}

pub fn vim_search_next(cx: &mut Context) {
    vim_search_repeat(cx, Direction::Forward);
}

pub fn vim_search_prev(cx: &mut Context) {
    vim_search_repeat(cx, Direction::Backward);
}

fn vim_search_repeat(cx: &mut Context, direction: Direction) {
    let Some(pattern) = cx.editor.vim_search_pattern.clone() else {
        super::search_next_or_prev_impl(cx, Movement::Move, direction);
        return;
    };
    let count = cx.count();
    let config = cx.editor.config();
    let scrolloff = config.scrolloff;
    let wrap_around = config.search.wrap_around;
    let is_crlf = doc!(cx.editor).line_ending == helix_core::LineEnding::Crlf;
    let regex = match vim_build_search_regex(&pattern, is_crlf) {
        Ok(regex) => regex,
        Err(err) => {
            cx.editor.set_error(err);
            return;
        }
    };
    cx.editor.search_highlight = Some(pattern);
    for _ in 0..count {
        super::search_impl(
            cx.editor,
            &regex,
            Movement::Move,
            direction,
            scrolloff,
            wrap_around,
            true,
        );
    }
}

#[derive(Clone, Copy)]
enum VimWordMotion {
    NextStart,
    NextEnd,
    PrevStart,
    PrevEnd,
    NextLongStart,
    NextLongEnd,
    PrevLongStart,
    PrevLongEnd,
}

impl VimWordMotion {
    fn big_word(self) -> bool {
        matches!(
            self,
            VimWordMotion::NextLongStart
                | VimWordMotion::NextLongEnd
                | VimWordMotion::PrevLongStart
                | VimWordMotion::PrevLongEnd
        )
    }
}

fn vim_word_char_class(ch: char, big_word: bool) -> u8 {
    if ch.is_whitespace() {
        0
    } else if big_word || char_is_word(ch) {
        1
    } else {
        2
    }
}

/// Vim's `w`/`e`/`b`/`ge` and WORD variants move a single cursor position;
/// they do not leave a Helix-style selected span.
fn vim_move_word(cx: &mut Context, motion: VimWordMotion) {
    let count = cx.count();
    let big_word = motion.big_word();
    let (view, doc) = current!(cx.editor);
    let text = doc.text().slice(..);
    let len = text.len_chars();
    if len == 0 {
        return;
    }
    let class = |i: usize| vim_word_char_class(text.char(i), big_word);
    let selection = doc.selection(view.id).clone().transform(|range| {
        let mut pos = range.cursor(text).min(len - 1);
        for _ in 0..count {
            match motion {
                VimWordMotion::NextStart | VimWordMotion::NextLongStart => {
                    let start = pos;
                    let mut i = pos;
                    if class(i) != 0 {
                        let cls = class(i);
                        while i + 1 < len && class(i + 1) == cls {
                            i += 1;
                        }
                    }
                    while i + 1 < len && class(i + 1) == 0 {
                        i += 1;
                    }
                    if i + 1 < len {
                        pos = i + 1;
                    } else {
                        let mut j = i;
                        while j > 0 && class(j) == 0 {
                            j -= 1;
                        }
                        if class(j) != 0 && j >= start {
                            pos = j;
                        } else {
                            break;
                        }
                    }
                }
                VimWordMotion::NextEnd | VimWordMotion::NextLongEnd => {
                    let mut i = pos;
                    if class(i) != 0 {
                        let cls = class(i);
                        if i + 1 < len && class(i + 1) == cls {
                            while i + 1 < len && class(i + 1) == cls {
                                i += 1;
                            }
                            pos = i;
                            continue;
                        }
                    }
                    let mut j = i + 1;
                    while j < len && class(j) == 0 {
                        j += 1;
                    }
                    if j >= len {
                        break;
                    }
                    let cls = class(j);
                    while j + 1 < len && class(j + 1) == cls {
                        j += 1;
                    }
                    pos = j;
                }
                VimWordMotion::PrevStart | VimWordMotion::PrevLongStart => {
                    if pos == 0 {
                        break;
                    }
                    let mut i = pos - 1;
                    while i > 0 && class(i) == 0 {
                        i -= 1;
                    }
                    if class(i) == 0 {
                        pos = 0;
                        break;
                    }
                    let cls = class(i);
                    while i > 0 && class(i - 1) == cls {
                        i -= 1;
                    }
                    pos = i;
                }
                VimWordMotion::PrevEnd | VimWordMotion::PrevLongEnd => {
                    if pos == 0 {
                        break;
                    }
                    let mut i = pos;
                    if class(i) != 0 {
                        let cls = class(i);
                        while i > 0 && class(i - 1) == cls {
                            i -= 1;
                        }
                    }
                    let mut j = i;
                    let mut found = None;
                    while j > 0 {
                        j -= 1;
                        if class(j) != 0 {
                            found = Some(j);
                            break;
                        }
                    }
                    match found {
                        Some(target) => pos = target,
                        None => {
                            if class(pos) != 0 {
                                let cls = class(pos);
                                let mut k = pos;
                                while k > 0 && class(k - 1) == cls {
                                    k -= 1;
                                }
                                pos = k;
                            }
                            break;
                        }
                    }
                }
            }
        }
        Range::point(pos)
    });
    doc.set_selection(view.id, selection);
}

pub fn vim_move_word_next_start(cx: &mut Context) {
    vim_move_word(cx, VimWordMotion::NextStart);
}
pub fn vim_move_word_next_end(cx: &mut Context) {
    vim_move_word(cx, VimWordMotion::NextEnd);
}
pub fn vim_move_word_prev_start(cx: &mut Context) {
    vim_move_word(cx, VimWordMotion::PrevStart);
}
pub fn vim_move_word_prev_end(cx: &mut Context) {
    vim_move_word(cx, VimWordMotion::PrevEnd);
}
pub fn vim_move_word_next_long_start(cx: &mut Context) {
    vim_move_word(cx, VimWordMotion::NextLongStart);
}
pub fn vim_move_word_next_long_end(cx: &mut Context) {
    vim_move_word(cx, VimWordMotion::NextLongEnd);
}
pub fn vim_move_word_prev_long_start(cx: &mut Context) {
    vim_move_word(cx, VimWordMotion::PrevLongStart);
}
pub fn vim_move_word_prev_long_end(cx: &mut Context) {
    vim_move_word(cx, VimWordMotion::PrevLongEnd);
}

fn vim_find_char_line_ending(
    editor: &mut Editor,
    count: usize,
    direction: Direction,
    inclusive: bool,
) {
    let (view, doc) = current!(editor);
    let text = doc.text().slice(..);
    let selection = doc.selection(view.id).clone().transform(|range| {
        let cursor_anchor = range.cursor(text);
        let cursor_head = graphemes::next_grapheme_boundary(text, cursor_anchor);
        let cursor_line = range.cursor_line(text);
        let pos = match direction {
            Direction::Forward => {
                let line_end = line_end_char_index(&text, cursor_line);
                let on_edge = if inclusive {
                    line_end == cursor_anchor
                } else {
                    line_end == cursor_head || line_end == cursor_anchor
                };
                let line = cursor_line + count - 1 + on_edge as usize;
                if line >= text.len_lines() - 1 {
                    return range;
                }
                line_end_char_index(&text, line) - !inclusive as usize
            }
            Direction::Backward => {
                if inclusive {
                    let line = cursor_line as isize - count as isize;
                    if line < 0 {
                        return range;
                    }
                    line_end_char_index(&text, line as usize)
                } else {
                    let on_edge = text.line_to_char(cursor_line) == cursor_anchor;
                    let line = cursor_line as isize - count as isize + 1 - on_edge as isize;
                    if line <= 0 {
                        return range;
                    }
                    text.line_to_char(line as usize)
                }
            }
        };
        Range::point(pos)
    });
    doc.set_selection(view.id, selection);
}

fn vim_find_char(cx: &mut Context, direction: Direction, inclusive: bool) {
    let count = cx.count();
    cx.on_next_key(move |cx, event| {
        let motion: helix_view::editor::Motion = if event.code == KeyCode::Enter {
            Box::new(move |editor: &mut Editor| {
                vim_find_char_line_ending(editor, count, direction, inclusive);
            })
        } else if let Some(ch) = match event.code {
            KeyCode::Tab => Some('\t'),
            KeyCode::Char(ch) => Some(ch),
            _ => None,
        } {
            Box::new(move |editor: &mut Editor| {
                let (view, doc) = current!(editor);
                let text = doc.text().slice(..);
                let selection = doc.selection(view.id).clone().transform(|range| {
                    let cursor_anchor = range.cursor(text);
                    let cursor_head = graphemes::next_grapheme_boundary(text, cursor_anchor);
                    let search_start_pos = match (inclusive, direction) {
                        (true, Direction::Forward) => cursor_head,
                        (true, Direction::Backward) => cursor_anchor,
                        (false, Direction::Forward) => cursor_head + 1,
                        (false, Direction::Backward) => cursor_anchor.saturating_sub(1),
                    };
                    search::find_nth_char(count, text, ch, search_start_pos, direction)
                        .map(|pos| match (inclusive, direction) {
                            (true, Direction::Forward) => pos,
                            (true, Direction::Backward) => pos,
                            (false, Direction::Forward) => pos - 1,
                            (false, Direction::Backward) => pos + 1,
                        })
                        .map_or(range, Range::point)
                });
                doc.set_selection(view.id, selection);
            })
        } else {
            return;
        };
        cx.editor.apply_motion(motion);
    });
}

pub fn vim_find_next_char(cx: &mut Context) {
    vim_find_char(cx, Direction::Forward, true);
}
pub fn vim_find_prev_char(cx: &mut Context) {
    vim_find_char(cx, Direction::Backward, true);
}
pub fn vim_till_char(cx: &mut Context) {
    vim_find_char(cx, Direction::Forward, false);
}
pub fn vim_till_prev_char(cx: &mut Context) {
    vim_find_char(cx, Direction::Backward, false);
}

/// Collapse a multi-cursor selection to the primary cursor's position.
pub fn vim_collapse_selections(cx: &mut Context) {
    let (view, doc) = current!(cx.editor);
    if doc.selection(view.id).len() <= 1 {
        return;
    }
    let text = doc.text().slice(..);
    let pos = doc.selection(view.id).primary().cursor(text);
    doc.set_selection(view.id, Selection::point(pos));
}

/// `<C-c>`: leave visual/multi-cursor mode and collapse to the primary cursor.
pub fn vim_cancel(cx: &mut Context) {
    cx.editor.autoinfo = None;
    if cmdwin_active(cx.editor).is_some() {
        cmdwin_close(cx.editor);
        return;
    }
    take_vim_multi_cursor();
    let (view, doc) = current!(cx.editor);
    let text = doc.text().slice(..);
    let pos = doc.selection(view.id).primary().cursor(text);
    doc.set_selection(view.id, Selection::point(pos));
    cx.editor.mode = Mode::Normal;
    vim_clear_visual_state();
}

/// Vim `q{reg}`: record a macro into `{a-z}` (uppercase appends).
pub fn vim_record_macro(cx: &mut Context) {
    if let Some((reg, mut keys)) = cx.editor.macro_recording.take() {
        // Remove the `q` that ends the recording.
        keys.pop();
        let recorded = keys
            .into_iter()
            .map(|key| {
                let s = key.to_string();
                if s.chars().count() == 1 {
                    s
                } else {
                    format!("<{}>", s)
                }
            })
            .collect::<String>();
        let register = reg.to_ascii_lowercase();
        let value = if reg.is_ascii_uppercase() {
            let existing = cx
                .editor
                .registers
                .first(register, cx.editor)
                .map(|value| value.to_string())
                .unwrap_or_default();
            format!("{existing}{recorded}")
        } else {
            recorded
        };
        match cx.editor.registers.write(register, vec![value]) {
            Ok(_) => cx
                .editor
                .set_status(format!("Recorded macro to register [{register}]")),
            Err(err) => cx.editor.set_error(err.to_string()),
        }
        return;
    }

    cx.editor.autoinfo = Some(Info::new(
        "Record macro",
        &[
            ("a-z", "Record into register"),
            ("A-Z", "Append to register"),
            (":", "Open command-line history (q:)"),
            ("/", "Open search history (q/)"),
            ("?", "Open backward search history (q?)"),
        ],
    ));
    cx.on_next_key(move |cx, event| {
        cx.editor.autoinfo = None;
        let Some(ch) = event.unmodified_char() else {
            return;
        };
        match ch {
            ':' => vim_open_cmdwin(cx, CmdwinKind::Command),
            '/' => vim_open_cmdwin(cx, CmdwinKind::SearchForward),
            '?' => vim_open_cmdwin(cx, CmdwinKind::SearchBackward),
            ch if ch.is_ascii_alphabetic() => {
                cx.editor.macro_recording = Some((ch, Vec::new()));
                cx.editor.set_status(format!(
                    "Recording macro to register [{}]",
                    ch.to_ascii_lowercase()
                ));
            }
            _ => cx.editor.set_error("Macro register must be a letter"),
        }
    });
}

/// Vim `cmdwinheight` default: number of visible buffer rows.
const CMDWIN_CONTENT_HEIGHT: u16 = 7;

fn cmdwin_prefix_char(kind: CmdwinKind) -> char {
    match kind {
        CmdwinKind::Command => ':',
        CmdwinKind::SearchForward => '/',
        CmdwinKind::SearchBackward => '?',
    }
}

/// Return the active command-line window state, clearing stale state if its
/// scratch document or view was closed externally (for example `:bc` or
/// closing the split).
pub fn cmdwin_active(editor: &mut Editor) -> Option<CmdwinState> {
    let state = editor.cmdwin?;
    let valid = editor.documents.contains_key(&state.doc)
        && editor
            .tree
            .try_get(state.view)
            .is_some_and(|view| view.doc == state.doc);
    if valid {
        return Some(state);
    }

    editor.cmdwin = None;
    if editor.documents.contains_key(&state.doc)
        && !editor.tree.views().any(|(view, _)| view.doc == state.doc)
    {
        let _ = editor.close_document(state.doc, true);
    }
    if editor.tree.try_get(state.source_view).is_some() {
        editor.focus(state.source_view);
    }
    None
}

/// Open the Vim command-line window (`q:`, `q/`, `q?`).
///
/// Like Vim, this is a small (7-row) horizontal split at the bottom of the
/// whole window, spanning the full width, showing the history in a scratch
/// buffer with the command type (`:`, `/`, `?`) in the left gutter. The
/// original buffer stays visible above and keeps its cursor/scroll position.
fn vim_open_cmdwin(cx: &mut Context, kind: CmdwinKind) {
    if cmdwin_active(cx.editor).is_some() {
        cx.editor
            .set_error("E1292: Command-line window is already open");
        return;
    }

    let (source_view, source_doc) = {
        let view = view!(cx.editor);
        (view.id, view.doc)
    };
    let register = match kind {
        CmdwinKind::Command => ':',
        CmdwinKind::SearchForward | CmdwinKind::SearchBackward => '/',
    };
    let mut history: Vec<String> = cx
        .editor
        .registers
        .read(register, cx.editor)
        .into_iter()
        .flatten()
        .map(|value| value.into_owned())
        .collect();
    // `Registers::read` yields newest first; the window shows oldest first.
    history.reverse();
    // Vim appends an empty last line for the command currently being typed.
    history.push(String::new());

    let doc_id = cx
        .editor
        .new_scratch_document(Rope::from(history.join("\n")));
    doc_mut!(cx.editor, &doc_id).is_cmdwin = true;

    let gutters = cx.editor.config().gutters.clone();
    let mut view = View::new(doc_id, gutters);
    // Vim's command-line window shows line numbers (relative to the cursor
    // line when `line-number = "relative"`, and this window always uses
    // relative numbering for non-current lines) without diagnostics/diff.
    view.gutters.layout = vec![
        helix_view::editor::GutterType::Spacer,
        helix_view::editor::GutterType::LineNumbers,
        helix_view::editor::GutterType::Spacer,
    ];
    view.cmdwin_prefix = Some(cmdwin_prefix_char(kind));
    // +1 row for Helix's per-view statusline so the text area is 7 rows.
    view.fixed_height = Some(CMDWIN_CONTENT_HEIGHT + 1);
    let cmdwin_view = cx.editor.tree.split_bottom(view);

    {
        let doc = doc_mut!(cx.editor, &doc_id);
        doc.ensure_view_init(cmdwin_view);
        let text = doc.text().slice(..);
        let last_line = text.len_lines().saturating_sub(1);
        let pos = text.line_to_char(last_line);
        doc.set_selection(cmdwin_view, Selection::point(pos));
    }

    cx.editor.cmdwin = Some(CmdwinState {
        doc: doc_id,
        view: cmdwin_view,
        source_doc,
        source_view,
        kind,
    });
    cx.editor.focus(cmdwin_view);
    cx.editor.mode = Mode::Normal;
    let scrolloff = cx.editor.config().scrolloff;
    let (view, doc) = current!(cx.editor);
    view.ensure_cursor_in_view(doc, scrolloff);
}

/// Close the command-line window split and delete its scratch buffer, leaving
/// the original buffer/view focused.
fn finish_cmdwin(editor: &mut Editor, state: CmdwinState) {
    if editor.tree.try_get(state.view).is_some() {
        editor.close(state.view);
    }
    if editor.documents.contains_key(&state.doc) {
        let _ = editor.close_document(state.doc, true);
    }
    if editor.tree.try_get(state.source_view).is_some() {
        editor.focus(state.source_view);
    }
    editor.mode = Mode::Normal;
}

/// Close the command-line window without executing anything.
pub fn cmdwin_close(editor: &mut Editor) {
    if let Some(state) = cmdwin_active(editor) {
        editor.cmdwin = None;
        finish_cmdwin(editor, state);
    }
}

/// Close the command-line window (`<Esc>`/`<C-c>` while in it).
pub fn vim_cmdwin_cancel(cx: &mut Context) {
    cx.editor.autoinfo = None;
    cmdwin_close(cx.editor);
    vim_clear_visual_state();
}

fn cmdwin_current_line(editor: &Editor, state: CmdwinState) -> Option<(String, CmdwinKind)> {
    let doc = editor.documents.get(&state.doc)?;
    let text = doc.text().slice(..);
    let pos = doc.selection(state.view).primary().cursor(text);
    let line = text.line(text.char_to_line(pos));
    let line = line
        .chars()
        .collect::<String>()
        .trim_end_matches(['\r', '\n'])
        .to_string();
    Some((line, state.kind))
}

/// Execute the line under the cursor in `q:`/`q/`/`q?`.
pub fn vim_cmdwin_execute(cx: &mut Context) {
    let Some(state) = cmdwin_active(cx.editor) else {
        return;
    };
    let Some((line, kind)) = cmdwin_current_line(cx.editor, state) else {
        return;
    };

    cx.editor.cmdwin = None;
    finish_cmdwin(cx.editor, state);

    match kind {
        CmdwinKind::Command => {
            if line.trim().is_empty() {
                return;
            }
            let is_last =
                cx.editor.registers.first(':', cx.editor).as_deref() == Some(line.as_str());
            if !is_last {
                let _ = cx.editor.registers.push(':', line.clone());
            }
            let mut cx = crate::compositor::Context {
                editor: cx.editor,
                jobs: cx.jobs,
                scroll: None,
            };
            if let Err(err) =
                super::typed::execute_command_line(&mut cx, &line, crate::ui::PromptEvent::Validate)
            {
                cx.editor.set_error(err.to_string());
            }
        }
        CmdwinKind::SearchForward | CmdwinKind::SearchBackward => {
            if line.is_empty() {
                return;
            }
            let is_last =
                cx.editor.registers.first('/', cx.editor).as_deref() == Some(line.as_str());
            if !is_last {
                let _ = cx.editor.registers.push('/', line.clone());
            }
            cx.editor.registers.last_search_register = '/';
            let config = cx.editor.config();
            let scrolloff = config.scrolloff;
            let wrap_around = config.search.wrap_around;
            let case_insensitive =
                config.search.smart_case && !line.chars().any(char::is_uppercase);
            let vim_pattern = if case_insensitive {
                format!("(?i){line}")
            } else {
                line.clone()
            };
            let is_crlf = doc!(cx.editor).line_ending == LineEnding::Crlf;
            let regex = match vim_build_search_regex(&vim_pattern, is_crlf) {
                Ok(regex) => regex,
                Err(err) => {
                    cx.editor.set_error(err);
                    return;
                }
            };
            cx.editor.search_highlight = Some(line);
            cx.editor.vim_search_pattern = Some(vim_pattern);
            let direction = match kind {
                CmdwinKind::SearchForward => Direction::Forward,
                CmdwinKind::SearchBackward => Direction::Backward,
                CmdwinKind::Command => unreachable!(),
            };
            super::search_impl(
                cx.editor,
                &regex,
                Movement::Move,
                direction,
                scrolloff,
                wrap_around,
                true,
            );
        }
    }
}

/// Insert-mode `<Enter>`: accept the command-line window line, otherwise
/// behave like a normal newline.
pub fn vim_insert_enter(cx: &mut Context) {
    if cmdwin_active(cx.editor).is_some() {
        vim_cmdwin_execute(cx);
    } else {
        super::insert::insert_newline(cx);
    }
}

/// Vim `@{reg}` / `@@`: replay a recorded macro.
pub fn vim_replay_macro(cx: &mut Context) {
    let count = cx.count;
    cx.editor.autoinfo = Some(Info::new(
        "Play macro",
        &[("a-z", "Play register"), ("@", "Repeat last macro")],
    ));
    cx.on_next_key(move |cx, event| {
        cx.editor.autoinfo = None;
        let Some(ch) = event.unmodified_char() else {
            return;
        };
        let reg = if ch == '@' {
            LAST_MACRO_REGISTER.with(|cell| cell.get()).unwrap_or('@')
        } else if ch.is_ascii_alphabetic() {
            ch.to_ascii_lowercase()
        } else {
            ch
        };
        LAST_MACRO_REGISTER.with(|cell| cell.set(Some(reg)));
        cx.register = Some(reg);
        cx.count = count;
        super::replay_macro(cx);
        cx.register = None;
        cx.count = None;
    });
}

pub fn vim_toggle_case_char(cx: &mut Context) {
    let count = cx.count().max(1);
    let (view, doc) = current!(cx.editor);
    let text = doc.text().slice(..);
    let mut ranges: SmallVec<[Range; 1]> = SmallVec::new();

    for range in doc.selection(view.id).iter() {
        let pos = range.from();
        let end = graphemes::nth_next_grapheme_boundary(text, pos, count);
        if end > pos {
            ranges.push(Range::new(pos, end));
        }
    }

    if ranges.is_empty() {
        return;
    }

    let selection = Selection::new(ranges, 0);
    doc.set_selection(view.id, selection);
    cx.count = None;
    vim_set_last_change(VimRepeat::ToggleCaseChar { count });
    super::switch_case(cx);
}

fn vim_start_operator(cx: &mut Context, op: VimOp) {
    let state = VimState {
        op,
        count: cx.count().max(1),
        extra_count: 0,
        extra_digits: false,
        explicit_count: cx.count.is_some(),
        register: cx.register,
    };
    vim_wait(cx, state, VimStage::Motion);
}

fn vim_apply_fixed(cx: &mut Context, op: VimOp, motion: VimMotion) {
    let state = VimState {
        op,
        count: cx.count().max(1),
        extra_count: 0,
        extra_digits: false,
        explicit_count: cx.count.is_some(),
        register: cx.register,
    };
    vim_execute_motion(cx, state, motion);
}

fn vim_wait(cx: &mut Context, state: VimState, stage: VimStage) {
    cx.editor.autoinfo = Some(match stage {
        VimStage::Motion => Info::new(
            format!("{} operator (motion or text object)", state.op.label()),
            &VIM_OPERATOR_HELP,
        ),
        VimStage::Goto => Info::new(
            format!("{} operator (g + motion)", state.op.label()),
            &VIM_GOTO_HELP,
        ),
        VimStage::Find { .. } => Info::new(
            format!("{} operator (find character)", state.op.label()),
            &VIM_FIND_HELP,
        ),
        VimStage::TextObject { around } => Info::new(
            format!(
                "{} operator (text object {})",
                state.op.label(),
                if around { "around" } else { "inside" }
            ),
            &VIM_TEXTOBJECT_HELP,
        ),
    });
    cx.on_next_key(move |cx, event| vim_operator_key(cx, state, stage, event));
}

fn key_word(event: KeyEvent) -> Option<char> {
    match event.code {
        KeyCode::Char(ch) => Some(ch),
        KeyCode::Tab => Some('\t'),
        KeyCode::Enter => Some('\n'),
        _ => None,
    }
}

fn vim_operator_key(cx: &mut Context, mut state: VimState, stage: VimStage, event: KeyEvent) {
    cx.editor.autoinfo = None;

    if event.code == KeyCode::Esc {
        return;
    }

    match stage {
        VimStage::Find { forward, till } => {
            let Some(ch) = key_word(event) else {
                return;
            };
            vim_execute_motion(cx, state, VimMotion::FindChar { forward, till, ch });
            return;
        }
        VimStage::TextObject { around } => {
            let Some(ch) = key_word(event) else {
                return;
            };
            vim_execute_textobject(cx, state, around, ch);
            return;
        }
        VimStage::Goto => {
            let Some(ch) = key_word(event) else {
                return;
            };
            let motion = match ch {
                'g' => VimMotion::GotoFirstLine,
                'e' => VimMotion::PrevWordEnd,
                'E' => VimMotion::PrevWORDEn,
                '_' => VimMotion::Line,
                _ => return,
            };
            vim_execute_motion(cx, state, motion);
            return;
        }
        VimStage::Motion => {}
    }

    let Some(ch) = key_word(event) else {
        return;
    };

    // Counts typed after the operator, e.g. `d2w`, `2d3w`.
    if ch.is_ascii_digit() {
        if ch == '0' && !state.extra_digits {
            vim_execute_motion(cx, state, VimMotion::LineStart);
            return;
        }
        if ch == '0' && state.extra_digits {
            state.extra_count = (state.extra_count * 10).min(100_000_000);
            vim_wait(cx, state, stage);
            return;
        }
        let d = ch.to_digit(10).unwrap() as usize;
        state.extra_count = (state.extra_count * 10 + d).min(100_000_000);
        state.extra_digits = true;
        state.explicit_count = true;
        vim_wait(cx, state, stage);
        return;
    }

    if ch == 'g' {
        vim_wait(cx, state, VimStage::Goto);
        return;
    }
    if ch == 'i' || ch == 'a' {
        vim_wait(cx, state, VimStage::TextObject { around: ch == 'a' });
        return;
    }
    if matches!(ch, 'f' | 'F' | 't' | 'T') {
        vim_wait(
            cx,
            state,
            VimStage::Find {
                forward: matches!(ch, 'f' | 't'),
                till: matches!(ch, 't' | 'T'),
            },
        );
        return;
    }

    // Doubled operator key means "current line" (with count).
    if state.op.line_key() == Some(ch) {
        let count = state.total_count();
        vim_apply_line(cx, state, count, false);
        return;
    }

    let motion = match ch {
        'w' => VimMotion::NextWordStart,
        'W' => VimMotion::NextWORDStart,
        'e' => VimMotion::NextWordEnd,
        'E' => VimMotion::NextWORDEnd,
        'b' => VimMotion::PrevWordStart,
        'B' => VimMotion::PrevWORDStart,
        'j' => VimMotion::LineDown,
        'k' => VimMotion::LineUp,
        '0' => VimMotion::LineStart,
        '^' => VimMotion::FirstNonBlank,
        '$' => VimMotion::LineEnd,
        '|' => VimMotion::GotoColumn,
        '_' => VimMotion::Line,
        'G' => VimMotion::GotoLastLine,
        '%' => VimMotion::MatchBracket,
        'H' => VimMotion::ScreenTop,
        'M' => VimMotion::ScreenCenter,
        'L' => VimMotion::ScreenBottom,
        '+' => VimMotion::LineDown,
        '-' => VimMotion::LineUp,
        _ => return,
    };
    vim_execute_motion(cx, state, motion);
}

fn vim_execute_textobject(cx: &mut Context, state: VimState, around: bool, original_ch: char) {
    let count = state.total_count();
    let objtype = if around {
        textobject::TextObject::Around
    } else {
        textobject::TextObject::Inside
    };

    // Vim text object aliases.
    let ch = vim_normalize_textobject_char(original_ch);
    if !vim_textobject_supported(ch) {
        return;
    }

    let loader = cx.editor.syn_loader.load();
    let (view, doc) = current!(cx.editor);
    let text = doc.text().slice(..);
    let old_selection = doc.selection(view.id).clone();
    let selection = old_selection.clone().transform(|range| {
        // Vim's text objects are defined relative to the cursor position, not an
        // existing Helix selection. Using the start of the range matches the
        // caret position in normal mode and keeps `.` repeat working after
        // selection-based motions such as `w`.
        let point = Range::point(range.from());
        if !ch.is_ascii_alphanumeric()
            && surround::find_nth_pairs_pos(doc.syntax(), text, ch, point, count).is_err()
        {
            return point;
        }
        super::textobject_range(doc, &loader, point, objtype, ch, count)
    });
    let ranges: SmallVec<[Range; 1]> = selection
        .iter()
        .copied()
        .filter(|range| range.from() < range.to())
        .collect();
    if ranges.is_empty() {
        return;
    }
    doc.set_selection(view.id, Selection::new(ranges, 0));
    vim_set_last_change(VimRepeat::TextObject {
        op: state.op,
        around,
        ch: original_ch,
        count,
    });
    vim_apply_selection(cx, state, old_selection);
}

pub fn vim_select_textobject_inner(cx: &mut Context) {
    vim_select_textobject(cx, false);
}

pub fn vim_select_textobject_around(cx: &mut Context) {
    vim_select_textobject(cx, true);
}

fn vim_select_textobject(cx: &mut Context, around: bool) {
    let count = cx.count();
    let objtype = if around {
        textobject::TextObject::Around
    } else {
        textobject::TextObject::Inside
    };

    cx.editor.autoinfo = Some(vim_textobject_info(around));
    cx.on_next_key(move |cx, event| {
        cx.editor.autoinfo = None;
        let Some(original_ch) = key_word(event) else {
            return;
        };
        let ch = vim_normalize_textobject_char(original_ch);
        if !vim_textobject_supported(ch) {
            return;
        }

        let loader = cx.editor.syn_loader.load();
        let (view, doc) = current!(cx.editor);
        let text = doc.text().slice(..);
        let old_selection = doc.selection(view.id).clone();
        let selection = old_selection.clone().transform(|range| {
            let point = Range::point(range.from()).with_direction(range.direction());
            if !ch.is_ascii_alphanumeric()
                && surround::find_nth_pairs_pos(doc.syntax(), text, ch, point, count).is_err()
            {
                return point;
            }
            super::textobject_range(doc, &loader, point, objtype, ch, count)
        });
        let ranges: SmallVec<[Range; 1]> = selection
            .iter()
            .copied()
            .filter(|range| range.from() < range.to())
            .collect();
        if ranges.is_empty() {
            return;
        }
        doc.set_selection(view.id, Selection::new(ranges, 0));
    });
}

fn vim_execute_motion(cx: &mut Context, state: VimState, motion: VimMotion) {
    let count = state.total_count();
    let scrolloff = cx.editor.config().scrolloff;
    let (view, doc) = current!(cx.editor);
    let text = doc.text().slice(..);
    let old_selection = doc.selection(view.id).clone();
    let mut ranges: SmallVec<[Range; 1]> = SmallVec::new();
    let screen_line = match motion {
        VimMotion::ScreenTop | VimMotion::ScreenCenter | VimMotion::ScreenBottom => {
            let height = view.inner_height();
            let scrolloff = scrolloff.min(height.saturating_sub(1) / 2);
            let last_visual_line = view.last_visual_line(doc);
            let view_offset = doc.view_offset(view.id);
            let visual_line = match motion {
                VimMotion::ScreenTop => {
                    view_offset.vertical_offset + scrolloff + count.saturating_sub(1)
                }
                VimMotion::ScreenCenter => view_offset.vertical_offset + (last_visual_line / 2),
                VimMotion::ScreenBottom => view_offset.vertical_offset.saturating_add(
                    last_visual_line.saturating_sub(scrolloff + count.saturating_sub(1)),
                ),
                _ => unreachable!(),
            };
            let visual_line = visual_line
                .max(view_offset.vertical_offset + scrolloff)
                .min(view_offset.vertical_offset + last_visual_line.saturating_sub(scrolloff));
            let pos = view
                .pos_at_visual_coords(doc, visual_line as u16, 0, false)
                .unwrap_or(0);
            Some(text.char_to_line(pos))
        }
        _ => None,
    };

    for range in old_selection.iter() {
        let start = range.from();
        let computed = match motion {
            VimMotion::LineDown | VimMotion::LineUp => {
                let line = text.char_to_line(start);
                let last_line = last_real_line(&text);
                let target = if matches!(motion, VimMotion::LineDown) {
                    (line + count).min(last_line)
                } else {
                    line.saturating_sub(count)
                };
                linewise_range(&text, line, target)
            }
            VimMotion::Line => {
                let line = text.char_to_line(start);
                let target = (line + count - 1).min(last_real_line(&text));
                linewise_range(&text, line, target)
            }
            VimMotion::GotoFirstLine => {
                let line = text.char_to_line(start);
                let target = if state.explicit_count || state.extra_digits {
                    count.saturating_sub(1)
                } else {
                    0
                };
                let target = target.min(last_real_line(&text));
                linewise_range(&text, line, target)
            }
            VimMotion::GotoLastLine => {
                let line = text.char_to_line(start);
                let target = if state.explicit_count || state.extra_digits {
                    count.saturating_sub(1).min(last_real_line(&text))
                } else {
                    last_real_line(&text)
                };
                linewise_range(&text, line, target)
            }
            VimMotion::LineStart => {
                let line = text.char_to_line(start);
                let line_start = text.line_to_char(line);
                if start > line_start {
                    Range::new(line_start, start)
                } else {
                    continue;
                }
            }
            VimMotion::FirstNonBlank => {
                let line = text.char_to_line(start);
                let line_start = text.line_to_char(line);
                let target = text
                    .line(line)
                    .first_non_whitespace_char()
                    .map_or(line_start, |offset| line_start + offset);
                match start.cmp(&target) {
                    Ordering::Greater => Range::new(target, start),
                    Ordering::Less => Range::new(start, target),
                    Ordering::Equal => continue,
                }
            }
            VimMotion::LineEnd => {
                let line = text.char_to_line(start);
                let target_line = (line + count - 1).min(last_real_line(&text));
                let end = line_end_char_index(&text, target_line);
                if end > start {
                    Range::new(start, end)
                } else {
                    continue;
                }
            }
            VimMotion::GotoColumn => {
                let line = text.char_to_line(start);
                let line_start = text.line_to_char(line);
                let line_end = line_end_char_index(&text, line);
                let target = (line_start + count.saturating_sub(1)).min(line_end);
                if target >= start {
                    let end = graphemes::next_grapheme_boundary(text, target).min(line_end);
                    if end > start {
                        Range::new(start, end)
                    } else {
                        continue;
                    }
                } else if start > target {
                    Range::new(target, start)
                } else {
                    continue;
                }
            }
            VimMotion::ScreenTop | VimMotion::ScreenCenter | VimMotion::ScreenBottom => {
                let line = text.char_to_line(start);
                let target = screen_line.unwrap_or(line);
                linewise_range(&text, line, target)
            }
            VimMotion::MatchBracket => {
                let is_bracket =
                    |ch: char| matches!(ch, '(' | ')' | '[' | ']' | '{' | '}' | '<' | '>');
                let line = text.char_to_line(start);
                let line_end = line_end_char_index(&text, line);
                let bracket_pos = if text.get_char(start).is_some_and(is_bracket) {
                    Some(start)
                } else {
                    (start + 1..line_end).find(|&i| text.get_char(i).is_some_and(is_bracket))
                };
                let Some(bracket_pos) = bracket_pos else {
                    continue;
                };
                let pos = doc.syntax().map_or_else(
                    || match_brackets::find_matching_bracket_plaintext(text, bracket_pos),
                    |syntax| match_brackets::find_matching_bracket_fuzzy(syntax, text, bracket_pos),
                );
                let Some(pos) = pos else {
                    continue;
                };
                let from = start.min(pos);
                let to = start.max(pos) + 1;
                if from < to {
                    Range::new(from, to)
                } else {
                    continue;
                }
            }
            VimMotion::NextWordStart
            | VimMotion::NextWORDStart
            | VimMotion::NextWordEnd
            | VimMotion::NextWORDEnd => {
                let vim_cw_workaround = state.op == VimOp::Change
                    && matches!(motion, VimMotion::NextWordStart | VimMotion::NextWORDStart)
                    && text
                        .get_char(start)
                        .map(|c| !c.is_whitespace())
                        .unwrap_or(false);
                if vim_cw_workaround {
                    if matches!(motion, VimMotion::NextWordStart) {
                        movement::move_next_word_end(text, Range::point(start), count)
                    } else {
                        movement::move_next_long_word_end(text, Range::point(start), count)
                    }
                } else {
                    match motion {
                        VimMotion::NextWordStart => {
                            movement::move_next_word_start(text, Range::point(start), count)
                        }
                        VimMotion::NextWORDStart => {
                            movement::move_next_long_word_start(text, Range::point(start), count)
                        }
                        VimMotion::NextWordEnd => {
                            movement::move_next_word_end(text, Range::point(start), count)
                        }
                        VimMotion::NextWORDEnd => {
                            movement::move_next_long_word_end(text, Range::point(start), count)
                        }
                        _ => unreachable!(),
                    }
                }
                .pipe(|res| {
                    let mut end = res.head.max(start);
                    // Vim word operators stop at end of line instead of
                    // deleting the line break.
                    let line = text.char_to_line(start);
                    let line_end = line_end_char_index(&text, line);
                    if start < line_end {
                        end = end.min(line_end);
                    }
                    if end > start {
                        Some(Range::new(start, end))
                    } else {
                        None
                    }
                })
                .unwrap_or_else(|| Range::new(start, start))
            }
            VimMotion::PrevWordStart | VimMotion::PrevWORDStart => {
                let res = if matches!(motion, VimMotion::PrevWordStart) {
                    movement::move_prev_word_start(text, Range::point(start), count)
                } else {
                    movement::move_prev_long_word_start(text, Range::point(start), count)
                };
                let target = res.cursor(text);
                if target < start {
                    Range::new(target, start)
                } else {
                    continue;
                }
            }
            VimMotion::PrevWordEnd | VimMotion::PrevWORDEn => {
                let res = if matches!(motion, VimMotion::PrevWordEnd) {
                    movement::move_prev_word_end(text, Range::point(start), count)
                } else {
                    movement::move_prev_long_word_end(text, Range::point(start), count)
                };
                let target = graphemes::prev_grapheme_boundary(text, res.head);
                if target < start {
                    let end = graphemes::next_grapheme_boundary(text, start);
                    Range::new(target, end)
                } else {
                    continue;
                }
            }
            VimMotion::FindChar { forward, till, ch } => {
                let found = if forward {
                    search::find_nth_char(count, text, ch, start + 1, Direction::Forward)
                } else {
                    search::find_nth_char(count, text, ch, start, Direction::Backward)
                };
                let Some(pos) = found else {
                    continue;
                };
                if forward {
                    let end = if till { pos } else { pos + 1 };
                    if end > start {
                        Range::new(start, end.min(text.len_chars()))
                    } else {
                        continue;
                    }
                } else {
                    let from = if till {
                        graphemes::next_grapheme_boundary(text, pos)
                    } else {
                        pos
                    };
                    let end = graphemes::next_grapheme_boundary(text, start);
                    if end > from {
                        Range::new(from, end)
                    } else {
                        continue;
                    }
                }
            }
        };

        if computed.from() < computed.to() {
            ranges.push(computed);
        }
    }

    if ranges.is_empty() {
        return;
    }

    doc.set_selection(view.id, Selection::new(ranges, 0));
    vim_set_last_change(VimRepeat::Motion {
        op: state.op,
        motion,
        count,
        explicit_count: state.explicit_count || state.extra_digits,
    });
    vim_apply_selection(cx, state, old_selection);
}

fn vim_apply_line(cx: &mut Context, state: VimState, count: usize, _visual: bool) {
    let (view, doc) = current!(cx.editor);
    let text = doc.text().slice(..);
    let old_selection = doc.selection(view.id).clone();
    let mut ranges: SmallVec<[Range; 1]> = SmallVec::new();
    for range in old_selection.iter() {
        let line = text.char_to_line(range.from());
        let target = (line + count - 1).min(last_real_line(&text));
        let range = linewise_range(&text, line, target);
        if range.from() < range.to() {
            ranges.push(range);
        }
    }
    if ranges.is_empty() {
        return;
    }
    doc.set_selection(view.id, Selection::new(ranges, 0));
    vim_set_last_change(VimRepeat::Motion {
        op: state.op,
        motion: VimMotion::Line,
        count,
        explicit_count: state.explicit_count || state.extra_digits,
    });
    vim_apply_selection(cx, state, old_selection);
}

fn vim_apply_selection(cx: &mut Context, state: VimState, old_selection: Selection) {
    let register = state.register;
    cx.register = register;
    cx.count = NonZeroUsize::new(1);

    match state.op {
        VimOp::Delete => {
            super::delete_selection(cx);
        }
        VimOp::Change => {
            super::change_selection(cx);
        }
        VimOp::Yank => {
            let reg = register.unwrap_or(cx.editor.config().default_yank_register);
            super::yank_impl(cx.editor, reg);
            let (view, doc) = current!(cx.editor);
            doc.set_selection(view.id, old_selection);
        }
        VimOp::Indent => {
            super::indent(cx);
        }
        VimOp::Unindent => {
            super::unindent(cx);
        }
        VimOp::Upper => {
            super::switch_to_uppercase(cx);
            vim_collapse_selection_to_starts(cx);
        }
        VimOp::Lower => {
            super::switch_to_lowercase(cx);
            vim_collapse_selection_to_starts(cx);
        }
        VimOp::SwapCase => {
            super::switch_case(cx);
            vim_collapse_selection_to_starts(cx);
        }
    }
}

fn vim_collapse_selection_to_starts(cx: &mut Context) {
    let (view, doc) = current!(cx.editor);
    let selection = doc
        .selection(view.id)
        .clone()
        .transform(|range| Range::point(range.from()));
    doc.set_selection(view.id, selection);
}

fn last_real_line(text: &RopeSlice) -> usize {
    if text.len_lines() > 1 && text.line(text.len_lines() - 1).len_chars() == 0 {
        text.len_lines().saturating_sub(2)
    } else {
        text.len_lines().saturating_sub(1)
    }
}

fn linewise_range(text: &RopeSlice, a: usize, b: usize) -> Range {
    let start_line = a.min(b);
    let end_line = a.max(b).min(text.len_lines().saturating_sub(1));
    let start = text.line_to_char(start_line);
    let end = text.line_to_char((end_line + 1).min(text.len_lines()));
    Range::new(start, end)
}

/// Extension trait to keep motion expressions compact.
trait Pipe: Sized {
    fn pipe<R>(self, f: impl FnOnce(Self) -> R) -> R {
        f(self)
    }
}
impl<T> Pipe for T {}
