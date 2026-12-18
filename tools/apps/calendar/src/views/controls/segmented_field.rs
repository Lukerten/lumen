use gpui::{
    Context, EventEmitter, FocusHandle, Focusable, InteractiveElement, IntoElement, KeyDownEvent,
    MouseButton, ParentElement, Pixels, Render, ScrollDelta, ScrollEvent, SharedString, Styled,
    Subscription, Window, div, px, transparent_black,
};
use jiff::civil::Date;

use crate::{
    editor_dates,
    view_model::segmented::{DateFieldState, TimeFieldState},
    views::theme::{UiTheme, with_alpha},
};

#[derive(Clone, Debug)]
pub enum SegmentedFieldEvent {
    Change(String),
    Completed,
    Accept,
    OpenList,
}

pub struct DateField {
    id: SharedString,
    caption: &'static str,
    state: DateFieldState,
    today: Date,
    force_invalid: bool,
    focus_handle: FocusHandle,
    theme: UiTheme,
    _blur_sub: Option<Subscription>,
}

impl EventEmitter<SegmentedFieldEvent> for DateField {}

impl Focusable for DateField {
    fn focus_handle(&self, _cx: &gpui::App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl DateField {
    pub fn new(
        id: impl Into<SharedString>,
        caption: &'static str,
        today: Date,
        theme: UiTheme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus_handle = cx.focus_handle();
        let blur_sub = cx.on_blur(&focus_handle, window, |this, _window, cx| {
            if this.state.blur() {
                cx.emit(SegmentedFieldEvent::Change(this.state.value()));
            }
            cx.notify();
        });
        Self {
            id: id.into(),
            caption,
            state: DateFieldState::new(&today.to_string()),
            today,
            force_invalid: false,
            focus_handle,
            theme,
            _blur_sub: Some(blur_sub),
        }
    }

    pub fn set_iso(&mut self, iso: &str, cx: &mut Context<Self>) {
        if self.state.value() == iso && !iso.is_empty() {
            return;
        }
        self.state.set_iso(iso);
        cx.notify();
    }

    pub fn set_today(&mut self, today: Date) {
        self.today = today;
    }

    pub fn set_force_invalid(&mut self, invalid: bool, cx: &mut Context<Self>) {
        if self.force_invalid == invalid {
            return;
        }
        self.force_invalid = invalid;
        cx.notify();
    }

    pub fn value(&self) -> String {
        self.state.value()
    }

    pub fn focus_first_open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.state.focus_first_open();
        window.focus(&self.focus_handle, cx);
        cx.notify();
    }

    pub fn focus_segment(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.state.focus_segment(index);
        window.focus(&self.focus_handle, cx);
        cx.notify();
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let ks = &event.keystroke;
        if ks.modifiers.control || ks.modifiers.alt || ks.modifiers.platform {
            return;
        }
        if self.state.active.is_none() {
            self.state.focus_first_open();
        }
        match ks.key.as_str() {
            "backspace" => {
                if self.state.backspace() {
                    cx.emit(SegmentedFieldEvent::Change(self.state.value()));
                    cx.notify();
                }
                cx.stop_propagation();
            }
            "left" => {
                if self.state.move_left() {
                    cx.notify();
                }
                cx.stop_propagation();
            }
            "right" => {
                if self.state.move_right() {
                    cx.notify();
                }
                cx.stop_propagation();
            }
            "up" | "down" => {
                let dir = if ks.key == "up" { 1 } else { -1 };
                if self.state.step(dir) {
                    cx.emit(SegmentedFieldEvent::Change(self.state.value()));
                    cx.notify();
                }
                cx.stop_propagation();
            }
            "enter" => {
                if let Some(idx) = self.state.active
                    && self.state.segments[idx].normalize()
                {
                    cx.emit(SegmentedFieldEvent::Change(self.state.value()));
                }
                cx.emit(SegmentedFieldEvent::Accept);
                cx.stop_propagation();
            }
            "escape" | "tab" => {}
            _ => {
                if let Some(ch) = ks.key_char.as_deref().and_then(|s| s.chars().next()) {
                    let (edited, completed) = self.state.type_char(ch);
                    if edited {
                        cx.emit(SegmentedFieldEvent::Change(self.state.value()));
                        cx.notify();
                    }
                    if completed {
                        cx.emit(SegmentedFieldEvent::Completed);
                    }
                    cx.stop_propagation();
                }
            }
        }
    }

    fn on_scroll(&mut self, event: &ScrollEvent, window: &mut Window, cx: &mut Context<Self>) {
        if !self.focus_handle.is_focused(window) {
            return;
        }
        let dy = match event.delta {
            ScrollDelta::Pixels(p) => f32::from(p.y),
            ScrollDelta::Lines(l) => l.y,
        };
        if dy == 0.0 {
            return;
        }
        if self.state.step(if dy > 0.0 { 1 } else { -1 }) {
            cx.emit(SegmentedFieldEvent::Change(self.state.value()));
            cx.notify();
            cx.stop_propagation();
        }
    }
}

impl Render for DateField {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let focused = self.focus_handle.is_focused(window);
        let invalid = self.state.is_broken() || self.force_invalid;
        let t = &self.theme;
        let border = if invalid {
            t.error
        } else if focused {
            t.color_accent
        } else {
            with_alpha(t.color_alt, 0.12)
        };
        let value = self.state.value();
        let hint = if value.is_empty() {
            String::new()
        } else {
            editor_dates::relative_day_label(&value, self.today)
        };

