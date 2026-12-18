pub mod controls;
pub mod editor;
pub mod header;
pub mod month;
pub mod sidebar;
pub mod theme;
pub mod week;

use std::{cell::Cell, collections::HashMap, rc::Rc};

use gpui::{
    AppContext, Bounds, Context, Entity, FocusHandle, Focusable, InteractiveElement, IntoElement,
    MouseButton, MouseMoveEvent, MouseUpEvent, ParentElement, Pixels, Point, Render, ScrollHandle,
    Styled, Subscription, Window, div, point, px,
};

use crate::{
    types::{PanelMode, ViewMode, WeekEvent},
    view_model::{CalendarViewModel, Intent},
    views::{
        editor::EditorView,
        header::{render_header, render_sidebar_controls},
        month::render_month_view,
        sidebar::{
            CalendarDrag, render_agenda_panel, render_details_panel, render_visibility_list,
        },
        theme::{UiTheme, with_alpha},
        week::{WORKING_DAY_START_HOUR, WeekDrag, render_week_view},
    },
};

pub struct CalendarAppView {
    pub vm: Entity<CalendarViewModel>,
    pub theme: UiTheme,
    pub editor_view: Entity<EditorView>,
    focus_handle: FocusHandle,
    week_scroll: ScrollHandle,
    week_scrolled_init: bool,
    agenda_scroll: ScrollHandle,
    details_scroll: ScrollHandle,
    calendars_scroll: ScrollHandle,
    timeline_bounds: Rc<Cell<Bounds<Pixels>>>,
    week_drag: Option<WeekDrag>,
    calendar_drag: Option<CalendarDrag>,
    color_picker_for: Option<String>,
    grip_focus: HashMap<String, FocusHandle>,
    _vm_sub: Subscription,
}

impl Focusable for CalendarAppView {
    fn focus_handle(&self, _cx: &gpui::App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl CalendarAppView {
    pub fn new(
        vm: Entity<CalendarViewModel>,
        theme: UiTheme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let editor_view = cx.new(|cx| EditorView::new(vm.clone(), theme.clone(), window, cx));
        let vm_sub = cx.observe(&vm, |_this, _vm, cx| {
            cx.notify();
        });
        let mut grip_focus = HashMap::new();
        for cal in &vm.read(cx).sidebar().calendars {
            grip_focus.insert(cal.id.clone(), cx.focus_handle());
        }
        Self {
            vm,
            theme,
            editor_view,
            focus_handle: cx.focus_handle(),
            week_scroll: ScrollHandle::new(),
            week_scrolled_init: false,
            agenda_scroll: ScrollHandle::new(),
            details_scroll: ScrollHandle::new(),
            calendars_scroll: ScrollHandle::new(),
            timeline_bounds: Rc::new(Cell::new(Bounds::default())),
            week_drag: None,
            calendar_drag: None,
            color_picker_for: None,
            grip_focus,
            _vm_sub: vm_sub,
        }
    }

    pub fn dispatch(&mut self, intent: Intent, cx: &mut Context<Self>) {
        let changed = self.vm.update(cx, |vm, cx| {
            let changed = vm.dispatch(intent);
            if changed {
                cx.notify();
            }
            changed
        });
        if changed {
            self.sync_grip_handles(cx);
            cx.notify();
        }
    }

    fn sync_grip_handles(&mut self, cx: &mut Context<Self>) {
        let ids: Vec<String> = self
            .vm
            .read(cx)
            .sidebar()
            .calendars
            .iter()
            .map(|c| c.id.clone())
            .collect();
        self.grip_focus.retain(|k, _| ids.contains(k));
        for id in ids {
            self.grip_focus
                .entry(id)
                .or_insert_with(|| cx.focus_handle());
        }
    }

    pub fn focus_calendar_grip(
        &self,
        calendar_id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(handle) = self.grip_focus.get(calendar_id) {
            window.focus(handle, cx);
        }
    }

    pub fn calendar_grip_focus(&self, calendar_id: &str) -> Option<FocusHandle> {
        self.grip_focus.get(calendar_id).cloned()
    }

    pub(crate) fn start_week_drag(
        &mut self,
        item: WeekEvent,
        pos: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        self.week_drag = Some(WeekDrag {
            item,
            start_pos: pos,
            current_pos: pos,
            dragging: false,
        });
        cx.notify();
    }

    pub(crate) fn start_calendar_drag(
        &mut self,
        from_index: usize,
        start_y: Pixels,
        cx: &mut Context<Self>,
    ) {
        self.calendar_drag = Some(CalendarDrag {
            from_index,
            drop_index: from_index,
            start_y,
            dragging: false,
        });
        cx.notify();
    }

    pub(crate) fn toggle_color_picker(&mut self, calendar_id: &str, cx: &mut Context<Self>) {
        if self.color_picker_for.as_deref() == Some(calendar_id) {
            self.color_picker_for = None;
        } else {
            self.color_picker_for = Some(calendar_id.to_string());
        }
        cx.notify();
    }

    pub(crate) fn close_color_picker(&mut self, cx: &mut Context<Self>) {
        if self.color_picker_for.take().is_some() {
            cx.notify();
        }
    }

    fn on_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(drag) = &mut self.week_drag
            && drag.update(event.position)
        {
            cx.notify();
        }
        if let Some(drag) = &mut self.calendar_drag {
            let count = self.vm.read(cx).sidebar().calendars.len();
            let row_h = self.theme.em(2.2);
            let threshold = self.theme.em(0.4);
            if drag.update(event.position.y, row_h, count, threshold) {
                cx.notify();
            }
        }
    }

    fn on_mouse_up(&mut self, event: &MouseUpEvent, _window: &mut Window, cx: &mut Context<Self>) {
        if event.button != MouseButton::Left {
            return;
        }
        if let Some(drag) = self.week_drag.take() {
            if !drag.dragging {
                self.dispatch(Intent::OpenEvent(drag.item.event.key()), cx);
            } else {
                let bounds = self.timeline_bounds.get();
                let hour_height = px(f32::from(bounds.size.height) / 24.0).max(self.theme.em(1.8));
                let (day, requested_start_minute) = drag.drop_target(bounds, hour_height);
                self.dispatch(
                    Intent::DropWeekEvent {
                        event: drag.item.event.key(),
                        day,
                        requested_start_minute,
                    },
                    cx,
                );
            }
            cx.notify();
        }
        if let Some(drag) = self.calendar_drag.take() {
            if drag.dragging && drag.drop_index != drag.from_index {
                self.dispatch(
                    Intent::ReorderCalendars {
                        from: drag.from_index,
                        to: drag.drop_index,
                    },
                    cx,
                );
            }
            cx.notify();
        }
    }
}

impl Render for CalendarAppView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.sync_grip_handles(cx);
        let t = self.theme.clone();
        let vm = self.vm.read(cx);

