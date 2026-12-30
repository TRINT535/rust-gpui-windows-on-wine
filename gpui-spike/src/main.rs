//! Extended GPUI verification app: component matrix for GPUI on Windows/Wine —
//! counter, Vietnamese text input (EntityInputHandler) with selection and
//! word jumps, scrolling list, clipboard (button copy/paste), file dialog,
//! second window, resize.
use gpui::{
    canvas, div, px, rgb, size, App, AppContext, Bounds, ClipboardItem, Context,
    ElementInputHandler, EntityInputHandler, FocusHandle, InteractiveElement, IntoElement,
    KeyDownEvent, ParentElement, PathPromptOptions, QuitMode, Render, ScrollHandle, SharedString,
    StatefulInteractiveElement, Styled, TaskExt, UTF16Selection, Window, WindowBounds,
    WindowOptions,
};
use gpui_platform::application;
use std::ops::Range;

struct AppView {
    count: i32,
    text: String,
    cursor: usize,
    /// Byte index where shift-selection started; `None` = no selection.
    selection_anchor: Option<usize>,
    /// Last painted bounds of the text-input element (window coordinates),
    /// recorded by the canvas paint closure for click-to-position.
    input_bounds: Option<Bounds<gpui::Pixels>>,
    focus_handle: FocusHandle,
    scroll_handle: ScrollHandle,
    status: String,
    last_key: String,
    did_activate: bool,
    pending_prompt:
        Option<futures::channel::oneshot::Receiver<gpui::Result<Option<Vec<std::path::PathBuf>>>>>,
}

impl AppView {
    fn clamp_cursor(&self, pos: usize) -> usize {
        let mut p = pos.min(self.text.len());
        while p > 0 && !self.text.is_char_boundary(p) {
            p -= 1;
        }
        p
    }

    /// Non-empty selection as a byte range, if any.
    fn selection_range(&self) -> Option<Range<usize>> {
        let anchor = self.selection_anchor?;
        let c = self.clamp_cursor(self.cursor);
        let a = self.clamp_cursor(anchor);
        if a == c {
            None
        } else {
            Some(a.min(c)..a.max(c))
        }
    }

    fn clear_selection(&mut self) {
        self.selection_anchor = None;
    }

    /// Delete the selected range if there is one. Returns true when a
    /// selection was consumed (callers then skip their normal edit).
    fn delete_selection(&mut self) -> bool {
        let Some(range) = self.selection_range() else {
            return false;
        };
        self.text.replace_range(range.clone(), "");
        self.cursor = range.start;
        self.clear_selection();
        true
    }

    fn insert_at_cursor(&mut self, ins: &str) {
        if self.delete_selection() {
            // fall through: insert at the collapsed cursor
        }
        let c = self.clamp_cursor(self.cursor);
        self.text.insert_str(c, ins);
        self.cursor = c + ins.len();
        self.clear_selection();
    }

    fn backspace(&mut self) {
        if self.delete_selection() {
            return;
        }
        let c = self.clamp_cursor(self.cursor);
        if c > 0 {
            let prev = self.text[..c]
                .char_indices()
                .last()
                .map(|(i, _)| i)
                .unwrap_or(0);
            self.text.replace_range(prev..c, "");
            self.cursor = prev;
        }
    }

    fn delete(&mut self) {
        if self.delete_selection() {
            return;
        }
        let c = self.clamp_cursor(self.cursor);
        if c < self.text.len() {
            let next = self.text[c..]
                .char_indices()
                .nth(1)
                .map(|(i, _)| c + i)
                .unwrap_or(self.text.len());
            self.text.replace_range(c..next, "");
        }
        self.cursor = c;
    }

    fn poll_prompt(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(mut rx) = self.pending_prompt.take() else {
            return;
        };
        match rx.try_recv() {
            Ok(Some(result)) => {
                self.status = match result {
                    Ok(Some(paths)) => {
                        let p = paths
                            .first()
                            .map(|p| p.display().to_string())
                            .unwrap_or_default();
                        format!("Đã chọn file: {p}")
                    }
                    Ok(None) => "Đã hủy hộp thoại".to_string(),
                    Err(e) => format!("Lỗi hộp thoại: {e}"),
                };
                cx.notify();
            }
            Ok(None) => {
                self.pending_prompt = Some(rx);
                cx.on_next_frame(window, |view, window, cx| {
                    view.poll_prompt(window, cx);
                });
            }
            Err(_) => {
                self.status = "Kênh hộp thoại bị đóng".to_string();
                cx.notify();
            }
        }
    }

