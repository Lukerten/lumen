use calendar::RecurrenceScope;
use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement, ScrollHandle,
    SharedString, StatefulInteractiveElement, Styled, div,
};

use crate::{
    types::EditorAction,
    view_model::{CalendarViewModel, Intent},
    views::{
        CalendarAppView,
        controls::{ButtonTone, back_link, button},
        theme::{UiTheme, rgb_to_hsla, with_alpha},
    },
};

pub fn render_details_panel(
    vm: &CalendarViewModel,
    scroll: &ScrollHandle,
    theme: &UiTheme,
    cx: &Context<CalendarAppView>,
) -> impl IntoElement + use<> {
    let t = theme;
    let sidebar = vm.sidebar();
    let Some(event) = sidebar.selected_event.as_ref() else {
        return div().size_full();
    };
    let color = rgb_to_hsla(event.color);
    let time_meta = if event.recurring {
        format!(
            "{} · {} · ↻ repeats",
            event.time_label, event.duration_label
        )
    } else {
        format!("{} · {}", event.time_label, event.duration_label)
    };
    let description_text = if !sidebar.details.loaded {
        "Loading event details…".to_string()
    } else if !sidebar.details.description.is_empty() {
        sidebar.details.description.clone()
    } else {
        "No description".to_string()
    };

    let btn_h = t.em(2.2);
    let btn_font = t.body_font_size();

    let mut content = div()
        .id("details-scroll")
        .flex_1()
        .w_full()
        .overflow_y_scroll()
        .track_scroll(scroll)
        .flex()
        .flex_col()
        .gap(t.em(0.8))
        .child(
            div()
                .text_color(t.color)
                .text_size(t.title_font_size())
                .font_weight(FontWeight::SEMIBOLD)
                .child(SharedString::from(event.title.clone())),
        )
        .child(
            div()
                .text_color(t.color_alt)
                .text_size(t.body_font_size())
                .child(time_meta),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(t.em(0.45))
                .child(
                    div()
                        .w(t.em(0.55))
                        .h(t.em(0.55))
                        .flex_shrink_0()
                        .rounded_full()
                        .bg(color),
                )
                .child(
                    div()
                        .text_color(t.color_alt)
                        .text_size(t.body_font_size())
                        .child(SharedString::from(event.calendar_name.clone())),
                ),
        );

    if !sidebar.details.location.is_empty() {
        content = content.child(
            div()
                .text_color(t.color_alt)
                .text_size(t.body_font_size())
                .child(format!("⌖  {}", sidebar.details.location)),
        );
    }

    content = content
        .child(
            div()
                .text_color(t.color)
                .text_size(t.body_font_size())
                .child(description_text),
        )
        .child(div().h(t.em(0.3)))
        .child(
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .gap(t.em(0.4))
                .child(button(
                    "details-edit-btn",
                    "Edit",
                    ButtonTone::Neutral,
                    t,
                    btn_h,
                    btn_font,
                    false,
                    cx.listener(|this, _ev, _window, cx| {
                        this.dispatch(Intent::OpenEditor(EditorAction::Edit), cx);
                    }),
                ))
                .child(button(
                    "details-move-btn",
                    "Move",
                    ButtonTone::Neutral,
                    t,
                    btn_h,
                    btn_font,
                    false,
                    cx.listener(|this, _ev, _window, cx| {
                        this.dispatch(Intent::OpenEditor(EditorAction::Move), cx);
                    }),
                ))
                .child(button(
                    "details-delete-btn",
                    if sidebar.confirming_delete {
                        "Cancel delete"
                    } else {
                        "Delete event…"
                    },
                    ButtonTone::Neutral,
                    t,
                    btn_h,
                    btn_font,
                    false,
                    cx.listener(|this, _ev, _window, cx| {
                        this.dispatch(Intent::ToggleDeleteConfirm, cx);
                    }),
                )),
        );

    if sidebar.confirming_delete {
        let recurring = event.recurring;
        let scope = sidebar.delete_scope.unwrap_or(RecurrenceScope::All);
        let mut confirm = div()
            .w_full()
            .rounded(t.radius(0.6))
            .border_1()
            .border_color(with_alpha(t.error, 0.4))
            .bg(with_alpha(t.error, 0.08))
            .p(t.em(0.6))
            .flex()
            .flex_col()
            .gap(t.em(0.5))
            .child(
                div()
                    .text_color(t.color)
                    .text_size(t.body_font_size())
                    .child(if recurring {
                        "Delete which occurrences?"
                    } else {
                        "Delete this event?"
                    }),
            );

        if recurring {
            let scopes = [
                (RecurrenceScope::All, "All events", "del-scope-all"),
                (
                    RecurrenceScope::Upcoming,
                    "This & future",
                    "del-scope-upcoming",
                ),
                (RecurrenceScope::Instance, "This only", "del-scope-instance"),
            ];
            let mut scope_col = div().flex().flex_col().gap(t.em(0.25));
            for (sc, label, id) in scopes {
                let selected = scope == sc;
                let prefix = if selected { "✓  " } else { "    " };
                scope_col = scope_col.child(button(
                    id,
                    format!("{prefix}{label}"),
                    if selected {
                        ButtonTone::Selected
                    } else {
                        ButtonTone::Neutral
                    },
                    t,
                    btn_h,
                    btn_font,
                    true,
                    cx.listener(move |this, _ev, _window, cx| {
                        this.dispatch(Intent::SetDeleteScope(sc), cx);
                    }),
                ));
            }
            confirm = confirm.child(scope_col);
        }

        confirm = confirm.child(
            div()
                .flex()
                .flex_row()
                .justify_end()
                .gap(t.em(0.4))
                .child(button(
                    "del-keep-btn",
                    "Keep",
                    ButtonTone::Neutral,
                    t,
                    btn_h,
                    btn_font,
                    false,
                    cx.listener(|this, _ev, _window, cx| {
                        this.dispatch(Intent::ToggleDeleteConfirm, cx);
                    }),
                ))
                .child(button(
                    "del-confirm-btn",
                    "Delete",
                    ButtonTone::Danger,
                    t,
                    btn_h,
                    btn_font,
                    false,
                    cx.listener(|this, _ev, _window, cx| {
                        this.dispatch(Intent::ConfirmDelete, cx);
                    }),
                )),
        );

        content = content.child(confirm);
    }

    div()
        .size_full()
        .flex()
        .flex_col()
        .gap(t.em(0.5))
        .child(back_link(
            "details-back-link",
            sidebar.selected_date_label.clone(),
            t,
            cx.listener(|this, _ev, _window, cx| {
                this.dispatch(Intent::ClosePanel, cx);
            }),
        ))
        .child(content)
}
