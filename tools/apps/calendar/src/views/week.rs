use std::{cell::Cell, rc::Rc};

use gpui::{
    Bounds, BoxShadow, Context, FontWeight, InteractiveElement, IntoElement, MouseButton,
    MouseDownEvent, ParentElement, Pixels, Point, ScrollHandle, SharedString,
    StatefulInteractiveElement, Styled, canvas, div, hsla, linear_color_stop, linear_gradient,
    point, px, relative, transparent_black,
};

use crate::{
    types::WeekEvent,
    view_model::{CalendarViewModel, Intent},
    views::{
        CalendarAppView,
        controls::event_bar,
        theme::{UiTheme, rgb_to_hsla, with_alpha},
    },
};

pub const SNAP_MINUTES: i32 = 15;
pub const WORKING_DAY_START_HOUR: f32 = 6.0;
pub const DRAG_THRESHOLD_PX: f32 = 4.0;
const MINUTES_PER_DAY: i32 = 24 * 60;

#[derive(Clone, Debug)]
pub struct WeekDrag {
    pub item: WeekEvent,
    pub start_pos: Point<Pixels>,
    pub current_pos: Point<Pixels>,
    pub dragging: bool,
}

impl WeekDrag {
    pub fn update(&mut self, pos: Point<Pixels>) -> bool {
        self.current_pos = pos;
        let dx = (f32::from(pos.x) - f32::from(self.start_pos.x)).abs();
        let dy = (f32::from(pos.y) - f32::from(self.start_pos.y)).abs();
        if !self.dragging && dx + dy >= DRAG_THRESHOLD_PX {
            self.dragging = true;
            return true;
        }
        self.dragging
    }

    pub fn delta(&self) -> (Pixels, Pixels) {
        (
            self.current_pos.x - self.start_pos.x,
            self.current_pos.y - self.start_pos.y,
        )
    }

    pub fn drop_target(&self, bounds: Bounds<Pixels>, hour_height: Pixels) -> (usize, i32) {
        let col_w = (f32::from(bounds.size.width) / 7.0).max(1.0);
        let minute_h = (f32::from(hour_height) / 60.0).max(0.01);
        let (dx, dy) = self.delta();

        let lane_count = self.item.lane_count.max(1) as f32;
        let lane_w = col_w / lane_count;
        let base_center_x = self.item.day as f32 * col_w + (self.item.lane as f32 + 0.5) * lane_w;
        let dropped_center_x = base_center_x + f32::from(dx);
        let day = (dropped_center_x / col_w).floor().clamp(0.0, 6.0) as usize;

        let base_y = self.item.start_minute as f32 * minute_h;
        let dropped_y = base_y + f32::from(dy);
        let raw_minutes = dropped_y / minute_h;
        let snapped = (raw_minutes / SNAP_MINUTES as f32).round() as i32 * SNAP_MINUTES;
        let start = snapped.clamp(0, MINUTES_PER_DAY - SNAP_MINUTES);
        (day, start)
    }
}

