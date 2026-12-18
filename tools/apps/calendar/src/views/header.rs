use gpui::{Context, FontWeight, IntoElement, ParentElement, SharedString, Styled, div};

use crate::{
    types::{EditorAction, ViewMode},
    view_model::{CalendarViewModel, Intent},
    views::{
        CalendarAppView,
        controls::{ButtonTone, button, icon_button, segmented_track},
        theme::UiTheme,
    },
};

pub fn render_header(
    vm: &CalendarViewModel,
    theme: &UiTheme,
    cx: &Context<CalendarAppView>,
) -> impl IntoElement + use<> {
    let t = theme;
    let h = vm.header();
    let has_error = !h.error.is_empty();
    let status = if has_error {
        SharedString::from(h.error.clone())
    } else {
        SharedString::from(h.status.clone())
    };
    let status_color = if has_error { t.error } else { t.color_alt };

    div()
        .w_full()
        .h(t.em(3.0))
        .flex()
        .flex_row()
        .items_center()
        .gap(t.em(0.75))
        .child(
            div()
                .flex_shrink_0()
                .text_color(t.color)
                .text_size(t.title_font_size())
                .font_weight(FontWeight::SEMIBOLD)
                .child(SharedString::from(h.title.clone())),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .text_color(status_color)
                .text_size(t.body_font_size())
                .child(status),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(t.em(0.2))
                .child(icon_button(
                    "prev-period",
                    "‹",
                    t,
                    cx.listener(|this, _ev, _window, cx| {
                        this.dispatch(Intent::PreviousPeriod, cx);
                    }),
                ))
                .child(button(
                    "go-today",
                    "Today",
                    ButtonTone::Quiet,
                    t,
                    t.em(2.2),
                    t.body_font_size(),
                    false,
                    cx.listener(|this, _ev, _window, cx| {
                        this.dispatch(Intent::GoToday, cx);
                    }),
                ))
                .child(icon_button(
                    "next-period",
                    "›",
                    t,
                    cx.listener(|this, _ev, _window, cx| {
                        this.dispatch(Intent::NextPeriod, cx);
                    }),
                )),
        )
}

pub fn render_sidebar_controls(
    vm: &CalendarViewModel,
    theme: &UiTheme,
    cx: &Context<CalendarAppView>,
) -> impl IntoElement + use<> {
    let t = theme;
    let selected = usize::from(vm.header().view == ViewMode::Week);

    div()
        .w_full()
        .flex()
        .flex_row()
        .items_center()
        .gap(t.em(0.5))
        .child(div().flex_1().min_w_0().child(segmented_track(
            "view-mode-switch",
            &["Month", "Week"],
            selected,
            None,
            false,
            t,
            {
                let view = cx.entity().downgrade();
                move |idx, _window, app| {
                    let mode = if idx == 1 {
                        ViewMode::Week
                    } else {
                        ViewMode::Month
                    };
                    let _ = view.update(app, |this, cx| {
                        this.dispatch(Intent::SetView(mode), cx);
                    });
                }
            },
        )))
        .child(button(
            "new-event-btn",
            "+  New event",
            ButtonTone::Primary,
            t,
            t.em(2.2),
            t.body_font_size(),
            false,
            cx.listener(|this, _ev, _window, cx| {
                this.dispatch(Intent::OpenEditor(EditorAction::New), cx);
            }),
        ))
}
