use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement, ScrollHandle,
    SharedString, StatefulInteractiveElement, Styled, div,
};

use crate::{
    types::EventItem,
    view_model::{CalendarViewModel, Intent},
    views::{
        CalendarAppView,
        theme::{UiTheme, rgb_to_hsla, with_alpha},
    },
};

pub fn render_agenda_panel(
    vm: &CalendarViewModel,
    scroll: &ScrollHandle,
    theme: &UiTheme,
    cx: &Context<CalendarAppView>,
) -> impl IntoElement + use<> {
    let t = theme;
    let sidebar = vm.sidebar();
    let count = sidebar.agenda.len();
    let count_label = if count == 1 {
        "1 event".to_string()
    } else {
        format!("{count} events")
    };

    let list_body = if sidebar.agenda.is_empty() {
        div()
            .flex_1()
            .w_full()
            .flex()
            .items_center()
            .justify_center()
            .text_color(t.color_alt)
            .text_size(t.body_font_size())
            .child("No events on this day")
            .into_any_element()
    } else {
        div()
            .id("agenda-scroll")
            .flex_1()
            .w_full()
            .overflow_y_scroll()
            .track_scroll(scroll)
            .flex()
            .flex_col()
            .gap(t.em(0.45))
            .children(
                sidebar
                    .agenda
                    .iter()
                    .enumerate()
                    .map(|(idx, event)| render_agenda_card(idx, event, t, cx)),
            )
            .into_any_element()
    };

    div()
        .size_full()
        .flex()
        .flex_col()
        .gap(t.em(0.65))
        .child(
            div()
                .flex_shrink_0()
                .flex()
                .flex_col()
                .gap(t.em(0.1))
                .child(
                    div()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_color(t.color)
                        .text_size(t.section_font_size())
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(SharedString::from(sidebar.selected_date_label.clone())),
                )
                .child(
                    div()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_color(t.color_alt)
                        .text_size(t.body_font_size())
                        .child(count_label),
                ),
        )
        .child(list_body)
}

fn render_agenda_card(
    idx: usize,
    event: &EventItem,
    theme: &UiTheme,
    cx: &Context<CalendarAppView>,
) -> impl IntoElement + use<> {
    let t = theme;
    let color = rgb_to_hsla(event.color);
    let subtitle = if event.all_day {
        event.calendar_name.clone()
    } else {
        format!("{} · {}", event.calendar_name, event.duration_label)
    };
    let clicked_key = event.key();

    div()
        .id(("agenda-card", idx))
        .w_full()
        .h(t.em(4.5))
        .flex_shrink_0()
        .rounded(t.radius(0.6))
        .border_1()
        .border_color(with_alpha(t.color_alt, 0.08))
        .bg(with_alpha(t.background_alt, 0.58))
        .hover(|s| s.bg(t.background_alt))
        .p(t.em(0.6))
        .flex()
        .flex_row()
        .gap(t.em(0.55))
        .cursor_pointer()
        .on_click(cx.listener(move |this, _ev, _window, cx| {
            this.dispatch(Intent::OpenEvent(clicked_key.clone()), cx);
        }))
        .child(
            div()
                .w(t.em(0.22))
                .h_full()
                .flex_shrink_0()
                .rounded_full()
                .bg(color),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .justify_center()
                .gap(t.em(0.1))
                .child(
                    div()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_color(t.color_alt)
                        .text_size(t.body_font_size())
                        .child(SharedString::from(event.time_label.clone())),
                )
                .child(
                    div()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_color(t.color)
                        .text_size(t.body_font_size())
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(SharedString::from(event.title.clone())),
                )
                .child(
                    div()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_color(t.color_alt)
                        .text_size(t.body_font_size())
                        .child(subtitle),
                ),
        )
}