        if vm.header().view == ViewMode::Week && !self.week_scrolled_init {
            self.week_scrolled_init = true;
            let hour_h = t.em(1.8);
            self.week_scroll.set_offset(point(
                px(0.0),
                -px(f32::from(hour_h) * WORKING_DAY_START_HOUR),
            ));
        } else if vm.header().view != ViewMode::Week {
            self.week_scrolled_init = false;
        }

        let header = render_header(vm, &t, cx);
        let main_pane = match vm.header().view {
            ViewMode::Month => div()
                .flex_1()
                .w_full()
                .overflow_hidden()
                .child(render_month_view(vm, &t, cx)),
            ViewMode::Week => {
                let approx_viewport_h = (window.bounds().size.height - t.em(12.0)).max(px(0.0));
                div()
                    .flex_1()
                    .w_full()
                    .overflow_hidden()
                    .child(render_week_view(
                        vm,
                        &self.week_scroll,
                        self.week_drag.as_ref(),
                        &self.timeline_bounds,
                        approx_viewport_h,
                        &t,
                        cx,
                    ))
            }
        };

        let sidebar_controls = render_sidebar_controls(vm, &t, cx);
        let sidebar_data = vm.sidebar();
        let panel_body = match sidebar_data.panel {
            PanelMode::Agenda => div()
                .flex_1()
                .w_full()
                .overflow_hidden()
                .child(render_agenda_panel(vm, &self.agenda_scroll, &t, cx)),
            PanelMode::Detail if sidebar_data.selected_event.is_some() => div()
                .flex_1()
                .w_full()
                .overflow_hidden()
                .child(render_details_panel(vm, &self.details_scroll, &t, cx)),
            PanelMode::Edit => div()
                .flex_1()
                .w_full()
                .overflow_hidden()
                .child(self.editor_view.clone()),
            PanelMode::Detail => div().flex_1().w_full(),
        };
        let visibility_list = render_visibility_list(
            vm,
            &self.calendars_scroll,
            self.calendar_drag.as_ref(),
            self.color_picker_for.as_deref(),
            &self.grip_focus,
            &t,
            window,
            cx,
        );

        let inner_padding = t.em(0.8);
        let sidebar_radius = t.radius(0.55) + inner_padding;

        let sidebar = div()
            .w(t.em(21.0))
            .flex_shrink_0()
            .h_full()
            .rounded(sidebar_radius)
            .bg(with_alpha(t.background_accent, 0.5))
            .p(inner_padding)
            .flex()
            .flex_col()
            .gap(t.em(1.0))
            .child(sidebar_controls)
            .child(panel_body)
            .child(visibility_list);

        div()
            .id("calendar-app-root")
            .track_focus(&self.focus_handle)
            .on_mouse_move(cx.listener(Self::on_mouse_move))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .size_full()
            .bg(t.background)
            .text_color(t.color)
            .text_size(t.em(1.0))
            .font_family(t.font_family.clone())
            .p(t.em(1.0))
            .flex()
            .flex_row()
            .gap(t.em(1.0))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .flex_col()
                    .gap(t.em(0.75))
                    .child(header)
                    .child(main_pane),
            )
            .child(sidebar)
    }
}
