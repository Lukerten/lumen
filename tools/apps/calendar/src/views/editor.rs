use calendar::RecurrenceScope;
use gpui::{
    AppContext, Context, Entity, FocusHandle, Focusable, FontWeight, InteractiveElement,
    IntoElement, KeyDownEvent, MouseButton, ParentElement, Render, ScrollHandle,
    StatefulInteractiveElement, Styled, Subscription, Window, div, point, px, transparent_black,
};

use crate::{
    draft::DraftField,
    types::EditorPopover,
    view_model::{CalendarViewModel, Intent},
    views::{
        controls::{
            ButtonTone, back_link, button, checkbox, popover_row,
            segmented_field::{DateField, SegmentedFieldEvent, TimeField},
            segmented_track, select_field,
            text_input::{TextInput, TextInputEvent, TextInputStyle},
        },
        theme::{UiTheme, rgb_to_hsla, with_alpha},
    },
};

const SCOPE_VALUES: [RecurrenceScope; 3] = [
    RecurrenceScope::All,
    RecurrenceScope::Upcoming,
    RecurrenceScope::Instance,
];

pub struct EditorView {
    vm: Entity<CalendarViewModel>,
    theme: UiTheme,
    pub title_input: Entity<TextInput>,
    pub location_input: Entity<TextInput>,
    pub notes_input: Entity<TextInput>,
    pub start_date: Entity<DateField>,
    pub end_date: Entity<DateField>,
    pub start_time: Entity<TimeField>,
    pub end_time: Entity<TimeField>,
    focus_handle: FocusHandle,
    calendar_focus: FocusHandle,
    scope_focus: FocusHandle,
    scroll_handle: ScrollHandle,
    popover_scroll: ScrollHandle,
    synced_session: i32,
    synced_details_loaded: bool,
    synced_focus_rev: u64,
    _subs: Vec<Subscription>,
}

