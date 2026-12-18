use std::ops::Range;

use gpui::{
    ClipboardItem, Context, EventEmitter, FocusHandle, Focusable, FontWeight, InteractiveElement,
    IntoElement, KeyDownEvent, MouseButton, ParentElement, Pixels, Render, SharedString,
    StatefulInteractiveElement, Styled, Window, div, px,
};

use crate::views::theme::{UiTheme, with_alpha};

#[derive(Clone, Debug)]
pub enum TextInputEvent {
    Change(String),
    Accept,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextInputStyle {
    Title,
    SingleLine,
    Multiline,
}

pub struct TextInput {
    focus_handle: FocusHandle,
    text: String,
    placeholder: SharedString,
    style: TextInputStyle,
    theme: UiTheme,
    cursor: usize,
    anchor: usize,
    flagged: bool,
}

impl EventEmitter<TextInputEvent> for TextInput {}

impl Focusable for TextInput {
    fn focus_handle(&self, _cx: &gpui::App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl TextInput {
    pub fn new(
        placeholder: impl Into<SharedString>,
        style: TextInputStyle,
        theme: UiTheme,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            focus_handle: cx.focus_handle(),
            text: String::new(),
            placeholder: placeholder.into(),
            style,
            theme,
            cursor: 0,
            anchor: 0,
            flagged: false,
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn set_text(&mut self, value: String, cx: &mut Context<Self>) {
        if self.text == value {
            return;
        }
        self.text = value;
        self.cursor = self.text.len();
        self.anchor = self.cursor;
        cx.notify();
    }

    pub fn set_flagged(&mut self, flagged: bool, cx: &mut Context<Self>) {
        if self.flagged == flagged {
            return;
        }
        self.flagged = flagged;
        cx.notify();
    }

    pub fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus_handle, cx);
    }

    fn selected_range(&self) -> Range<usize> {
        if self.anchor <= self.cursor {
            self.anchor..self.cursor
        } else {
            self.cursor..self.anchor
        }
    }

    fn has_selection(&self) -> bool {
        self.anchor != self.cursor
    }

    fn prev_char_boundary(&self, idx: usize) -> usize {
        if idx == 0 {
            return 0;
        }
        let mut i = idx - 1;
        while i > 0 && !self.text.is_char_boundary(i) {
            i -= 1;
        }
        i
    }

    fn next_char_boundary(&self, idx: usize) -> usize {
        if idx >= self.text.len() {
            return self.text.len();
        }
        let mut i = idx + 1;
        while i < self.text.len() && !self.text.is_char_boundary(i) {
            i += 1;
        }
        i
    }

    fn replace_selection(&mut self, replacement: &str, cx: &mut Context<Self>) {
        let range = self.selected_range();
        self.text.replace_range(range.clone(), replacement);
        self.cursor = range.start + replacement.len();
        self.anchor = self.cursor;
        cx.emit(TextInputEvent::Change(self.text.clone()));
        cx.notify();
    }

    fn move_cursor(&mut self, target: usize, extend_selection: bool, cx: &mut Context<Self>) {
        self.cursor = target.min(self.text.len());
        if !extend_selection {
            self.anchor = self.cursor;
        }
        cx.notify();
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let ks = &event.keystroke;
        let ctrl = ks.modifiers.control || ks.modifiers.platform;
        let shift = ks.modifiers.shift;

        if ctrl {
            match ks.key.as_str() {
                "a" => {
                    self.anchor = 0;
                    self.cursor = self.text.len();
                    cx.notify();
                    cx.stop_propagation();
                    return;
                }
                "c" => {
                    if self.has_selection() {
                        let sel = &self.text[self.selected_range()];
                        cx.write_to_clipboard(ClipboardItem::new_string(sel.to_owned()));
                    }
                    cx.stop_propagation();
                    return;
                }
                "x" => {
                    if self.has_selection() {
                        let sel = self.text[self.selected_range()].to_owned();
                        cx.write_to_clipboard(ClipboardItem::new_string(sel));
                        self.replace_selection("", cx);
                    }
                    cx.stop_propagation();
                    return;
                }
                "v" => {
                    if let Some(item) = cx.read_from_clipboard()
                        && let Some(pasted) = item.text()
                    {
                        let clean = if self.style == TextInputStyle::Multiline {
                            pasted.replace("\r\n", "\n")
                        } else {
                            pasted.replace(['\r', '\n'], " ")
                        };
                        self.replace_selection(&clean, cx);
                    }
                    cx.stop_propagation();
                    return;
                }
                "enter" => {
                    cx.emit(TextInputEvent::Accept);
                    cx.stop_propagation();
                    return;
                }
                _ => return,
            }
        }

        if ks.modifiers.alt {
            return;
        }

        match ks.key.as_str() {
            "backspace" => {
                if self.has_selection() {
                    self.replace_selection("", cx);
                } else if self.cursor > 0 {
                    let prev = self.prev_char_boundary(self.cursor);
                    self.text.replace_range(prev..self.cursor, "");
                    self.cursor = prev;
                    self.anchor = prev;
                    cx.emit(TextInputEvent::Change(self.text.clone()));
                    cx.notify();
                }
                cx.stop_propagation();
            }
            "delete" => {
                if self.has_selection() {
                    self.replace_selection("", cx);
                } else if self.cursor < self.text.len() {
                    let next = self.next_char_boundary(self.cursor);
                    self.text.replace_range(self.cursor..next, "");
                    cx.emit(TextInputEvent::Change(self.text.clone()));
                    cx.notify();
                }
                cx.stop_propagation();
            }
            "left" => {
                let target = if !shift && self.has_selection() {
                    self.selected_range().start
                } else {
                    self.prev_char_boundary(self.cursor)
                };
                self.move_cursor(target, shift, cx);
                cx.stop_propagation();
            }
            "right" => {
                let target = if !shift && self.has_selection() {
                    self.selected_range().end
                } else {
                    self.next_char_boundary(self.cursor)
                };
                self.move_cursor(target, shift, cx);
                cx.stop_propagation();
            }
            "home" => {
                self.move_cursor(0, shift, cx);
                cx.stop_propagation();
            }
            "end" => {
                self.move_cursor(self.text.len(), shift, cx);
                cx.stop_propagation();
            }
            "enter" => {
                if self.style == TextInputStyle::Multiline {
                    self.replace_selection("\n", cx);
                } else {
                    cx.emit(TextInputEvent::Accept);
                }
                cx.stop_propagation();
            }
            "escape" | "tab" => {}
            _ => {
                if let Some(ch) = ks.key_char.as_deref() {
                    if !ch.is_empty() && !ch.chars().all(char::is_control) {
                        self.replace_selection(ch, cx);
                        cx.stop_propagation();
                    }
                } else if ks.key == "space" {
                    self.replace_selection(" ", cx);
                    cx.stop_propagation();
                }
            }
        }
    }

    fn render_line_with_cursor(
        &self,
        line: &str,
        line_start: usize,
        focused: bool,
        font_size: Pixels,
        weight: FontWeight,
    ) -> impl IntoElement {
        let line_end = line_start + line.len();
        let sel = self.selected_range();
        let caret = self.cursor;
        let sel_bg = with_alpha(self.theme.color_accent, 0.35);

        let mut row = div()
            .flex()
            .flex_row()
            .items_center()
            .min_h(px(f32::from(font_size) * 1.35))
            .text_color(self.theme.color)
            .text_size(font_size)
            .font_weight(weight);

        if !focused {
            return row.child(SharedString::from(line.to_owned()));
        }

        if sel.start < sel.end && sel.start <= line_end && sel.end >= line_start {
            let s = sel.start.saturating_sub(line_start).min(line.len());
            let e = sel.end.saturating_sub(line_start).min(line.len());
            if s > 0 {
                row = row.child(SharedString::from(line[..s].to_owned()));
            }
            if e > s {
                row = row.child(
                    div()
                        .bg(sel_bg)
                        .text_color(self.theme.color)
                        .child(SharedString::from(line[s..e].to_owned())),
                );
            }
            if e < line.len() {
                row = row.child(SharedString::from(line[e..].to_owned()));
            }
            row
        } else if caret >= line_start && caret <= line_end {
            let pos = (caret - line_start).min(line.len());
            if pos > 0 {
                row = row.child(SharedString::from(line[..pos].to_owned()));
            }
            row = row.child(
                div()
                    .w(px(1.5))
                    .h(px(f32::from(font_size) * 1.25))
                    .flex_shrink_0()
                    .bg(self.theme.color_accent),
            );
            if pos < line.len() {
                row = row.child(SharedString::from(line[pos..].to_owned()));
            }
            row
        } else {
            row.child(SharedString::from(line.to_owned()))
        }
    }
}

impl Render for TextInput {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let focused = self.focus_handle.is_focused(window);
        let t = &self.theme;
        let placeholder_color = with_alpha(t.color_alt, 0.6);

