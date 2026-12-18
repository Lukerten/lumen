use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div, px, relative, transparent_black,
};

use crate::{
    view_model::{CalendarViewModel, Intent},
    views::{
        CalendarAppView,
        controls::{event_bar, event_chip},
        theme::{UiTheme, with_alpha},
    },
};

const WEEKDAYS: [&str; 7] = ["MON", "TUE", "WED", "THU", "FRI", "SAT", "SUN"];
const MONTH_ROWS: usize = 6;
const DIMMED_ALPHA: f32 = 0.6;

pub fn render_month_view(
    vm: &CalendarViewModel,
    theme: &UiTheme,
    cx: &Context<CalendarAppView>,
) -> impl IntoElement + use<> {
    let t = theme;
    let month = vm.month();
    let inset = t.em(0.5);
    let top = t.em(0.4);
    let number_row = t.em(1.65);
    let event_row = t.em(1.25);
    let lane_gap = t.em(0.12);
    let first_lane_y = top + number_row + lane_gap;
    let line_color = with_alpha(t.color_alt, 0.09);

    let header_row = div()
        .w_full()
        .h(t.em(2.2))
        .flex()
        .flex_row()
        .items_center()
        .children(WEEKDAYS.iter().map(|label| {
            div()
                .flex_1()
                .pl(inset)
                .text_color(t.color_alt)
                .text_size(t.caption_font_size())
                .font_weight(FontWeight::SEMIBOLD)
                .child(*label)
        }));

    let mut rows = Vec::with_capacity(MONTH_ROWS);
    for row_idx in 0..MONTH_ROWS {
        let mut cells = Vec::with_capacity(7);
        for col_idx in 0..7 {
            let cell_index = row_idx * 7 + col_idx;
            let Some(cell) = month.cells.get(cell_index) else {
                continue;
            };
            let date = cell.date;
            let idle_bg = if cell.is_selected {
                with_alpha(t.color_accent, 0.1)
            } else {
                transparent_black()
            };
            let hover_bg = if cell.is_selected {
                with_alpha(t.color_accent, 0.14)
            } else {
                with_alpha(t.background_alt, 0.3)
            };
            let num_color = if cell.is_today {
                t.background
            } else if cell.is_selected {
                t.color_accent
            } else if cell.in_period {
                t.color
            } else {
                with_alpha(t.color_alt, DIMMED_ALPHA)
            };
            let num_weight = if cell.is_today || cell.is_selected {
                FontWeight::BOLD
            } else {
                FontWeight::SEMIBOLD
            };

            let number_el = if cell.is_today {
                div()
                    .px(t.em(0.28))
                    .h(t.em(1.4))
                    .rounded(t.radius(0.45))
                    .bg(t.color_accent)
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_color(num_color)
                    .font_weight(num_weight)
                    .child(SharedString::from(cell.day_label.clone()))
            } else {
                div()
                    .h(number_row)
                    .flex()
                    .items_center()
                    .text_color(num_color)
                    .font_weight(num_weight)
                    .child(SharedString::from(cell.day_label.clone()))
            };

            let mut top_bar = div()
                .w_full()
                .h(number_row)
                .mt(top)
                .px(if cell.is_today {
                    inset - t.em(0.28)
                } else {
                    inset
                })
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .child(number_el);

            if cell.overflow > 0 {
                top_bar = top_bar.child(
                    div()
                        .pr(if cell.is_today { t.em(0.28) } else { px(0.0) })
                        .text_color(t.color_alt)
                        .text_size(t.caption_font_size())
                        .child(SharedString::from(format!("+{}", cell.overflow))),
                );
            }

            cells.push(
                div()
                    .id(("month-cell", cell_index))
                    .flex_1()
                    .h_full()
                    .p(px(1.0))
                    .child(
                        div()
                            .size_full()
                            .rounded(t.radius(0.45))
                            .bg(idle_bg)
                            .hover(|s| s.bg(hover_bg))
                            .overflow_hidden()
                            .cursor_pointer()
                            .child(top_bar),
                    )
                    .on_click(cx.listener(move |this, _ev, _window, cx| {
                        this.dispatch(Intent::SelectDate(date), cx);
                    })),
            );
        }

        let mut overlays = Vec::new();
        for (item_idx, item) in month.items.iter().enumerate() {
            if item.row as usize != row_idx {
                continue;
            }
            let lane_y = first_lane_y + px(item.lane as f32 * f32::from(event_row + lane_gap));
            let cell_pos = (item.row as usize) * 7 + (item.column as usize);
            let in_month = month.cells.get(cell_pos).is_none_or(|c| c.in_period);
            let event_key = item.event.key();

            if item.is_bar {
                let left_pad = if item.continues_before {
                    px(0.0)
                } else {
                    px(f32::from(inset) * 0.5)
                };
                let right_pad = if item.continues_after {
                    px(0.0)
                } else {
                    px(f32::from(inset) * 0.5)
                };
                overlays.push(
                    div()
                        .absolute()
                        .left(relative(item.column as f32 / 7.0))
                        .w(relative(item.span as f32 / 7.0))
                        .top(lane_y)
                        .h(event_row)
                        .pl(left_pad)
                        .pr(right_pad)
                        .child(event_bar(
                            ("month-bar", item_idx),
                            &item.event,
                            item.continues_before,
                            item.continues_after,
                            event_row,
                            t,
                            cx.listener(move |this, _ev, _window, cx| {
                                this.dispatch(Intent::OpenEvent(event_key.clone()), cx);
                                cx.stop_propagation();
                            }),
                        )),
                );
            } else {
                let chip_inset = inset - t.em(0.2) + px(1.0);
                overlays.push(
                    div()
                        .absolute()
                        .left(relative(item.column as f32 / 7.0))
                        .w(relative(1.0 / 7.0))
                        .top(lane_y)
                        .h(event_row)
                        .px(chip_inset)
                        .child(event_chip(
                            ("month-chip", item_idx),
                            &item.event,
                            in_month,
                            t,
                            cx.listener(move |this, _ev, _window, cx| {
                                this.dispatch(Intent::OpenEvent(event_key.clone()), cx);
                                cx.stop_propagation();
                            }),
                        )),
                );
            }
        }

        rows.push(
            div()
                .flex_1()
                .w_full()
                .relative()
                .border_t_1()
                .border_color(line_color)
                .overflow_hidden()
                .child(div().size_full().flex().flex_row().children(cells))
                .children(overlays),
        );
    }

    div()
        .size_full()
        .flex()
        .flex_col()
        .gap(t.em(0.35))
        .child(header_row)
        .child(
            div()
                .flex_1()
                .w_full()
                .overflow_hidden()
                .flex()
                .flex_col()
                .children(rows),
        )
}