impl Focusable for EditorView {
    fn focus_handle(&self, _cx: &gpui::App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl EditorView {
    pub fn new(
        vm: Entity<CalendarViewModel>,
        theme: UiTheme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let today = vm.read(cx).header().today;

        let title_input =
            cx.new(|cx| TextInput::new("Event title", TextInputStyle::Title, theme.clone(), cx));
        let location_input = cx.new(|cx| {
            TextInput::new(
                "Add location",
                TextInputStyle::SingleLine,
                theme.clone(),
                cx,
            )
        });
        let notes_input =
            cx.new(|cx| TextInput::new("Add notes", TextInputStyle::Multiline, theme.clone(), cx));
        let start_date = cx.new(|cx| {
            DateField::new(
                "editor-start-date",
                "Starts",
                today,
                theme.clone(),
                window,
                cx,
            )
        });
        let end_date = cx
            .new(|cx| DateField::new("editor-end-date", "Ends", today, theme.clone(), window, cx));
        let start_time =
            cx.new(|cx| TimeField::new("editor-start-time", theme.clone(), window, cx));
        let end_time = cx.new(|cx| TimeField::new("editor-end-time", theme.clone(), window, cx));

        let mut subs = Vec::new();

        subs.push(cx.subscribe(&title_input, |this, _input, ev, cx| match ev {
            TextInputEvent::Change(text) => this.dispatch(Intent::EditorSetTitle(text.clone()), cx),
            TextInputEvent::Accept => this.dispatch(Intent::EditorSave, cx),
        }));
        subs.push(
            cx.subscribe(&location_input, |this, _input, ev, cx| match ev {
                TextInputEvent::Change(text) => {
                    this.dispatch(Intent::EditorSetLocation(text.clone()), cx)
                }
                TextInputEvent::Accept => this.dispatch(Intent::EditorSave, cx),
            }),
        );
        subs.push(cx.subscribe(&notes_input, |this, _input, ev, cx| match ev {
            TextInputEvent::Change(text) => {
                this.dispatch(Intent::EditorSetDescription(text.clone()), cx)
            }
            TextInputEvent::Accept => this.dispatch(Intent::EditorSave, cx),
        }));

        subs.push(cx.subscribe_in(
            &start_date,
            window,
            |this, _field, ev, window, cx| match ev {
                SegmentedFieldEvent::Change(v) => {
                    this.dispatch(Intent::EditorSetStartDate(v.clone()), cx);
                }
                SegmentedFieldEvent::Completed => {
                    let all_day = this.vm.read(cx).editor().draft.all_day;
                    if all_day {
                        this.end_date
                            .update(cx, |f, cx| f.focus_first_open(window, cx));
                    } else {
                        this.start_time
                            .update(cx, |f, cx| f.focus_first_open(window, cx));
                    }
                }
                SegmentedFieldEvent::Accept => this.dispatch(Intent::EditorSave, cx),
                SegmentedFieldEvent::OpenList => {}
            },
        ));

        subs.push(cx.subscribe_in(
            &start_time,
            window,
            |this, _field, ev, window, cx| match ev {
                SegmentedFieldEvent::Change(v) => {
                    this.dispatch(Intent::EditorSetStartTime(v.clone()), cx);
                }
                SegmentedFieldEvent::Completed => {
                    this.end_date
                        .update(cx, |f, cx| f.focus_first_open(window, cx));
                }
                SegmentedFieldEvent::Accept => this.dispatch(Intent::EditorSave, cx),
                SegmentedFieldEvent::OpenList => {
                    this.dispatch(Intent::EditorTogglePopover(EditorPopover::StartTime), cx);
                }
            },
        ));

        subs.push(
            cx.subscribe_in(&end_date, window, |this, _field, ev, window, cx| match ev {
                SegmentedFieldEvent::Change(v) => {
                    this.dispatch(Intent::EditorSetEndDate(v.clone()), cx);
                }
                SegmentedFieldEvent::Completed => {
                    if !this.vm.read(cx).editor().draft.all_day {
                        this.end_time
                            .update(cx, |f, cx| f.focus_first_open(window, cx));
                    }
                }
                SegmentedFieldEvent::Accept => this.dispatch(Intent::EditorSave, cx),
                SegmentedFieldEvent::OpenList => {}
            }),
        );

        subs.push(cx.subscribe(&end_time, |this, _field, ev, cx| match ev {
            SegmentedFieldEvent::Change(v) => {
                this.dispatch(Intent::EditorSetEndTime(v.clone()), cx);
            }
            SegmentedFieldEvent::Completed => {}
            SegmentedFieldEvent::Accept => this.dispatch(Intent::EditorSave, cx),
            SegmentedFieldEvent::OpenList => {
                this.dispatch(Intent::EditorTogglePopover(EditorPopover::EndTime), cx);
            }
        }));

        Self {
            vm,
            theme,
            title_input,
            location_input,
            notes_input,
            start_date,
            end_date,
            start_time,
            end_time,
            focus_handle: cx.focus_handle(),
            calendar_focus: cx.focus_handle(),
            scope_focus: cx.focus_handle(),
            scroll_handle: ScrollHandle::new(),
            popover_scroll: ScrollHandle::new(),
            synced_session: -1,
            synced_details_loaded: false,
            synced_focus_rev: 0,
            _subs: subs,
        }
    }

    fn dispatch(&mut self, intent: Intent, cx: &mut Context<Self>) {
        let changed = self.vm.update(cx, |vm, cx| {
            let changed = vm.dispatch(intent);
            if changed {
                cx.notify();
            }
            changed
        });
        if changed {
            cx.notify();
        }
    }

    fn sync_from_vm(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (
            today,
            session,
            has_event,
            details_loaded,
            details_edited,
            draft,
            flagged_field,
            end_time_invalid,
            popover,
            focus_request,
            focus_request_rev,
        ) = {
            let vm = self.vm.read(cx);
            let ed = vm.editor();
            (
                vm.header().today,
                ed.session,
                ed.has_event,
                vm.sidebar().details.loaded,
                ed.details_edited,
                ed.draft.clone(),
                ed.flagged_field,
                ed.end_time_invalid,
                ed.popover,
                ed.focus_request,
                ed.focus_request_rev,
            )
        };

        if self.synced_session != session {
            self.synced_session = session;
            self.synced_details_loaded = details_loaded;
            self.scroll_handle.set_offset(point(px(0.0), px(0.0)));

            self.title_input
                .update(cx, |i, cx| i.set_text(draft.title.clone(), cx));
            self.location_input.update(cx, |i, cx| {
                i.set_text(draft.location.clone().unwrap_or_default(), cx)
            });
            self.notes_input.update(cx, |i, cx| {
                i.set_text(draft.description.clone().unwrap_or_default(), cx)
            });
            self.start_date.update(cx, |f, cx| {
                f.set_today(today);
                f.set_iso(&draft.start_date, cx);
            });
            self.end_date.update(cx, |f, cx| {
                f.set_today(today);
                f.set_iso(&draft.end_date, cx);
            });
            self.start_time
                .update(cx, |f, cx| f.set_time(&draft.start_time, cx));
            self.end_time
                .update(cx, |f, cx| f.set_time(&draft.end_time, cx));

            if !has_event {
                let title_focus = self.title_input.read(cx).focus_handle(cx);
                window.focus(&title_focus, cx);
            }
        } else if details_loaded && !self.synced_details_loaded {
            self.synced_details_loaded = true;
            if !details_edited {
                self.location_input.update(cx, |i, cx| {
                    i.set_text(draft.location.clone().unwrap_or_default(), cx)
                });
                self.notes_input.update(cx, |i, cx| {
                    i.set_text(draft.description.clone().unwrap_or_default(), cx)
                });
            }
        }

        self.start_date.update(cx, |f, cx| {
            f.set_today(today);
            if !draft.start_date.is_empty() && f.value() != draft.start_date {
                f.set_iso(&draft.start_date, cx);
            }
        });
        self.end_date.update(cx, |f, cx| {
            f.set_today(today);
            if !draft.end_date.is_empty() && f.value() != draft.end_date {
                f.set_iso(&draft.end_date, cx);
            }
        });
        self.start_time.update(cx, |f, cx| {
            if !draft.start_time.is_empty() && f.value() != draft.start_time {
                f.set_time(&draft.start_time, cx);
            }
            f.set_list_open(popover == EditorPopover::StartTime, cx);
        });
        self.end_time.update(cx, |f, cx| {
            if !draft.end_time.is_empty() && f.value() != draft.end_time {
                f.set_time(&draft.end_time, cx);
            }
            f.set_force_invalid(end_time_invalid, cx);
            f.set_list_open(popover == EditorPopover::EndTime, cx);
        });
        self.title_input.update(cx, |i, cx| {
            i.set_flagged(flagged_field == Some(DraftField::Title), cx)
        });

        if self.synced_focus_rev != focus_request_rev {
            self.synced_focus_rev = focus_request_rev;
            if let Some(field) = focus_request {
                self.focus_draft_field(field, window, cx);
            }
        }
    }

    fn focus_draft_field(
        &mut self,
        field: DraftField,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match field {
            DraftField::Title => {
                let h = self.title_input.read(cx).focus_handle(cx);
                window.focus(&h, cx);
            }
            DraftField::Calendar => {
                window.focus(&self.calendar_focus, cx);
            }
            DraftField::Scope => {
                window.focus(&self.scope_focus, cx);
            }
            DraftField::StartDate => {
                self.start_date
                    .update(cx, |f, cx| f.focus_first_open(window, cx));
            }
            DraftField::StartTime => {
                self.start_time
                    .update(cx, |f, cx| f.focus_first_open(window, cx));
            }
            DraftField::EndDate => {
                self.end_date
                    .update(cx, |f, cx| f.focus_first_open(window, cx));
            }
            DraftField::EndTime => {
                self.end_time
                    .update(cx, |f, cx| f.focus_first_open(window, cx));
            }
        }
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let ks = &event.keystroke;
        let popover = self.vm.read(cx).editor().popover;

        if popover != EditorPopover::None {
            match ks.key.as_str() {
                "escape" => {
                    self.dispatch(Intent::EditorClosePopover, cx);
                    cx.stop_propagation();
                    return;
                }
                "enter" => {
                    self.dispatch(Intent::EditorConfirmPopover, cx);
                    cx.stop_propagation();
                    return;
                }
                "up" => {
                    self.dispatch(Intent::EditorMovePopoverHighlight(-1), cx);
                    let hl = self.vm.read(cx).editor().popover_highlight;
                    self.popover_scroll.scroll_to_item(hl);
                    cx.stop_propagation();
                    return;
                }
                "down" => {
                    self.dispatch(Intent::EditorMovePopoverHighlight(1), cx);
                    let hl = self.vm.read(cx).editor().popover_highlight;
                    self.popover_scroll.scroll_to_item(hl);
                    cx.stop_propagation();
                    return;
                }
                "tab" => {
                    self.dispatch(Intent::EditorClosePopover, cx);
                    return;
                }
                _ => return,
            }
        }

        if ks.key == "escape" {
            self.dispatch(Intent::LeaveEditor, cx);
            cx.stop_propagation();
            return;
        }
        if ks.key == "enter" && ks.modifiers.control {
            self.dispatch(Intent::EditorSave, cx);
            cx.stop_propagation();
            return;
        }
        if ks.key == "down" && ks.modifiers.alt {
            if self.start_time.read(cx).is_focused(window) {
                self.dispatch(Intent::EditorTogglePopover(EditorPopover::StartTime), cx);
                cx.stop_propagation();
            } else if self.end_time.read(cx).is_focused(window) {
                self.dispatch(Intent::EditorTogglePopover(EditorPopover::EndTime), cx);
                cx.stop_propagation();
            }
        }
    }

    fn render_footer(
        &self,
        theme: &UiTheme,
        validation_error: &str,
        primary_label: &str,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let mut footer = div()
            .w_full()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .gap(theme.em(0.5))
            .child(
                div()
                    .w_full()
                    .h(px(1.0))
                    .bg(with_alpha(theme.color_alt, 0.12)),
            );
        if !validation_error.is_empty() {
            footer = footer.child(
                div()
                    .text_color(theme.error)
                    .text_size(theme.caption_font_size())
                    .child(format!("⚠ {validation_error}")),
            );
        }
        footer.child(
            div()
                .w_full()
                .flex()
                .flex_row()
                .gap(theme.em(0.5))
                .child(button(
                    "editor-cancel-btn",
                    "Cancel",
                    ButtonTone::Neutral,
                    theme,
                    theme.field_height(),
                    theme.field_font_size(),
                    false,
                    cx.listener(|this, _ev, _window, cx| {
                        this.dispatch(Intent::LeaveEditor, cx);
                    }),
                ))
                .child(
                    div().flex_1().child(
                        button(
                            "editor-save-btn",
                            primary_label,
                            ButtonTone::Primary,
                            theme,
                            theme.field_height(),
                            theme.field_font_size(),
                            false,
                            cx.listener(|this, _ev, _window, cx| {
                                this.dispatch(Intent::EditorSave, cx);
                            }),
                        )
                        .w_full(),
                    ),
                ),
        )
    }
}

impl Render for EditorView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.sync_from_vm(window, cx);

        let t = self.theme.clone();
        let vm = self.vm.read(cx);
        let ed = vm.editor();
        let sidebar = vm.sidebar();
        let moving = ed.is_moving();
        let recurring = ed.recurring;
        let all_day = ed.draft.all_day;
        let popover = ed.popover;
        let highlight = ed.popover_highlight;
        let flagged = ed.flagged_field;
        let validation_error = ed.validation_error.clone();
        let cal_id = ed.draft.calendar_id.clone();
        let cal_label = if cal_id.is_empty() {
            "Select calendar".to_string()
        } else {
            ed.calendar_name.clone()
        };
        let cal_color = rgb_to_hsla(ed.calendar_color);
        let selected_title = sidebar
            .selected_event
            .as_ref()
            .map(|e| e.title.clone())
            .unwrap_or_default();
        let duration_text = ed.duration_hint().unwrap_or_default();
        let scope_index = ed.scope_index();
        let primary_label = ed.primary_button_label();
        let back_label = ed.back_link_label();
        let calendars = sidebar.calendars.clone();
        let time_slots = if matches!(popover, EditorPopover::StartTime | EditorPopover::EndTime) {
            ed.time_slots(popover)
        } else {
            Vec::new()
        };
        let has_calendars = !calendars.is_empty();

        let group_gap = t.em(1.2);
        let mut form = div()
            .w_full()
            .pb(t.em(0.6))
            .flex()
            .flex_col()
            .child(back_link(
                "editor-back-link",
                back_label,
                &t,
                cx.listener(|this, _ev, _window, cx| {
                    this.dispatch(Intent::LeaveEditor, cx);
                }),
            ));

        let mut title_group = div()
            .w_full()
            .pt(t.em(0.3))
            .flex()
            .flex_col()
            .gap(t.em(0.5));
        if moving {
            title_group = title_group.child(
                div()
                    .text_color(t.color)
                    .text_size(t.title_font_size())
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(selected_title),
            );
        } else {
            title_group = title_group.child(self.title_input.clone());
        }
        let editor_weak = cx.entity().downgrade();
        title_group = title_group.child(select_field(
            "editor-calendar-select",
            cal_label,
            cal_color,
            popover == EditorPopover::Calendar,
            flagged == Some(DraftField::Calendar),
            &self.calendar_focus,
            self.calendar_focus.is_focused(window),
            &t,
            move |_window, app| {
                if has_calendars {
                    let _ = editor_weak.update(app, |this, cx| {
                        this.dispatch(Intent::EditorTogglePopover(EditorPopover::Calendar), cx);
                    });
                }
            },
        ));
        form = form.child(title_group);

        let mut starts_row = div()
            .w_full()
            .h(t.field_height())
            .flex()
            .flex_row()
            .items_center()
            .gap(t.em(0.4))
            .child(self.start_date.clone());
        if !all_day {
            starts_row = starts_row.child(self.start_time.clone());
        }

        let mut ends_row = div()
            .w_full()
            .h(t.field_height())
            .flex()
            .flex_row()
            .items_center()
            .gap(t.em(0.4))
            .child(self.end_date.clone());
        if !all_day {
            ends_row = ends_row.child(self.end_time.clone());
        }

        let editor_weak_ad = cx.entity().downgrade();
        let mut all_day_row = div()
            .w_full()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .child(checkbox(
                "editor-all-day",
                "All day",
                all_day,
                &t,
                move |next, _window, app| {
                    let _ = editor_weak_ad.update(app, |this, cx| {
                        this.dispatch(Intent::EditorSetAllDay(next), cx);
                    });
                },
            ));
        if !duration_text.is_empty() {
            all_day_row = all_day_row.child(
                div()
                    .text_color(t.color_alt)
                    .text_size(t.caption_font_size())
                    .child(duration_text),
            );
        }

        form = form.child(
            div()
                .w_full()
                .pt(group_gap)
                .flex()
                .flex_col()
                .gap(t.em(0.5))
                .child(starts_row)
                .child(ends_row)
                .child(all_day_row),
        );

        if !moving {
            form = form.child(
                div()
                    .w_full()
                    .pt(group_gap)
                    .flex()
                    .flex_col()
                    .gap(t.em(0.5))
                    .child(self.location_input.clone())
                    .child(self.notes_input.clone()),
            );
        }

        if recurring {
            let editor_weak = cx.entity().downgrade();
            form = form.child(
                div()
                    .w_full()
                    .pt(group_gap)
                    .flex()
                    .flex_col()
                    .gap(t.em(0.5))
                    .child(
                        div()
                            .text_color(t.color_alt)
                            .text_size(t.caption_font_size())
                            .child("Applies to"),
                    )
                    .child(segmented_track(
                        "editor-scope-track",
                        &["All events", "This & future", "This only"],
                        scope_index,
                        Some(&self.scope_focus),
                        self.scope_focus.is_focused(window),
                        &t,
                        move |idx, _window, app| {
                            let scope = SCOPE_VALUES
                                .get(idx)
                                .copied()
                                .unwrap_or(RecurrenceScope::All);
                            let _ = editor_weak.update(app, |this, cx| {
                                this.dispatch(Intent::EditorSetScope(scope), cx);
                            });
                        },
                    )),
            );
        }

        let mut root = div()
            .id("editor-panel")
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::on_key_down))
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .child(
                div()
                    .id("editor-form-scroll")
                    .flex_1()
                    .w_full()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll_handle)
                    .child(form),
            )
            .child(self.render_footer(&t, &validation_error, primary_label, cx));

        if popover != EditorPopover::None {
            root = root.child(
                div()
                    .id("editor-popover-backdrop")
                    .absolute()
                    .inset_0()
                    .bg(transparent_black())
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _ev, _window, cx| {
                            this.dispatch(Intent::EditorClosePopover, cx);
                            cx.stop_propagation();
                        }),
                    ),
            );

            match popover {
                EditorPopover::Calendar => {
                    let row_h = t.em(2.2);
                    let list_h = px((calendars.len().min(6) as f32) * f32::from(row_h)) + t.em(0.5);
                    let mut list = div()
                        .id("editor-cal-popover")
                        .absolute()
                        .left_0()
                        .right_0()
                        .top(t.em(6.6))
                        .max_h(list_h)
                        .p(t.em(0.25))
                        .rounded(t.radius(0.75))
                        .border_1()
                        .border_color(with_alpha(t.color_alt, 0.14))
                        .bg(t.background)
                        .overflow_y_scroll()
                        .track_scroll(&self.popover_scroll)
                        .flex()
                        .flex_col();

                    for (idx, entry) in calendars.iter().enumerate() {
                        list = list.child(popover_row(
                            ("cal-pop-row", idx),
                            entry.name.clone(),
                            "",
                            Some(rgb_to_hsla(entry.color)),
                            entry.id == cal_id,
                            idx == highlight,
                            row_h,
                            &t,
                            cx.listener(move |this, _ev, _window, cx| {
                                this.dispatch(Intent::EditorPickCalendar(idx), cx);
                                cx.stop_propagation();
                            }),
                            cx.listener(move |this, hovered, _window, cx| {
                                if *hovered {
                                    this.dispatch(Intent::EditorSetPopoverHighlight(idx), cx);
                                }
                            }),
                        ));
                    }
                    root = root.child(list);
                }
                EditorPopover::StartTime | EditorPopover::EndTime => {
                    let row_h = t.em(2.1);
                    let visible = time_slots.len().min(6);
                    let list_h = px(visible as f32 * f32::from(row_h)) + t.em(0.5);
                    let top_offset = if popover == EditorPopover::StartTime {
                        t.em(10.6)
                    } else {
                        t.em(13.4)
                    };
                    let mut list = div()
                        .id("editor-time-popover")
                        .absolute()
                        .right_0()
                        .top(top_offset)
                        .w(t.em(9.0))
                        .h(list_h)
                        .p(t.em(0.25))
                        .rounded(t.radius(0.75))
                        .border_1()
                        .border_color(with_alpha(t.color_alt, 0.14))
                        .bg(t.background)
                        .overflow_y_scroll()
                        .track_scroll(&self.popover_scroll)
                        .flex()
                        .flex_col();

                    for (idx, slot) in time_slots.iter().enumerate() {
                        list = list.child(popover_row(
                            ("time-pop-row", idx),
                            slot.label.clone(),
                            slot.detail.clone(),
                            None,
                            slot.selected,
                            idx == highlight,
                            row_h,
                            &t,
                            cx.listener(move |this, _ev, _window, cx| {
                                this.dispatch(Intent::EditorPickTimeSlot(idx), cx);
                                cx.stop_propagation();
                            }),
                            cx.listener(move |this, hovered, _window, cx| {
                                if *hovered {
                                    this.dispatch(Intent::EditorSetPopoverHighlight(idx), cx);
                                }
                            }),
                        ));
                    }
                    root = root.child(list);
                }
                EditorPopover::None => {}
            }
        }

        root
    }
}
