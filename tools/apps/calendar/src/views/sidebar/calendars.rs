use std::collections::HashMap;

use gpui::{
    Context, FocusHandle, FontWeight, InteractiveElement, IntoElement, KeyDownEvent, MouseButton,
    MouseDownEvent, ParentElement, Pixels, ScrollHandle, SharedString, StatefulInteractiveElement,
    Styled, Window, div, px, transparent_black,
};

use crate::{
    types::PanelMode,
    view_model::{CalendarViewModel, Intent},
    views::{
        CalendarAppView,
        controls::visibility_switch,
        theme::{UiTheme, rgb_to_hsla, with_alpha},
    },
};

const VISIBLE_CALENDAR_ROWS: usize = 6;
const COLOR_PICKER_COLUMNS: usize = 4;

#[derive(Clone, Debug)]
pub struct CalendarDrag {
    pub from_index: usize,
    pub drop_index: usize,
    pub start_y: Pixels,
    pub dragging: bool,
}

impl CalendarDrag {
    pub fn update(
        &mut self,
        y: Pixels,
        row_height: Pixels,
        count: usize,
        threshold: Pixels,
    ) -> bool {
        let dy = f32::from(y) - f32::from(self.start_y);
        if !self.dragging && dy.abs() < f32::from(threshold) {
            return false;
        }
        self.dragging = true;
        let step = (dy / f32::from(row_height).max(1.0)).round() as isize;
        let target =
            (self.from_index as isize + step).clamp(0, count.saturating_sub(1) as isize) as usize;
        if self.drop_index != target {
            self.drop_index = target;
            return true;
        }
        true
    }
}

