//! Extended GPUI verification app: component matrix for GPUI on Windows/Wine —
//! counter, Vietnamese text input (EntityInputHandler), scrolling list,
//! clipboard (button copy/paste), file dialog, second window, resize.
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
    focus_handle: FocusHandle,
    scroll_handle: ScrollHandle,
    status: String,
    last_key: String,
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

    fn insert_at_cursor(&mut self, ins: &str) {
        let c = self.clamp_cursor(self.cursor);
        self.text.insert_str(c, ins);
        self.cursor = c + ins.len();
    }

    fn backspace(&mut self) {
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

    fn move_cursor(&mut self, delta: i32) {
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
        let c = self.clamp_cursor(self.cursor);
        let u16pos = self.text[..c].encode_utf16().count();
        Some(UTF16Selection {
            range: u16pos..u16pos,
            reversed: false,
        })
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
            None => {
                let c = self.clamp_cursor(self.cursor);
                (c, c)
            }
        };
        self.text.replace_range(s..e, text);
        self.cursor = s + text.len();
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
        _point: gpui::Point<gpui::Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        Some(self.clamp_cursor(self.cursor))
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
        let view = cx.entity();
        let focus_handle = self.focus_handle.clone();
        let size_now = window.viewport_size();
        let cursor = self.clamp_cursor(self.cursor);
        let mut display = self.text.clone();
        display.insert(cursor, '|');
        let n_chars = self.text.chars().count();
        let cursor_chars = self.text[..cursor].chars().count();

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
            // Text field: focusable div + canvas overlay registering EntityInputHandler during paint.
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
                            move |_view, _ev, window, cx| {
                                window.focus(&fh, cx);
                            }
                        }),
                    )
                    .on_key_down(cx.listener(|view, event: &KeyDownEvent, _window, cx| {
                        let ks = &event.keystroke;
                        view.last_key = format!("key={} char={:?}", ks.key, ks.key_char);
                        match ks.key.as_str() {
                            "backspace" => view.backspace(),
                            "delete" => view.delete(),
                            "left" => view.move_cursor(-1),
                            "right" => view.move_cursor(1),
                            "home" => view.cursor = 0,
                            "end" => view.cursor = view.text.len(),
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
                        div()
                            .text_color(rgb(0xcdd6f4))
                            .child(SharedString::from(display.clone()))
                            .into_any_element()
                    })
                    .child(
                        canvas(
                            |_, _, _| {},
                            move |bounds, _, window, cx| {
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
                        "ô nhập: {n_chars} ký tự, {} byte, cursor {cursor_chars} | {}",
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
                                let bounds = Bounds::centered(None, size(px(320.0), px(200.0)), cx);
                                cx.open_window(
                                    WindowOptions {
                                        window_bounds: Some(WindowBounds::Windowed(bounds)),
                                        ..Default::default()
                                    },
                                    |_, cx| cx.new(|_| SecondView),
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
            let bounds = Bounds::centered(None, size(px(640.0), px(680.0)), cx);
            cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    ..Default::default()
                },
                |window, cx| {
                    let view = cx.new(|cx| AppView {
                        count: 0,
                        text: String::new(),
                        cursor: 0,
                        focus_handle: cx.focus_handle(),
                        scroll_handle: ScrollHandle::new(),
                        status: "chưa làm gì — hãy thử từng nút".to_string(),
                        last_key: String::new(),
                        pending_prompt: None,
                    });
                    let fh = view.read(cx).focus_handle.clone();
                    window.focus(&fh, cx);
                    view
                },
            )
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}