    /// Byte index of the previous/next word boundary from the cursor
    /// (word chars: alphanumeric or `_`). Ctrl+Left goes to the start of
    /// the previous word; Ctrl+Right to the start of the next word.
    fn word_target(&self, forward: bool) -> usize {
        fn is_word(c: char) -> bool {
            c.is_alphanumeric() || c == '_'
        }
        let chars: Vec<(usize, char)> = self.text.char_indices().collect();
        let c = self.clamp_cursor(self.cursor);
        // char position of the cursor (number of chars before it)
        let pos = chars.iter().filter(|(i, _)| *i < c).count();
        if forward {
            let mut i = pos;
            // stage 1: skip separators to the next word start
            while i < chars.len() && !is_word(chars[i].1) {
                i += 1;
            }
            if i == pos {
                // cursor was on a word char: skip this word and the
                // separators after it to land on the next word start
                while i < chars.len() && is_word(chars[i].1) {
                    i += 1;
                }
                while i < chars.len() && !is_word(chars[i].1) {
                    i += 1;
                }
            }
            chars.get(i).map(|(idx, _)| *idx).unwrap_or(self.text.len())
        } else {
            let mut i = pos;
            // stage 1: skip separators backward
            while i > 0 && !is_word(chars[i - 1].1) {
                i -= 1;
            }
            // stage 2: skip the word backward to its start
            while i > 0 && is_word(chars[i - 1].1) {
                i -= 1;
            }
            if i == 0 {
                0
            } else {
                chars[i].0
            }
        }
    }

    fn move_cursor_word(&mut self, forward: bool) {
        self.cursor = self.word_target(forward);
        self.clear_selection();
    }

    /// Move the cursor, extending the selection when `extend` is set.
    fn move_cursor_extend(&mut self, target: usize) {
        if self.selection_anchor.is_none() {
            self.selection_anchor = Some(self.clamp_cursor(self.cursor));
        }
        self.cursor = target;
        if self.selection_range().is_none() {
            self.clear_selection();
        }
    }

    fn move_cursor(&mut self, delta: i32) {
        self.clear_selection();
        if delta < 0 {
            let c = self.clamp_cursor(self.cursor);
            self.cursor = self.text[..c]
                .char_indices()
                .last()
                .map(|(i, _)| i)
                .unwrap_or(0);
        } else if delta > 0 {
            let c = self.clamp_cursor(self.cursor);
            self.cursor = self.text[c..]
                .char_indices()
                .nth(1)
                .map(|(i, _)| c + i)
                .unwrap_or(self.text.len());
        }
    }

    /// Byte index of the character boundary nearest `x` (pixels from the
    /// start of the text), measured with the same font the input div
    /// renders with (default font at rems(1) = 16px).
    fn index_for_x(&self, x: gpui::Pixels, window: &mut Window) -> usize {
        if self.text.is_empty() {
            return 0;
        }
        let runs = [gpui::TextRun {
            len: self.text.len(),
            font: gpui::Font::default(),
            color: gpui::black(),
            background_color: None,
            underline: None,
            strikethrough: None,
        }];
        let layout = window
            .text_system()
            .layout_line(self.text.as_str(), px(16.0), &runs, None);
        let mut glyphs: Vec<(usize, gpui::Pixels)> = Vec::new();
        for run in &layout.runs {
            for glyph in &run.glyphs {
                glyphs.push((glyph.index, glyph.position.x));
            }
        }
        glyphs.sort_by_key(|(idx, _)| *idx);
        glyphs.dedup_by_key(|(idx, _)| *idx);
        if glyphs.is_empty() {
            return 0;
        }
        for pair in glyphs.windows(2) {
            let mid = (pair[0].1 + pair[1].1) / 2.0;
            if x < mid {
                return self.clamp_cursor(pair[0].0);
            }
        }
        self.text.len()
    }
}