        match self.style {
            TextInputStyle::Title => {
                let font_size = t.title_font_size();
                let text_height = t.em(2.2);
                let underline = if self.flagged {
                    t.error
                } else if focused {
                    t.color_accent
                } else {
                    with_alpha(t.color_alt, 0.18)
                };

                let content = if self.text.is_empty() && !focused {
                    div()
                        .text_color(placeholder_color)
                        .text_size(font_size)
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(self.placeholder.clone())
                        .into_any_element()
                } else if self.text.is_empty() && focused {
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .child(
                            div()
                                .w(px(1.5))
                                .h(px(f32::from(font_size) * 1.2))
                                .bg(t.color_accent),
                        )
                        .child(
                            div()
                                .text_color(placeholder_color)
                                .text_size(font_size)
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(self.placeholder.clone()),
                        )
                        .into_any_element()
                } else {
                    self.render_line_with_cursor(
                        &self.text,
                        0,
                        focused,
                        font_size,
                        FontWeight::SEMIBOLD,
                    )
                    .into_any_element()
                };

                div()
                    .id("title-input")
                    .track_focus(&self.focus_handle)
                    .on_key_down(cx.listener(Self::on_key_down))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _ev, window, cx| {
                            window.focus(&this.focus_handle, cx);
                            this.cursor = this.text.len();
                            this.anchor = this.cursor;
                            cx.notify();
                        }),
                    )
                    .w_full()
                    .min_h(px(f32::from(text_height) + f32::from(t.em(0.3))))
                    .flex()
                    .flex_col()
                    .justify_between()
                    .cursor_text()
                    .child(
                        div()
                            .h(text_height)
                            .w_full()
                            .flex()
                            .items_center()
                            .overflow_hidden()
                            .child(content),
                    )
                    .child(div().w_full().h(px(1.0)).bg(underline))
            }
            TextInputStyle::SingleLine => {
                let font_size = t.field_font_size();
                let border = if self.flagged {
                    t.error
                } else if focused {
                    t.color_accent
                } else {
                    with_alpha(t.color_alt, 0.12)
                };

                let content = if self.text.is_empty() && !focused {
                    div()
                        .text_color(placeholder_color)
                        .text_size(font_size)
                        .child(self.placeholder.clone())
                        .into_any_element()
                } else if self.text.is_empty() && focused {
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .child(
                            div()
                                .w(px(1.5))
                                .h(px(f32::from(font_size) * 1.25))
                                .bg(t.color_accent),
                        )
                        .child(
                            div()
                                .text_color(placeholder_color)
                                .text_size(font_size)
                                .child(self.placeholder.clone()),
                        )
                        .into_any_element()
                } else {
                    self.render_line_with_cursor(
                        &self.text,
                        0,
                        focused,
                        font_size,
                        FontWeight::NORMAL,
                    )
                    .into_any_element()
                };

                div()
                    .id("single-line-input")
                    .track_focus(&self.focus_handle)
                    .on_key_down(cx.listener(Self::on_key_down))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _ev, window, cx| {
                            window.focus(&this.focus_handle, cx);
                            this.cursor = this.text.len();
                            this.anchor = this.cursor;
                            cx.notify();
                        }),
                    )
                    .w_full()
                    .h(t.field_height())
                    .px(t.field_inset())
                    .rounded(t.radius(0.55))
                    .border_1()
                    .border_color(border)
                    .bg(t.background_accent)
                    .flex()
                    .items_center()
                    .overflow_hidden()
                    .cursor_text()
                    .child(content)
            }
            TextInputStyle::Multiline => {
                let font_size = t.field_font_size();
                let border = if self.flagged {
                    t.error
                } else if focused {
                    t.color_accent
                } else {
                    with_alpha(t.color_alt, 0.12)
                };

                let mut body = div().flex().flex_col().w_full().gap(px(2.0));
                if self.text.is_empty() {
                    if focused {
                        body = body.child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .child(
                                    div()
                                        .w(px(1.5))
                                        .h(px(f32::from(font_size) * 1.25))
                                        .bg(t.color_accent),
                                )
                                .child(
                                    div()
                                        .text_color(placeholder_color)
                                        .text_size(font_size)
                                        .child(self.placeholder.clone()),
                                ),
                        );
                    } else {
                        body = body.child(
                            div()
                                .text_color(placeholder_color)
                                .text_size(font_size)
                                .child(self.placeholder.clone()),
                        );
                    }
                } else {
                    let mut offset = 0;
                    for line in self.text.split('\n') {
                        body = body.child(self.render_line_with_cursor(
                            line,
                            offset,
                            focused,
                            font_size,
                            FontWeight::NORMAL,
                        ));
                        offset += line.len() + 1;
                    }
                }

                div()
                    .id("multiline-input")
                    .track_focus(&self.focus_handle)
                    .on_key_down(cx.listener(Self::on_key_down))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _ev, window, cx| {
                            window.focus(&this.focus_handle, cx);
                            this.cursor = this.text.len();
                            this.anchor = this.cursor;
                            cx.notify();
                        }),
                    )
                    .w_full()
                    .min_h(px(f32::from(t.field_height()) * 1.6))
                    .max_h(t.em(8.0))
                    .px(t.field_inset())
                    .py(t.em(0.55))
                    .rounded(t.radius(0.55))
                    .border_1()
                    .border_color(border)
                    .bg(t.background_accent)
                    .overflow_y_scroll()
                    .cursor_text()
                    .child(body)
            }
        }
    }
}