#[allow(clippy::too_many_arguments)]
pub fn render_visibility_list(
    vm: &CalendarViewModel,
    scroll: &ScrollHandle,
    drag: Option<&CalendarDrag>,
    color_picker_for: Option<&str>,
    grip_focus: &HashMap<String, FocusHandle>,
    theme: &UiTheme,
    window: &Window,
    cx: &Context<CalendarAppView>,
) -> impl IntoElement + use<> {
    let t = theme;
    let sidebar = vm.sidebar();
    if sidebar.panel != PanelMode::Agenda {
        return div();
    }
    let row_height = t.em(2.2);
    let visible_count = sidebar.calendars.len().min(VISIBLE_CALENDAR_ROWS);
    let list_height = px(visible_count as f32 * f32::from(row_height));
    let total_cals = sidebar.calendars.len();

    let rows = sidebar.calendars.iter().enumerate().map(|(index, cal)| {
        let cal_id = cal.id.clone();
        let cal_color = rgb_to_hsla(cal.color);
        let is_dragged = drag.is_some_and(|d| d.dragging && d.from_index == index);
        let drop_above =
            drag.is_some_and(|d| d.dragging && d.drop_index == index && index < d.from_index);
        let drop_below =
            drag.is_some_and(|d| d.dragging && d.drop_index == index && index > d.from_index);

        let grip_handle = grip_focus.get(&cal.id).cloned();
        let grip_focused = grip_handle.as_ref().is_some_and(|h| h.is_focused(window));

        let mut grip = div()
            .id(("cal-grip", index))
            .w(t.em(1.5))
            .h_full()
            .rounded(t.radius(0.45))
            .border_1()
            .border_color(if grip_focused {
                t.color_accent
            } else {
                transparent_black()
            })
            .flex()
            .items_center()
            .justify_center()
            .text_color(with_alpha(
                t.color_alt,
                if grip_focused || is_dragged {
                    0.9
                } else {
                    0.45
                },
            ))
            .hover(|s| s.text_color(with_alpha(t.color_alt, 0.9)))
            .text_size(t.em(0.85))
            .cursor_grab()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, ev: &MouseDownEvent, _window, cx| {
                    this.start_calendar_drag(index, ev.position.y, cx);
                    cx.stop_propagation();
                }),
            )
            .child("⠿");

        if let Some(handle) = grip_handle {
            let cal_id_key = cal_id.clone();
            grip = grip.track_focus(&handle).on_key_down(cx.listener(
                move |this, event: &KeyDownEvent, window, cx| {
                    let dir = match event.keystroke.key.as_str() {
                        "up" => -1isize,
                        "down" => 1isize,
                        _ => return,
                    };
                    let target = index as isize + dir;
                    if target >= 0 && (target as usize) < total_cals {
                        this.dispatch(
                            Intent::ReorderCalendars {
                                from: index,
                                to: target as usize,
                            },
                            cx,
                        );
                        this.focus_calendar_grip(&cal_id_key, window, cx);
                    }
                    cx.stop_propagation();
                },
            ));
        }

        let toggle_id_row = cal_id.clone();
        let toggle_id_sw = cal_id.clone();
        let picker_id = cal_id.clone();
        let picker_open = color_picker_for == Some(cal.id.as_str());

        let mut row = div()
            .id(("cal-row", index))
            .w_full()
            .h(row_height)
            .flex_shrink_0()
            .relative()
            .rounded(t.radius(0.45))
            .border_1()
            .border_color(if is_dragged {
                with_alpha(t.color_accent, 0.7)
            } else {
                transparent_black()
            })
            .hover(|s| s.bg(with_alpha(t.background_alt, 0.7)))
            .px(t.em(0.25))
            .flex()
            .flex_row()
            .items_center()
            .gap(t.em(0.5))
            .cursor_pointer()
            .on_click(cx.listener(move |this, _ev, _window, cx| {
                this.dispatch(Intent::ToggleCalendar(toggle_id_row.clone()), cx);
            }))
            .child(grip)
            .child(visibility_switch(
                ("cal-switch", index),
                cal.visible,
                t,
                cx.listener(move |this, _ev, _window, cx| {
                    this.dispatch(Intent::ToggleCalendar(toggle_id_sw.clone()), cx);
                    cx.stop_propagation();
                }),
            ))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_color(if cal.visible { t.color } else { t.color_alt })
                    .text_size(t.body_font_size())
                    .child(SharedString::from(cal.name.clone())),
            )
            .child(
                div()
                    .id(("cal-color-btn", index))
                    .w(t.em(1.4))
                    .h(t.em(1.4))
                    .flex_shrink_0()
                    .rounded_full()
                    .bg(if picker_open {
                        t.background_alt
                    } else {
                        transparent_black()
                    })
                    .hover(|s| s.bg(t.background_alt))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _ev, _window, cx| {
                        this.toggle_color_picker(&picker_id, cx);
                        cx.stop_propagation();
                    }))
                    .child(
                        div()
                            .w(t.em(0.55))
                            .h(t.em(0.55))
                            .rounded_full()
                            .bg(cal_color),
                    ),
            );

        if drop_above || drop_below {
            let line_h = px(f32::from(t.em(0.08)).max(1.0));
            let mut indicator = div()
                .absolute()
                .left(t.em(1.5))
                .right_0()
                .h(line_h)
                .bg(t.color_accent);
            indicator = if drop_above {
                indicator.top_0()
            } else {
                indicator.bottom_0()
            };
            row = row.child(indicator);
        }

        row
    });

    let mut container = div()
        .w_full()
        .flex_shrink_0()
        .relative()
        .flex()
        .flex_col()
        .gap(t.em(0.35))
        .child(
            div()
                .h(t.em(1.4))
                .flex()
                .items_center()
                .text_color(t.color)
                .text_size(t.section_font_size())
                .font_weight(FontWeight::SEMIBOLD)
                .child("Calendars"),
        )
        .child(
            div()
                .id("calendars-scroll")
                .w_full()
                .h(list_height)
                .overflow_y_scroll()
                .track_scroll(scroll)
                .flex()
                .flex_col()
                .children(rows),
        );

    if let Some(cal_id) = color_picker_for
        && let Some(cal) = sidebar.calendars.iter().find(|c| c.id == cal_id)
    {
        let cell = t.em(1.7);
        let gap = t.em(0.25);
        let inset = t.em(0.4);
        let num_rows = sidebar.color_slots.len().div_ceil(COLOR_PICKER_COLUMNS);
        let width = inset * 2.0
            + cell * COLOR_PICKER_COLUMNS as f32
            + gap * (COLOR_PICKER_COLUMNS - 1) as f32;

        let mut grid = div().flex().flex_col().gap(gap);
        for r in 0..num_rows {
            let mut row_el = div().flex().flex_row().gap(gap);
            for c in 0..COLOR_PICKER_COLUMNS {
                let slot_idx = r * COLOR_PICKER_COLUMNS + c;
                let Some(slot) = sidebar.color_slots.get(slot_idx) else {
                    continue;
                };
                let current = slot.slot == cal.color_slot;
                let swatch_color = rgb_to_hsla(slot.color);
                let target_cal = cal.id.clone();
                let target_slot = slot.slot.clone();

                let mut inner = div()
                    .w(t.em(1.15))
                    .h(t.em(1.15))
                    .rounded_full()
                    .bg(swatch_color)
                    .flex()
                    .items_center()
                    .justify_center();
                if current {
                    inner = inner
                        .border_2()
                        .border_color(t.color)
                        .text_color(t.background)
                        .text_size(t.caption_font_size())
                        .child("✓");
                }

                row_el = row_el.child(
                    div()
                        .id(("color-swatch", slot_idx))
                        .w(cell)
                        .h(cell)
                        .rounded_full()
                        .hover(|s| s.bg(t.background_alt))
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                            this.dispatch(
                                Intent::SetCalendarColor {
                                    calendar_id: target_cal.clone(),
                                    slot: target_slot.clone(),
                                },
                                cx,
                            );
                            this.close_color_picker(cx);
                            cx.stop_propagation();
                        }))
                        .child(inner),
                );
            }
            grid = grid.child(row_el);
        }

        container = container.child(
            div()
                .id("color-picker-popover")
                .absolute()
                .right_0()
                .bottom(list_height + t.em(0.25))
                .w(width)
                .p(inset)
                .rounded(t.radius(1.0))
                .border_1()
                .border_color(t.background_alt)
                .bg(t.background)
                .on_mouse_down_out(cx.listener(|this, _ev, _window, cx| {
                    this.close_color_picker(cx);
                }))
                .child(grid),
        );
    }

    container
}