impl EntityInputHandler for AppView {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        adjusted_range: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        let start = self.clamp_cursor(range.start);
        let mut end = self.clamp_cursor(range.end);
        while end < self.text.len() && !self.text.is_char_boundary(end) {
            end += 1;
        }
        *adjusted_range = Some(start..end);
        Some(self.text[start..end].to_string())
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let to_u16 = |text: &str, byte_idx: usize| text[..byte_idx].encode_utf16().count();
        match self.selection_range() {
            Some(range) => Some(UTF16Selection {
                reversed: self
                    .selection_anchor
                    .map(|a| self.clamp_cursor(a) > self.clamp_cursor(self.cursor))
                    .unwrap_or(false),
                range: to_u16(&self.text, range.start)..to_u16(&self.text, range.end),
            }),
            None => {
                let c = self.clamp_cursor(self.cursor);
                let u16pos = to_u16(&self.text, c);
                Some(UTF16Selection {
                    range: u16pos..u16pos,
                    reversed: false,
                })
            }
        }
    }

    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        None
    }

    fn unmark_text(&mut self, _window: &mut Window, _cx: &mut Context<Self>) {}

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (s, e) = match range {
            Some(r) => (self.clamp_cursor(r.start), self.clamp_cursor(r.end)),
            None => match self.selection_range() {
                Some(sel) => (sel.start, sel.end),
                None => {
                    let c = self.clamp_cursor(self.cursor);
                    (c, c)
                }
            },
        };
        self.text.replace_range(s..e, text);
        self.cursor = s + text.len();
        self.clear_selection();
        self.last_key = format!(
            "insert_in_handler {:?} ({} chars)",
            text,
            text.chars().count()
        );
        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        new_text: &str,
        _new_selected_range: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.replace_text_in_range(range, new_text, window, cx);
    }

    fn bounds_for_range(
        &mut self,
        _range_utf16: Range<usize>,
        element_bounds: Bounds<gpui::Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Bounds<gpui::Pixels>> {
        Some(element_bounds)
    }

    fn character_index_for_point(
        &mut self,
        point: gpui::Point<gpui::Pixels>,
        window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        // `point` is in element coordinates; the text starts after the
        // container's px_2 padding (0.5rem = 8px).
        let byte_idx = self.index_for_x(point.x - px(8.0), window);
        Some(self.text[..byte_idx].encode_utf16().count())
    }

    fn text_length_utf16(
        &mut self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        Some(self.text.encode_utf16().count())
    }
}

struct SecondView;

impl Render for SecondView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_3()
            .bg(rgb(0x24273a))
            .size_full()
            .items_center()
            .justify_center()
            .child(
                div()
                    .text_lg()
                    .text_color(rgb(0xa6da95))
                    .child(SharedString::from("Cửa sổ thứ hai")),
            )
            .child(div().text_color(rgb(0xcad3f5)).child(SharedString::from(
                "Đa cửa sổ: OK — đóng cửa sổ này bằng nút X",
            )))
    }
}