pub fn render_week_view(
    vm: &CalendarViewModel,
    week_scroll: &ScrollHandle,
    week_drag: Option<&WeekDrag>,
    timeline_bounds: &Rc<Cell<Bounds<Pixels>>>,
    viewport_height: Pixels,
    theme: &UiTheme,
    cx: &Context<CalendarAppView>,
) -> impl IntoElement + use<> {
    let t = theme;
    let week = vm.week();
    let gutter = t.em(3.5);
    let min_hour_h = t.em(1.8);
    let hour_height = if f32::from(viewport_height) > 0.0 {
        let fitted = px(f32::from(viewport_height) / 24.0);
        if fitted > min_hour_h {
            fitted
        } else {
            min_hour_h
        }
    } else {
        min_hour_h
    };
    let minute_height = px(f32::from(hour_height) / 60.0);
    let content_height = px(f32::from(hour_height) * 24.0);

    let day_headers = div()
        .w_full()
        .h(t.em(3.0))
        .pl(gutter)
        .flex()
        .flex_row()
        .children(week.days.iter().enumerate().map(|(idx, day)| {
            let date = day.date;
            let idle_bg = if day.is_selected {
                with_alpha(t.color_accent, 0.055)
            } else {
                transparent_black()
            };
            let hover_bg = with_alpha(t.background_alt, 0.34);
            let num_color = if day.is_today {
                t.background
            } else if day.is_selected {
                t.color_accent
            } else {
                t.color
            };
            let num_weight = if day.is_today || day.is_selected {
                FontWeight::BOLD
            } else {
                FontWeight::SEMIBOLD
            };

            let day_pill = div()
                .h(t.em(1.3))
                .px(if day.is_today { t.em(0.25) } else { px(0.0) })
                .rounded(t.radius(0.45))
                .bg(if day.is_today {
                    t.color_accent
                } else {
                    transparent_black()
                })
                .flex()
                .items_center()
                .justify_center()
                .text_color(num_color)
                .text_size(t.em(0.88))
                .font_weight(num_weight)
                .child(SharedString::from(day.day_label.clone()));

            div()
                .id(("week-day-header", idx))
                .flex_1()
                .h_full()
                .rounded(t.radius(0.4))
                .bg(idle_bg)
                .hover(|s| s.bg(hover_bg))
                .pl(t.em(0.48))
                .flex()
                .flex_col()
                .justify_center()
                .gap(t.em(0.05))
                .cursor_pointer()
                .on_click(cx.listener(move |this, _ev, _window, cx| {
                    this.dispatch(Intent::SelectDate(date), cx);
                }))
                .child(
                    div()
                        .text_color(t.color_alt)
                        .text_size(t.caption_font_size())
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(SharedString::from(day.weekday_label.clone())),
                )
                .child(div().flex().flex_row().child(day_pill))
        }));

    let all_day_lane_h = t.em(1.3);
    let all_day_height = {
        let min_h = t.em(2.4);
        let needed = px(week.all_day_lanes as f32 * f32::from(all_day_lane_h)) + t.em(0.4);
        if needed > min_h { needed } else { min_h }
    };
    let all_day_row = div()
        .w_full()
        .h(all_day_height)
        .flex()
        .flex_row()
        .child(
            div()
                .w(gutter)
                .h_full()
                .pr(t.em(0.45))
                .flex()
                .items_center()
                .justify_end()
                .text_color(t.color_alt)
                .text_size(t.caption_font_size())
                .font_weight(FontWeight::SEMIBOLD)
                .child("ALL DAY"),
        )
        .child(
            div()
                .flex_1()
                .h_full()
                .relative()
                .children((0..8).map(|line| {
                    let alpha = if line == 0 || line == 7 { 0.2 } else { 0.12 };
                    let mut el = div()
                        .absolute()
                        .top_0()
                        .bottom_0()
                        .w(px(1.0))
                        .bg(with_alpha(t.color_alt, alpha));
                    if line == 7 {
                        el = el.right_0();
                    } else {
                        el = el.left(relative(line as f32 / 7.0));
                    }
                    el
                }))
                .children(week.all_day_bars.iter().enumerate().map(|(idx, bar)| {
                    let left_pad = if bar.continues_before {
                        px(0.0)
                    } else {
                        t.em(0.08)
                    };
                    let right_pad = if bar.continues_after {
                        px(0.0)
                    } else {
                        t.em(0.08)
                    };
                    let event_key = bar.event.key();
                    div()
                        .absolute()
                        .left(relative(bar.column as f32 / 7.0))
                        .w(relative(bar.span as f32 / 7.0))
                        .top(t.em(0.2) + px(bar.lane as f32 * f32::from(all_day_lane_h)))
                        .h(t.em(1.1))
                        .pl(left_pad)
                        .pr(right_pad)
                        .child(event_bar(
                            ("week-all-day", idx),
                            &bar.event,
                            bar.continues_before,
                            bar.continues_after,
                            t.em(1.1),
                            t,
                            cx.listener(move |this, _ev, _window, cx| {
                                this.dispatch(Intent::OpenEvent(event_key.clone()), cx);
                                cx.stop_propagation();
                            }),
                        ))
                })),
        );

    let gap = t.em(0.06);
    let min_block_h = t.em(1.4);
    let inset = t.em(0.12);
    let line_height = t.em(0.95);

    let event_blocks = week.timed_events.iter().enumerate().map(|(idx, item)| {
        let is_dragged = week_drag.is_some_and(|d| {
            d.dragging
                && d.item.event.key() == item.event.key()
                && d.item.day == item.day
                && d.item.start_minute == item.start_minute
        });
        let (dx, dy) = if is_dragged {
            week_drag.map_or((px(0.0), px(0.0)), WeekDrag::delta)
        } else {
            (px(0.0), px(0.0))
        };
        let color = rgb_to_hsla(item.event.color);
        let lane_count = item.lane_count.max(1) as f32;
        let left_frac = (item.day as f32 + item.lane as f32 / lane_count) / 7.0;
        let width_frac = 1.0 / (7.0 * lane_count);

        let raw_h =
            px((item.end_minute - item.start_minute) as f32 * f32::from(minute_height)) - gap * 2.0;
        let block_h = if raw_h > min_block_h {
            raw_h
        } else {
            min_block_h
        };
        let top_y = px(item.start_minute as f32 * f32::from(minute_height)) + gap + dy;
        let fits_two = f32::from(block_h) >= 2.0 * f32::from(line_height) + 2.0 * f32::from(inset);
        let start_label = format!(
            "{:02}:{:02}",
            item.start_minute / 60,
            item.start_minute % 60
        );

        let item_clone = item.clone();
        let bg = with_alpha(color, if is_dragged { 0.4 } else { 0.2 });
        let hover_bg = with_alpha(color, if is_dragged { 0.4 } else { 0.3 });

        let mut block = div()
            .id(("week-event", idx))
            .size_full()
            .rounded(t.radius(0.3))
            .bg(bg)
            .hover(|s| s.bg(hover_bg))
            .border_1()
            .border_color(with_alpha(color, 0.45))
            .overflow_hidden()
            .cursor_pointer()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, ev: &MouseDownEvent, _window, cx| {
                    this.start_week_drag(item_clone.clone(), ev.position, cx);
                    cx.stop_propagation();
                }),
            );

        if is_dragged {
            block = block.shadow(vec![BoxShadow {
                color: hsla(0.0, 0.0, 0.0, 0.5),
                offset: point(px(0.0), px(4.0)),
                blur_radius: px(12.0),
                spread_radius: px(0.0),
                inset: false,
            }]);
        }

        if fits_two {
            block = block
                .p(inset)
                .flex()
                .flex_col()
                .justify_start()
                .child(
                    div()
                        .h(line_height)
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_color(color)
                        .text_size(t.caption_font_size())
                        .child(SharedString::from(item.event.time_label.clone())),
                )
                .child(
                    div()
                        .h(line_height)
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_color(t.color)
                        .text_size(t.caption_font_size())
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(SharedString::from(item.event.title.clone())),
                );
        } else {
            block = block
                .px(inset)
                .flex()
                .items_center()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .text_color(t.color)
                .text_size(t.caption_font_size())
                .font_weight(FontWeight::SEMIBOLD)
                .child(SharedString::from(format!(
                    "{start_label} {}",
                    item.event.title
                )));
        }

        let mut wrapper = div()
            .absolute()
            .left(relative(left_frac))
            .w(relative(width_frac))
            .top(top_y)
            .h(block_h)
            .px(gap);
        if is_dragged {
            wrapper = wrapper.ml(dx);
        }
        wrapper.child(block)
    });

    let bounds_cell = Rc::clone(timeline_bounds);
    let bounds_probe = canvas(
        move |bounds, _window, _cx| {
            bounds_cell.set(bounds);
        },
        |_, _, _, _| {},
    )
    .absolute()
    .inset_0()
    .size_full();

    let offset_y = f32::from(week_scroll.offset().y);
    let max_offset_y = f32::from(week_scroll.max_offset().y);
    let show_top_fade = offset_y < -1.0;
    let show_bottom_fade = max_offset_y > 1.0 && offset_y > -max_offset_y + 1.0;

    let timeline_canvas = div()
        .w_full()
        .h(content_height)
        .relative()
        .flex()
        .flex_row()
        .child(
            div()
                .w(gutter)
                .h_full()
                .relative()
                .children((0..24).map(|hour| {
                    div()
                        .absolute()
                        .left_0()
                        .right_0()
                        .top(px(hour as f32 * f32::from(hour_height)) + t.em(0.1))
                        .h(t.em(0.9))
                        .pr(t.em(0.45))
                        .flex()
                        .items_center()
                        .justify_end()
                        .text_color(t.color_alt)
                        .text_size(t.caption_font_size())
                        .child(SharedString::from(format!("{hour:02}:00")))
                })),
        )
        .child(
            div()
                .flex_1()
                .h_full()
                .relative()
                .child(bounds_probe)
                .children(week.days.iter().enumerate().map(|(d, day)| {
                    div()
                        .absolute()
                        .left(relative(d as f32 / 7.0))
                        .w(relative(1.0 / 7.0))
                        .top_0()
                        .bottom_0()
                        .bg(if day.is_selected {
                            with_alpha(t.color_accent, 0.035)
                        } else {
                            transparent_black()
                        })
                }))
                .children((0..=24).map(|hour| {
                    let alpha = if hour % 3 == 0 { 0.19 } else { 0.075 };
                    div()
                        .absolute()
                        .left_0()
                        .right_0()
                        .top(px(hour as f32 * f32::from(hour_height)))
                        .h(px(1.0))
                        .bg(with_alpha(t.color_alt, alpha))
                }))
                .children((0..8).map(|line| {
                    let alpha = if line == 0 || line == 7 { 0.2 } else { 0.12 };
                    let mut el = div()
                        .absolute()
                        .top_0()
                        .bottom_0()
                        .w(px(1.0))
                        .bg(with_alpha(t.color_alt, alpha));
                    if line == 7 {
                        el = el.right_0();
                    } else {
                        el = el.left(relative(line as f32 / 7.0));
                    }
                    el
                }))
                .children(event_blocks),
        );

    let mut viewport = div().flex_1().w_full().relative().overflow_hidden().child(
        div()
            .id("week-timeline-scroll")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(week_scroll)
            .child(timeline_canvas),
    );

    if show_top_fade {
        viewport = viewport.child(div().absolute().top_0().left_0().right_0().h(t.em(1.1)).bg(
            linear_gradient(
                180.0,
                linear_color_stop(t.background, 0.0),
                linear_color_stop(with_alpha(t.background, 0.0), 1.0),
            ),
        ));
    }
    if show_bottom_fade {
        viewport = viewport.child(
            div()
                .absolute()
                .bottom_0()
                .left_0()
                .right_0()
                .h(t.em(1.1))
                .bg(linear_gradient(
                    0.0,
                    linear_color_stop(t.background, 0.0),
                    linear_color_stop(with_alpha(t.background, 0.0), 1.0),
                )),
        );
    }

    div()
        .size_full()
        .flex()
        .flex_col()
        .gap(t.em(0.35))
        .child(day_headers)
        .child(all_day_row)
        .child(viewport)
}