        let render_seg = |idx: usize, min_w: Pixels, cx: &mut Context<Self>| {
            let seg = &self.state.segments[idx];
            let active = focused && self.state.active == Some(idx);
            let bg = if active && seg.selected_all {
                with_alpha(t.color_accent, 0.35)
            } else if active {
                with_alpha(t.color_accent, 0.14)
            } else {
                transparent_black()
            };
            let display = if seg.text.is_empty() {
                SharedString::from(seg.spec.placeholder)
            } else {
                SharedString::from(seg.text.clone())
            };
            let fg = if seg.text.is_empty() {
                with_alpha(t.color_alt, 0.6)
            } else {
                t.color
            };

            div()
                .id((self.id.clone(), idx))
                .min_w(min_w)
                .px(t.em(0.08))
                .py(t.em(0.1))
                .rounded(t.radius(0.25))
                .bg(bg)
                .flex()
                .items_center()
                .justify_center()
                .text_color(fg)
                .text_size(t.field_font_size())
                .cursor_text()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _ev, window, cx| {
                        this.focus_segment(idx, window, cx);
                        cx.stop_propagation();
                    }),
                )
                .child(display)
        };

        let sep = || {
            div()
                .text_color(t.color_alt)
                .text_size(t.field_font_size())
                .child(".")
        };

        let mut row = div()
            .id(self.id.clone())
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::on_key_down))
            .on_scroll(cx.listener(Self::on_scroll))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _ev, window, cx| {
                    this.focus_first_open(window, cx);
                }),
            )
            .flex_1()
            .h(t.field_height())
            .px(t.field_inset())
            .rounded(t.radius(0.55))
            .border_1()
            .border_color(border)
            .bg(t.background_accent)
            .flex()
            .flex_row()
            .items_center()
            .gap(t.em(0.04))
            .overflow_hidden()
            .cursor_text();

        if !self.caption.is_empty() {
            row = row.child(
                div()
                    .w(t.em(2.8))
                    .flex_shrink_0()
                    .text_color(t.color_alt)
                    .text_size(t.caption_font_size())
                    .child(self.caption),
            );
        }

        row = row
            .child(render_seg(0, t.em(1.3), cx))
            .child(sep())
            .child(render_seg(1, t.em(1.3), cx))
            .child(sep())
            .child(render_seg(2, t.em(2.4), cx))
            .child(div().flex_1());

        if !hint.is_empty() {
            row = row.child(
                div()
                    .flex_shrink_0()
                    .text_color(t.color_alt)
                    .text_size(t.caption_font_size())
                    .child(hint),
            );
        }

        row
    }
}

pub struct TimeField {
    id: SharedString,
    state: TimeFieldState,
    force_invalid: bool,
    list_open: bool,
    focus_handle: FocusHandle,
    theme: UiTheme,
    _blur_sub: Option<Subscription>,
}

impl EventEmitter<SegmentedFieldEvent> for TimeField {}