impl Render for AppView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.did_activate {
            self.did_activate = true;
            // Deferred activation: GPUI's creation-time activate runs before
            // Wine finalises the minimized placement; re-activating after the
            // first frame lets its SW_RESTORE path un-minimize the window.
            cx.on_next_frame(window, |_view, window, _cx| {
                window.activate_window();
            });
        }
        let view = cx.entity();
        let focus_handle = self.focus_handle.clone();
        let size_now = window.viewport_size();
        let cursor = self.clamp_cursor(self.cursor);
        let n_chars = self.text.chars().count();
        let cursor_chars = self.text[..cursor].chars().count();
        let sel_range = self.selection_range();
        let sel_info = sel_range
            .as_ref()
            .map(|r| {
                format!(
                    " sel {}..{}",
                    self.text[..r.start].chars().count(),
                    self.text[..r.end].chars().count()
                )
            })
            .unwrap_or_default();

        div()
            .flex()
            .flex_col()
            .gap_3()
            .bg(rgb(0x1e1e2e))
            .size_full()
            .justify_center()
            .items_center()
            .child(
                div()
                    .text_xl()
                    .text_color(rgb(0xf38ba8))
                    .child(SharedString::from("GPUI spike G0 — mở rộng")),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(0x7f849c))
                    .child(SharedString::from(format!(
                        "kích thước cửa sổ: {}x{}",
                        size_now.width, size_now.height
                    ))),
            )
            .child(
                div()
                    .text_3xl()
                    .text_color(rgb(0xcdd6f4))
                    .child(self.count.to_string()),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        div()
                            .id("decrement")
                            .px_4()
                            .py_2()
                            .bg(rgb(0x313244))
                            .hover(|style| style.bg(rgb(0x45475a)))
                            .rounded_md()
                            .cursor_pointer()
                            .text_color(rgb(0xcdd6f4))
                            .on_click(cx.listener(|view, _, _, cx| {
                                view.count -= 1;
                                cx.notify();
                            }))
                            .child(SharedString::from("-1")),
                    )
                    .child(
                        div()
                            .id("increment")
                            .px_4()
                            .py_2()
                            .bg(rgb(0x313244))
                            .hover(|style| style.bg(rgb(0x45475a)))
                            .rounded_md()
                            .cursor_pointer()
                            .text_color(rgb(0xcdd6f4))
                            .on_click(cx.listener(|view, _, _, cx| {
                                view.count += 1;
                                cx.notify();
                            }))
                            .child(SharedString::from("+1")),
                    ),
            )
            // Text field: focusable div + canvas registering EntityInputHandler during paint.
            .child(
                div()
                    .id("text-input")
                    .relative()
                    .w(px(460.0))
                    .h(px(38.0))
                    .px_2()
                    .flex()
                    .items_center()
                    .bg(rgb(0x11111b))
                    .border_1()
                    .border_color(rgb(0xa6adc8))
                    .rounded_md()
                    .track_focus(&self.focus_handle)
                    .on_mouse_down(
                        gpui::MouseButton::Left,
                        cx.listener({
                            let fh = self.focus_handle.clone();
                            move |view, ev: &gpui::MouseDownEvent, window, cx| {
                                window.focus(&fh, cx);
                                // Click-to-position: convert the window-space
                                // click point to text-relative x and place
                                // the cursor at the nearest char boundary.
                                if let Some(bounds) = view.input_bounds {
                                    let rel_x = ev.position.x - bounds.origin.x - px(8.0);
                                    view.cursor = view.index_for_x(rel_x, window);
                                    view.clear_selection();
                                    cx.notify();
                                }
                            }
                        }),
                    )
                    .on_key_down(cx.listener(|view, event: &KeyDownEvent, _window, cx| {
                        let ks = &event.keystroke;
                        let shift = ks.modifiers.shift;
                        let ctrl = ks.modifiers.control;
                        view.last_key = format!(
                            "key={} char={:?} shift={} ctrl={}",
                            ks.key, ks.key_char, shift, ctrl
                        );
                        match ks.key.as_str() {
                            "backspace" => view.backspace(),
                            "delete" => view.delete(),
                            "left" if ctrl && shift => {
                                let t = view.word_target(false);
                                view.move_cursor_extend(t);
                            }
                            "left" if ctrl => view.move_cursor_word(false),
                            "left" if shift => {
                                let mut v = view.cursor;
                                // move one char left as the extend target
                                let c = view.clamp_cursor(v);
                                v = view.text[..c]
                                    .char_indices()
                                    .last()
                                    .map(|(i, _)| i)
                                    .unwrap_or(0);
                                view.move_cursor_extend(v);
                            }
                            "left" => view.move_cursor(-1),
                            "right" if ctrl && shift => {
                                let t = view.word_target(true);
                                view.move_cursor_extend(t);
                            }
                            "right" if ctrl => view.move_cursor_word(true),
                            "right" if shift => {
                                let c = view.clamp_cursor(view.cursor);
                                let v = view.text[c..]
                                    .char_indices()
                                    .nth(1)
                                    .map(|(i, _)| c + i)
                                    .unwrap_or(view.text.len());
                                view.move_cursor_extend(v);
                            }
                            "right" => view.move_cursor(1),
                            "home" if shift => view.move_cursor_extend(0),
                            "home" => {
                                view.cursor = 0;
                                view.clear_selection();
                            }
                            "end" if shift => {
                                let t = view.text.len();
                                view.move_cursor_extend(t);
                            }
                            "end" => {
                                view.cursor = view.text.len();
                                view.clear_selection();
                            }
                            _ => {}
                        }
                        cx.notify();
                    }))
                    .child(if self.text.is_empty() {
                        div()
                            .text_color(rgb(0x6c7086))
                            .child(SharedString::from("Nhấn vào đây rồi gõ tiếng Việt…"))
                            .into_any_element()
                    } else {
                        // Render as segments so the selection can be
                        // highlighted; '|' marks the cursor position.
                        let mut bounds: Vec<usize> = vec![0, self.text.len(), cursor];
                        if let Some(r) = &sel_range {
                            bounds.push(r.start);
                            bounds.push(r.end);
                        }
                        bounds.sort();
                        bounds.dedup();
                        let mut segments: Vec<gpui::AnyElement> = Vec::new();
                        for w in bounds.windows(2) {
                            let (s, e) = (w[0], w[1]);
                            if s >= e {
                                continue;
                            }
                            let highlighted = sel_range
                                .as_ref()
                                .map(|r| s >= r.start && e <= r.end)
                                .unwrap_or(false);
                            let mut piece = self.text[s..e].to_string();
                            if s == cursor {
                                piece = format!("|{piece}");
                            }
                            if cursor == self.text.len() && e == self.text.len() {
                                piece.push('|');
                            }
                            let el = div()
                                .text_color(rgb(0xcdd6f4))
                                .child(SharedString::from(piece));
                            let el = if highlighted {
                                el.bg(rgb(0x585b70))
                            } else {
                                el
                            };
                            segments.push(el.into_any_element());
                        }
                        div()
                            .flex()
                            .flex_row()
                            .children(segments)
                            .into_any_element()
                    })
                    .child(
                        canvas(
                            |_, _, _| {},
                            move |bounds, _, window, cx| {
                                view.update(cx, |v, _cx| {
                                    v.input_bounds = Some(bounds);
                                });
                                window.handle_input(
                                    &focus_handle,
                                    ElementInputHandler::new(bounds, view),
                                    cx,
                                );
                            },
                        )
                        .absolute()
                        .inset_0(),
                    ),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(0x7f849c))
                    .child(SharedString::from(format!(
                        "ô nhập: {n_chars} ký tự, {} byte, cursor {cursor_chars}{sel_info} | {}",
                        self.text.len(),
                        self.last_key
                    ))),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        div()
                            .id("copy-btn")
                            .px_3()
                            .py_2()
                            .bg(rgb(0x313244))
                            .hover(|style| style.bg(rgb(0x45475a)))
                            .rounded_md()
                            .cursor_pointer()
                            .text_color(rgb(0xcdd6f4))
                            .on_click(cx.listener(|view, _, _, cx| {
                                let n = view.text.chars().count();
                                cx.write_to_clipboard(ClipboardItem::new_string(view.text.clone()));
                                view.status = format!("Đã copy {n} ký tự vào clipboard");
                                cx.notify();
                            }))
                            .child(SharedString::from("Copy")),
                    )
                    .child(
                        div()
                            .id("paste-btn")
                            .px_3()
                            .py_2()
                            .bg(rgb(0x313244))
                            .hover(|style| style.bg(rgb(0x45475a)))
                            .rounded_md()
                            .cursor_pointer()
                            .text_color(rgb(0xcdd6f4))
                            .on_click(cx.listener(|view, _, _, cx| {
                                match cx.read_from_clipboard().and_then(|i| i.text()) {
                                    Some(t) => {
                                        view.insert_at_cursor(&t);
                                        view.status = format!("Đã dán: {t}");
                                    }
                                    None => {
                                        view.status =
                                            "Clipboard trống hoặc không đọc được".to_string();
                                    }
                                }
                                cx.notify();
                            }))
                            .child(SharedString::from("Paste")),
                    )
                    .child(
                        div()
                            .id("file-btn")
                            .px_3()
                            .py_2()
                            .bg(rgb(0x313244))
                            .hover(|style| style.bg(rgb(0x45475a)))
                            .rounded_md()
                            .cursor_pointer()
                            .text_color(rgb(0xcdd6f4))
                            .on_click(cx.listener(|view, _, window, cx| {
                                view.pending_prompt =
                                    Some(cx.prompt_for_paths(PathPromptOptions {
                                        files: true,
                                        directories: false,
                                        multiple: false,
                                        prompt: Some("Chọn một file".into()),
                                    }));
                                view.status = "Đang chờ chọn file…".to_string();
                                cx.notify();
                                view.poll_prompt(window, cx);
                            }))
                            .child(SharedString::from("Mở file…")),
                    )
                    .child(
                        div()
                            .id("second-window-btn")
                            .px_3()
                            .py_2()
                            .bg(rgb(0x313244))
                            .hover(|style| style.bg(rgb(0x45475a)))
                            .rounded_md()
                            .cursor_pointer()
                            .text_color(rgb(0xcdd6f4))
                            .on_click(cx.listener(|view, _, _, cx| {
                                let bounds = Bounds::new(
                                    gpui::Point::new(px(200.0), px(120.0)),
                                    size(px(320.0), px(200.0)),
                                );
                                cx.open_window(
                                    WindowOptions {
                                        window_bounds: Some(WindowBounds::Windowed(bounds)),
                                        focus: false,
                                        ..Default::default()
                                    },
                                    |_window, cx| {
                                        // NOTE: deliberately no activate_window() here.
                                        // GPUI's activate spawns a task that sends
                                        // synthetic input to steal foreground; inside
                                        // a Wine virtual desktop that input re-enters
                                        // the wndproc while this window's creation
                                        // task holds the App borrow (hit-testing
                                        // RefCell error) and wedges creation, leaving
                                        // the window black. Without it the window
                                        // still shows and draws (unfocused).
                                        cx.new(|_| SecondView)
                                    },
                                )
                                .detach_and_log_err(cx);
                                view.status = "Đã bấm mở cửa sổ thứ hai".to_string();
                                cx.notify();
                            }))
                            .child(SharedString::from("Cửa sổ 2")),
                    ),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(0xf9e2af))
                    .child(SharedString::from(self.status.clone())),
            )
            .child(
                div()
                    .id("scroll-list")
                    .w(px(460.0))
                    .h(px(96.0))
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll_handle)
                    .bg(rgb(0x181825))
                    .rounded_md()
                    .children((1..=30).map(|n| {
                        div()
                            .h(px(24.0))
                            .px_2()
                            .flex()
                            .items_center()
                            .text_sm()
                            .text_color(rgb(0xcdd6f4))
                            .child(SharedString::from(format!(
                                "Dòng {n:02} — cuộn chuột tại đây"
                            )))
                    })),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(0x7f849c))
                    .child(SharedString::from(
                        "Gõ vào ô nhập · Backspace/Delete/mũi tên · cuộn chuột trong danh sách",
                    )),
            )
    }
}

fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    application()
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(|cx: &mut App| {
            // Explicit origin instead of Bounds::centered: under Wine/XWayland
            // with stacked monitors the centered placement can land on the
            // secondary output (or be dropped as minimized by Wine).
            let bounds = Bounds::new(
                gpui::Point::new(px(120.0), px(60.0)),
                size(px(640.0), px(680.0)),
            );
            cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    // Wine's GetWindowPlacement can report SW_SHOWMINIMIZED for a
                    // fresh CW_USEDEFAULT window on multi-monitor virtual screens;
                    // GPUI keeps that showCmd when focus=true, leaving the window
                    // iconified under Mutter/Xephyr. focus=false makes GPUI write
                    // SW_SHOWNOACTIVATE instead; we activate explicitly below.
                    focus: false,
                    ..Default::default()
                },
                |window, cx| {
                    let view = cx.new(|cx| AppView {
                        count: 0,
                        text: String::new(),
                        cursor: 0,
                        selection_anchor: None,
                        input_bounds: None,
                        focus_handle: cx.focus_handle(),
                        scroll_handle: ScrollHandle::new(),
                        status: "chưa làm gì — hãy thử từng nút".to_string(),
                        last_key: String::new(),
                        did_activate: false,
                        pending_prompt: None,
                    });
                    let fh = view.read(cx).focus_handle.clone();
                    window.focus(&fh, cx);
                    window.activate_window();
                    view
                },
            )
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}
