pub mod segmented_field;
pub mod text_input;

use gpui::{
    ClickEvent, ElementId, FocusHandle, FontWeight, Hsla, InteractiveElement, IntoElement,
    ParentElement, Pixels, SharedString, StatefulInteractiveElement, Styled, Window, div, px,
    transparent_black,
};

use crate::{
    types::EventItem,
    views::theme::{UiTheme, brighter, rgb_to_hsla, with_alpha},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonTone {
    Primary,
    Danger,
    Selected,
    Quiet,
    Neutral,
}

#[allow(clippy::too_many_arguments)]
pub fn button(
    id: impl Into<ElementId>,
    text: impl Into<SharedString>,
    tone: ButtonTone,
    theme: &UiTheme,
    height: Pixels,
    font_size: Pixels,
    left_aligned: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> gpui::Stateful<gpui::Div> {
    let filled = matches!(tone, ButtonTone::Primary | ButtonTone::Danger);
    let idle_bg = match tone {
        ButtonTone::Primary => theme.color_accent,
        ButtonTone::Danger => theme.error,
        ButtonTone::Selected => theme.background_alt,
        ButtonTone::Quiet => transparent_black(),
        ButtonTone::Neutral => theme.background_accent,
    };
    let hover_bg = match tone {
        ButtonTone::Primary => brighter(theme.color_accent, 0.08),
        ButtonTone::Neutral | ButtonTone::Quiet => theme.background_alt,
        _ => idle_bg,
    };
    let text_color = if filled {
        theme.background
    } else if tone == ButtonTone::Selected {
        theme.color_accent
    } else if tone == ButtonTone::Quiet {
        theme.color_alt
    } else {
        theme.color
    };
    let hover_text_color = if filled {
        theme.background
    } else if tone == ButtonTone::Selected {
        theme.color_accent
    } else {
        theme.color
    };
    let weight = if tone == ButtonTone::Quiet {
        FontWeight::NORMAL
    } else {
        FontWeight::SEMIBOLD
    };

    let mut el = div()
        .id(id)
        .flex()
        .flex_row()
        .items_center()
        .h(height)
        .px(theme.em(0.8))
        .rounded(theme.radius(0.55))
        .bg(idle_bg)
        .text_color(text_color)
        .text_size(font_size)
        .font_weight(weight)
        .whitespace_nowrap()
        .overflow_hidden()
        .cursor_pointer()
        .hover(move |s| s.bg(hover_bg).text_color(hover_text_color))
        .on_click(on_click);

    if left_aligned {
        el = el.justify_start();
    } else {
        el = el.justify_center();
    }

    el.child(text.into())
}

pub fn icon_button(
    id: impl Into<ElementId>,
    glyph: &'static str,
    theme: &UiTheme,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> gpui::Stateful<gpui::Div> {
    let hover_bg = theme.background_alt;
    let hover_fg = theme.color;
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .w(theme.em(2.2))
        .h(theme.em(2.2))
        .rounded(theme.radius(0.55))
        .text_color(theme.color_alt)
        .text_size(theme.em(1.3))
        .cursor_pointer()
        .hover(move |s| s.bg(hover_bg).text_color(hover_fg))
        .on_click(on_click)
        .child(glyph)
}

pub fn back_link(
    id: impl Into<ElementId>,
    text: impl Into<SharedString>,
    theme: &UiTheme,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> gpui::Stateful<gpui::Div> {
    let hover_bg = theme.background_alt;
    let label = format!("‹  {}", text.into());
    div()
        .id(id)
        .flex()
        .flex_row()
        .items_center()
        .h(theme.em(1.6))
        .px(theme.em(0.3))
        .rounded(theme.radius(0.45))
        .text_color(theme.color_accent)
        .text_size(theme.body_font_size())
        .cursor_pointer()
        .hover(move |s| s.bg(hover_bg))
        .on_click(on_click)
        .child(
            div()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .child(label),
        )
}

pub fn segmented_track(
    id_prefix: &'static str,
    labels: &[&'static str],
    selected_index: usize,
    focus_handle: Option<&FocusHandle>,
    focused: bool,
    theme: &UiTheme,
    on_select: impl Fn(usize, &mut Window, &mut gpui::App) + Clone + 'static,
) -> impl IntoElement {
    let border = if focused {
        theme.color_accent
    } else {
        with_alpha(theme.color_alt, 0.08)
    };
    let count = labels.len();

    let mut track = div()
        .id(id_prefix)
        .flex()
        .flex_row()
        .items_center()
        .h(theme.em(2.2))
        .p(theme.em(0.18))
        .gap(theme.em(0.18))
        .rounded(theme.radius(0.5))
        .bg(theme.background_accent)
        .border_1()
        .border_color(border);

    if let Some(handle) = focus_handle {
        let on_select_key = on_select.clone();
        track = track
            .track_focus(handle)
            .on_key_down(move |ev, window, cx| {
                if count == 0 {
                    return;
                }
                let delta = match ev.keystroke.key.as_str() {
                    "right" => 1,
                    "left" => count - 1,
                    _ => return,
                };
                on_select_key((selected_index + delta) % count, window, cx);
                cx.stop_propagation();
            });
    }

    for (index, label) in labels.iter().enumerate() {
        let is_selected = index == selected_index;
        let bg = if is_selected {
            theme.background_alt
        } else {
            transparent_black()
        };
        let hover_bg = if is_selected {
            theme.background_alt
        } else {
            with_alpha(theme.background_alt, 0.45)
        };
        let fg = if is_selected {
            theme.color
        } else {
            theme.color_alt
        };
        let hover_fg = theme.color;
        let cb = on_select.clone();

        track = track.child(
            div()
                .id((id_prefix, index))
                .flex_1()
                .min_w(theme.em(3.8))
                .h_full()
                .flex()
                .items_center()
                .justify_center()
                .rounded(theme.radius(0.4))
                .bg(bg)
                .text_color(fg)
                .text_size(theme.body_font_size())
                .cursor_pointer()
                .hover(move |s| s.bg(hover_bg).text_color(hover_fg))
                .on_click(move |_ev, window, cx| cb(index, window, cx))
                .child(
                    div()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .px(theme.em(0.25))
                        .child(*label),
                ),
        );
    }

    track
}

pub fn checkbox(
    id: impl Into<ElementId>,
    text: &'static str,
    checked: bool,
    theme: &UiTheme,
    on_toggle: impl Fn(bool, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    let box_bg = if checked {
        theme.color_accent
    } else {
        transparent_black()
    };
    let box_border = if checked {
        theme.color_accent
    } else {
        with_alpha(theme.color_alt, 0.5)
    };
    let fg = if checked {
        theme.color
    } else {
        theme.color_alt
    };
    let hover_fg = theme.color;

    div()
        .id(id)
        .flex()
        .flex_row()
        .items_center()
        .h(theme.em(1.6))
        .gap(theme.em(0.45))
        .pr(theme.em(0.3))
        .rounded(theme.radius(0.25))
        .cursor_pointer()
        .text_color(fg)
        .hover(move |s| s.text_color(hover_fg))
        .on_click(move |_ev, window, cx| on_toggle(!checked, window, cx))
        .child(
            div()
                .w(theme.em(0.95))
                .h(theme.em(0.95))
                .flex()
                .items_center()
                .justify_center()
                .rounded(theme.radius(0.2))
                .border_1()
                .border_color(box_border)
                .bg(box_bg)
                .text_color(theme.background)
                .text_size(theme.em(0.68))
                .font_weight(FontWeight::BOLD)
                .child(if checked { "✓" } else { "" }),
        )
        .child(div().text_size(theme.field_font_size()).child(text))
}

pub fn visibility_switch(
    id: impl Into<ElementId>,
    on: bool,
    theme: &UiTheme,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    let track_bg = if on {
        theme.color_accent
    } else {
        theme.background_alt
    };
    let border = if on {
        theme.color_accent
    } else {
        theme.color_alt
    };
    let knob = theme.em(0.72);
    let pad = theme.em(0.15);

    let mut switch = div()
        .id(id)
        .flex()
        .flex_row()
        .items_center()
        .w(theme.em(1.8))
        .h(theme.em(1.05))
        .px(pad)
        .rounded_full()
        .bg(track_bg)
        .border_1()
        .border_color(border)
        .cursor_pointer()
        .on_click(on_click);

    if on {
        switch = switch.justify_end();
    } else {
        switch = switch.justify_start();
    }

    switch.child(div().w(knob).h(knob).rounded_full().bg(theme.background))
}

#[allow(clippy::too_many_arguments)]
pub fn select_field(
    id: impl Into<ElementId>,
    text: impl Into<SharedString>,
    dot_color: Hsla,
    open: bool,
    invalid: bool,
    focus_handle: &FocusHandle,
    focused: bool,
    theme: &UiTheme,
    on_toggle: impl Fn(&mut Window, &mut gpui::App) + Clone + 'static,
) -> impl IntoElement {
    let is_focused = open || focused;
    let border = if invalid {
        theme.error
    } else if is_focused {
        theme.color_accent
    } else {
        with_alpha(theme.color_alt, 0.12)
    };
    let hover_bg = if open {
        theme.background_accent
    } else {
        with_alpha(theme.background_alt, 0.6)
    };
    let on_click_cb = on_toggle.clone();
    let on_key_cb = on_toggle;

    div()
        .id(id)
        .track_focus(focus_handle)
        .on_key_down(move |ev, window, cx| {
            let key = ev.keystroke.key.as_str();
            if key == "space" || key == "enter" || (!open && key == "down") {
                on_key_cb(window, cx);
                cx.stop_propagation();
            }
        })
        .on_click(move |_ev, window, cx| on_click_cb(window, cx))
        .w_full()
        .h(theme.field_height())
        .px(theme.field_inset())
        .gap(theme.em(0.45))
        .rounded(theme.radius(0.55))
        .border_1()
        .border_color(border)
        .bg(theme.background_accent)
        .flex()
        .flex_row()
        .items_center()
        .cursor_pointer()
        .hover(move |s| s.bg(hover_bg))
        .child(
            div()
                .w(theme.em(0.5))
                .h(theme.em(0.5))
                .flex_shrink_0()
                .rounded_full()
                .bg(dot_color),
        )
        .child(
            div()
                .flex_1()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .text_color(theme.color)
                .text_size(theme.field_font_size())
                .child(text.into()),
        )
        .child(
            div()
                .text_color(theme.color_alt)
                .text_size(theme.caption_font_size())
                .child(if open { "▴" } else { "▾" }),
        )
}

#[allow(clippy::too_many_arguments)]
pub fn popover_row(
    id: impl Into<ElementId>,
    text: impl Into<SharedString>,
    detail: impl Into<SharedString>,
    dot_color: Option<Hsla>,
    selected: bool,
    highlighted: bool,
    height: Pixels,
    theme: &UiTheme,
    on_pick: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
    on_hover: impl Fn(&bool, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    let bg = if highlighted {
        theme.background_alt
    } else {
        transparent_black()
    };
    let hover_bg = theme.background_alt;
    let detail_str = detail.into();

    let mut row = div()
        .id(id)
        .flex()
        .flex_row()
        .items_center()
        .w_full()
        .h(height)
        .px(theme.em(0.5))
        .gap(theme.em(0.45))
        .rounded(theme.radius(0.35))
        .bg(bg)
        .cursor_pointer()
        .hover(move |s| s.bg(hover_bg))
        .on_hover(on_hover)
        .on_click(on_pick);

    if let Some(dot) = dot_color {
        row = row.child(
            div()
                .w(theme.em(0.5))
                .h(theme.em(0.5))
                .flex_shrink_0()
                .rounded_full()
                .bg(dot),
        );
    }

    row = row.child(
        div()
            .overflow_hidden()
            .whitespace_nowrap()
            .text_ellipsis()
            .text_color(theme.color)
            .text_size(theme.body_font_size())
            .font_weight(if selected {
                FontWeight::SEMIBOLD
            } else {
                FontWeight::NORMAL
            })
            .child(text.into()),
    );

    if !detail_str.is_empty() {
        row = row.child(
            div()
                .flex_1()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_color(theme.color_alt)
                .text_size(theme.caption_font_size())
                .child(detail_str),
        );
    } else {
        row = row.child(div().flex_1());
    }

    if selected {
        row = row.child(
            div()
                .text_color(theme.color_accent)
                .text_size(theme.body_font_size())
                .child("✓"),
        );
    }

    row
}

pub fn event_chip(
    id: impl Into<ElementId>,
    event: &EventItem,
    in_month: bool,
    theme: &UiTheme,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> gpui::Stateful<gpui::Div> {
    let color = rgb_to_hsla(event.color);
    let dot_color = if in_month {
        color
    } else {
        with_alpha(color, 0.6)
    };
    let text_color = if in_month {
        theme.color
    } else {
        with_alpha(theme.color, 0.6)
    };
    let hover_bg = with_alpha(theme.background_alt, 0.6);
    let dot_size = px((theme.em * 0.3).max(3.0));

    div()
        .id(id)
        .flex()
        .flex_row()
        .items_center()
        .h(theme.em(1.25))
        .px(theme.em(0.2))
        .gap(theme.em(0.35))
        .rounded(theme.radius(0.35))
        .overflow_hidden()
        .cursor_pointer()
        .hover(move |s| s.bg(hover_bg))
        .on_click(on_click)
        .child(
            div()
                .w(dot_size)
                .h(dot_size)
                .flex_shrink_0()
                .rounded_full()
                .bg(dot_color),
        )
        .child(
            div()
                .flex_1()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .text_color(text_color)
                .text_size(theme.em(0.75))
                .child(SharedString::from(event.title.clone())),
        )
}

#[allow(clippy::too_many_arguments)]
pub fn event_bar(
    id: impl Into<ElementId>,
    event: &EventItem,
    continues_before: bool,
    continues_after: bool,
    height: Pixels,
    theme: &UiTheme,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> gpui::Stateful<gpui::Div> {
    let color = rgb_to_hsla(event.color);
    let idle_bg = with_alpha(color, 0.22);
    let hover_bg = with_alpha(color, 0.32);
    let r = theme.radius(0.3);
    let start_r = if continues_before { px(0.0) } else { r };
    let end_r = if continues_after { px(0.0) } else { r };

    let mut bar = div()
        .id(id)
        .flex()
        .flex_row()
        .items_center()
        .h(height)
        .rounded_tl(start_r)
        .rounded_bl(start_r)
        .rounded_tr(end_r)
        .rounded_br(end_r)
        .bg(idle_bg)
        .overflow_hidden()
        .cursor_pointer()
        .hover(move |s| s.bg(hover_bg))
        .on_click(on_click);

    if !continues_before {
        bar = bar.child(
            div()
                .w(px((theme.em * 0.14).max(2.0)))
                .h_full()
                .flex_shrink_0()
                .bg(color),
        );
    }

    bar.child(
        div()
            .flex_1()
            .pl(theme.em(0.35))
            .pr(theme.em(0.2))
            .overflow_hidden()
            .whitespace_nowrap()
            .text_ellipsis()
            .text_color(theme.color)
            .text_size(theme.em(0.75))
            .child(SharedString::from(event.title.clone())),
    )
}