impl Focusable for TimeField {
    fn focus_handle(&self, _cx: &gpui::App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl TimeField {
    pub fn new(
        id: impl Into<SharedString>,
        theme: UiTheme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus_handle = cx.focus_handle();
        let blur_sub = cx.on_blur(&focus_handle, window, |this, _window, cx| {
            if this.state.blur() {
                cx.emit(SegmentedFieldEvent::Change(this.state.value()));
            }
            cx.notify();
        });
        Self {
            id: id.into(),
            state: TimeFieldState::new(),
            force_invalid: false,
            list_open: false,
            focus_handle,
            theme,
            _blur_sub: Some(blur_sub),
        }
    }

    pub fn set_time(&mut self, time: &str, cx: &mut Context<Self>) {
        if self.state.value() == time && !time.is_empty() {
            return;
        }
        self.state.set_time(time);
        cx.notify();
    }

    pub fn set_force_invalid(&mut self, invalid: bool, cx: &mut Context<Self>) {
        if self.force_invalid == invalid {
            return;
        }
        self.force_invalid = invalid;
        cx.notify();
    }

    pub fn set_list_open(&mut self, open: bool, cx: &mut Context<Self>) {
        if self.list_open == open {
            return;
        }
        self.list_open = open;
        cx.notify();
    }

    pub fn value(&self) -> String {
        self.state.value()
    }

    pub fn is_focused(&self, window: &Window) -> bool {
        self.focus_handle.is_focused(window)
    }

    pub fn focus_first_open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.state.focus_first_open();
        window.focus(&self.focus_handle, cx);
        cx.notify();
    }

    pub fn focus_segment(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.state.focus_segment(index);
        window.focus(&self.focus_handle, cx);
        cx.notify();
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let ks = &event.keystroke;
        if ks.modifiers.alt && ks.key == "down" {
            cx.emit(SegmentedFieldEvent::OpenList);
            cx.stop_propagation();
            return;
        }
        if ks.modifiers.control || ks.modifiers.alt || ks.modifiers.platform {
            return;
        }
        if self.state.active.is_none() {
            self.state.focus_first_open();
        }
        match ks.key.as_str() {
            "backspace" => {
                if self.state.backspace() {
                    cx.emit(SegmentedFieldEvent::Change(self.state.value()));
                    cx.notify();
                }
                cx.stop_propagation();
            }
            "left" => {
                if self.state.move_left() {
                    cx.notify();
                }
                cx.stop_propagation();
            }
            "right" => {
                if self.state.move_right() {
                    cx.notify();
                }
                cx.stop_propagation();
            }
            "up" | "down" => {
                let dir = if ks.key == "up" { 1 } else { -1 };
                if self.state.step(dir) {
                    cx.emit(SegmentedFieldEvent::Change(self.state.value()));
                    cx.notify();
                }
                cx.stop_propagation();
            }
            "enter" => {
                if let Some(idx) = self.state.active
                    && self.state.segments[idx].normalize()
                {
                    cx.emit(SegmentedFieldEvent::Change(self.state.value()));
                }
                cx.emit(SegmentedFieldEvent::Accept);
                cx.stop_propagation();
            }
            "escape" | "tab" => {}
            _ => {
                if let Some(ch) = ks.key_char.as_deref().and_then(|s| s.chars().next()) {
                    let (edited, completed) = self.state.type_char(ch);
                    if edited {
                        cx.emit(SegmentedFieldEvent::Change(self.state.value()));
                        cx.notify();
                    }
                    if completed {
                        cx.emit(SegmentedFieldEvent::Completed);
                    }
                    cx.stop_propagation();
                }
            }
        }
    }

    fn on_scroll(&mut self, event: &ScrollEvent, window: &mut Window, cx: &mut Context<Self>) {
        if !self.focus_handle.is_focused(window) {
            return;
        }
        let dy = match event.delta {
            ScrollDelta::Pixels(p) => f32::from(p.y),
            ScrollDelta::Lines(l) => l.y,
        };
        if dy == 0.0 {
            return;
        }
        if self.state.step(if dy > 0.0 { 1 } else { -1 }) {
            cx.emit(SegmentedFieldEvent::Change(self.state.value()));
            cx.notify();
            cx.stop_propagation();
        }
    }
}

impl Render for TimeField {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let focused = self.focus_handle.is_focused(window) || self.list_open;
        let invalid = self.state.is_broken() || self.force_invalid;
        let t = &self.theme;
        let border = if invalid {
            t.error
        } else if focused {
            t.color_accent
        } else {
            with_alpha(t.color_alt, 0.12)
        };

        let render_seg = |idx: usize, cx: &mut Context<Self>| {
            let seg = &self.state.segments[idx];
            let active = self.focus_handle.is_focused(window) && self.state.active == Some(idx);
            let bg = if active && seg.selected_all {
                with_alpha(t.color_accent, 0.35)
            } else if active {
                with_alpha(t.color_accent, 0.14)
            } else {
                transparent_black()
            };
            let display = if seg.text.is_empty() {
                SharedString::from(seg.spec.placeholder)
            } else {
                SharedString::from(seg.text.clone())
            };
            let fg = if seg.text.is_empty() {
                with_alpha(t.color_alt, 0.6)
            } else {
                t.color
            };

            div()
                .id((self.id.clone(), idx))
                .min_w(t.em(1.2))
                .px(t.em(0.06))
                .py(t.em(0.1))
                .rounded(t.radius(0.25))
                .bg(bg)
                .flex()
                .items_center()
                .justify_center()
                .text_color(fg)
                .text_size(t.field_font_size())
                .cursor_text()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _ev, window, cx| {
                        this.focus_segment(idx, window, cx);
                        cx.stop_propagation();
                    }),
                )
                .child(display)
        };

        div()
            .id(self.id.clone())
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::on_key_down))
            .on_scroll(cx.listener(Self::on_scroll))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _ev, window, cx| {
                    this.focus_segment(0, window, cx);
                    cx.emit(SegmentedFieldEvent::OpenList);
                }),
            )
            .w(t.em(5.6))
            .flex_shrink_0()
            .h(t.field_height())
            .pl(t.field_inset())
            .pr(px(f32::from(t.field_inset()) * 0.7))
            .rounded(t.radius(0.55))
            .border_1()
            .border_color(border)
            .bg(t.background_accent)
            .flex()
            .flex_row()
            .items_center()
            .gap(t.em(0.04))
            .cursor_pointer()
            .child(render_seg(0, cx))
            .child(
                div()
                    .text_color(t.color_alt)
                    .text_size(t.field_font_size())
                    .pb(t.em(0.05))
                    .child(":"),
            )
            .child(render_seg(1, cx))
            .child(div().flex_1())
            .child(
                div()
                    .text_color(t.color_alt)
                    .text_size(t.em(0.7))
                    .child(if self.list_open { "▴" } else { "▾" }),
            )
    }
}
