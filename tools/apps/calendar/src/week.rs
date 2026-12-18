//! Positions occurrences in the 7-column week grid: timed events as blocks in the
//! timeline (side by side where they overlap), all-day events as bars in the all-day row.

use std::cmp::Reverse;

use jiff::civil::{Date, DateTime};

use crate::{
    EventUi, SpanItemUi, WeekEventUi,
    editor_dates::MINUTES_PER_DAY,
    lanes::{Interval, assign_lanes},
    model::{Occurrence, When},
    period::DAYS_PER_WEEK,
};

const MIN_BLOCK_MINUTES: i32 = 15;

/// `events[i]` must be the UI form of `occurrences[i]`. Timed events are placed on
/// their start day and clipped at midnight; overlapping ones share the day column in lanes.
pub fn timed_events(
    monday: Date,
    events: &[EventUi],
    occurrences: &[Occurrence],
) -> Vec<WeekEventUi> {
    let mut placed: Vec<WeekEventUi> = occurrences
        .iter()
        .zip(events)
        .filter(|(occurrence, _)| !occurrence.all_day())
        .filter_map(|(occurrence, event)| place_timed(monday, occurrence, event))
        .collect();
    placed.sort_by_key(|item| (item.day, item.start_minute, Reverse(item.end_minute)));
    placed
        .chunk_by_mut(|a, b| a.day == b.day)
        .for_each(assign_day_lanes);
    placed
}

fn assign_day_lanes(day: &mut [WeekEventUi]) {
    let intervals: Vec<Interval> = day
        .iter()
        .map(|item| Interval {
            start: item.start_minute,
            end: item.end_minute,
        })
        .collect();
    for (item, placement) in day.iter_mut().zip(assign_lanes(&intervals)) {
        item.lane = placement.lane as i32;
        item.lane_count = placement.lane_count as i32;
    }
}

fn place_timed(monday: Date, occurrence: &Occurrence, event: &EventUi) -> Option<WeekEventUi> {
    let When::Timed { start, end } = occurrence.when else {
        return None;
    };
    let day = (start.date() - monday).get_days();
    if !(0..DAYS_PER_WEEK).contains(&day) {
        return None;
    }
    let start_minute = minute_of_day(start);
    let end_minute = if end.date() > start.date() {
        MINUTES_PER_DAY
    } else {
        minute_of_day(end)
    };
    Some(WeekEventUi {
        event: event.clone(),
        day,
        start_minute,
        end_minute: end_minute.max(start_minute + MIN_BLOCK_MINUTES),
        lane: 0,
        lane_count: 1,
    })
}

fn minute_of_day(time: DateTime) -> i32 {
    i32::from(time.hour()) * 60 + i32::from(time.minute())
}

/// All-day events as one bar each across the days they cover in this week, in lanes.
pub fn all_day_bars(
    monday: Date,
    events: &[EventUi],
    occurrences: &[Occurrence],
) -> Vec<SpanItemUi> {
    let mut bars: Vec<(Interval, bool, bool, &EventUi)> = occurrences
        .iter()
        .zip(events)
        .filter(|(occurrence, _)| occurrence.all_day())
        .filter_map(|(occurrence, event)| {
            let (first, last) = occurrence.touched_days();
            let (first, last) = ((first - monday).get_days(), (last - monday).get_days());
            if last < 0 || first >= DAYS_PER_WEEK {
                return None;
            }
            let interval = Interval {
                start: first.max(0),
                end: (last + 1).min(DAYS_PER_WEEK),
            };
            Some((interval, first < 0, last >= DAYS_PER_WEEK, event))
        })
        .collect();
    bars.sort_by_key(|(interval, ..)| (interval.start, Reverse(interval.end)));
    let intervals: Vec<Interval> = bars.iter().map(|(interval, ..)| *interval).collect();
    bars.iter()
        .zip(assign_lanes(&intervals))
        .map(|((interval, before, after, event), placement)| SpanItemUi {
            event: (*event).clone(),
            row: 0,
            column: interval.start,
            span: interval.end - interval.start,
            lane: placement.lane as i32,
            is_bar: true,
            continues_before: *before,
            continues_after: *after,
        })
        .collect()
}

/// Lanes the all-day row needs to show every bar.
pub fn lane_count(bars: &[SpanItemUi]) -> i32 {
    bars.iter().map(|bar| bar.lane + 1).max().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    fn occurrence(start: &str, end: &str, all_day: bool) -> Occurrence {
        Occurrence {
            calendar_id: "c".into(),
            calendar_name: "C".into(),
            uid: "u".into(),
            title: "T".into(),
            recurring: false,
            recurrence_id: None,
            when: crate::disk::parse_when(all_day, start, end).expect("valid test occurrence"),
        }
    }

    fn monday() -> Date {
        date(2026, 12, 14)
    }

    fn placed(item: Occurrence) -> Option<(i32, i32, i32)> {
        place_timed(monday(), &item, &EventUi::default())
            .map(|e| (e.day, e.start_minute, e.end_minute))
    }

    fn bars(items: &[Occurrence]) -> Vec<(i32, i32, i32, bool, bool)> {
        let events = vec![EventUi::default(); items.len()];
        all_day_bars(monday(), &events, items)
            .iter()
            .map(|bar| {
                (
                    bar.column,
                    bar.span,
                    bar.lane,
                    bar.continues_before,
                    bar.continues_after,
                )
            })
            .collect()
    }

    #[test]
    fn timed_event_is_positioned_by_minutes() {
        assert_eq!(
            placed(occurrence(
                "2026-12-17T09:30:00",
                "2026-12-17T10:00:00",
                false
            )),
            Some((3, 570, 600))
        );
    }

    #[test]
    fn overnight_event_is_clipped_at_midnight() {
        assert_eq!(
            placed(occurrence(
                "2026-12-17T23:00:00",
                "2026-12-18T01:00:00",
                false
            )),
            Some((3, 1380, 1440))
        );
    }

    #[test]
    fn timed_events_outside_the_week_are_dropped() {
        assert_eq!(
            placed(occurrence(
                "2026-12-21T09:00:00",
                "2026-12-21T10:00:00",
                false
            )),
            None
        );
    }

    #[test]
    fn overlapping_timed_events_sit_side_by_side_per_day() {
        let items = [
            occurrence("2026-12-17T09:00:00", "2026-12-17T11:00:00", false),
            occurrence("2026-12-17T10:00:00", "2026-12-17T12:00:00", false),
            occurrence("2026-12-18T10:00:00", "2026-12-18T12:00:00", false),
        ];
        let events = vec![EventUi::default(); items.len()];
        let lanes: Vec<_> = timed_events(monday(), &events, &items)
            .iter()
            .map(|e| (e.day, e.lane, e.lane_count))
            .collect();
        assert_eq!(lanes, vec![(3, 0, 2), (3, 1, 2), (4, 0, 1)]);
    }

    #[test]
    fn all_day_event_spans_its_days_and_is_clipped_to_the_week() {
        assert_eq!(
            bars(&[occurrence("2026-12-12", "2026-12-16", true)]),
            vec![(0, 2, 0, true, false)]
        );
        assert_eq!(
            bars(&[occurrence("2026-12-19", "2026-12-23", true)]),
            vec![(5, 2, 0, false, true)]
        );
        assert_eq!(
            bars(&[occurrence("2026-12-13", "2026-12-14", true)]),
            vec![]
        );
    }

    #[test]
    fn overlapping_all_day_events_stack_in_lanes() {
        let items = [
            occurrence("2026-12-14", "2026-12-17", true),
            occurrence("2026-12-15", "2026-12-16", true),
        ];
        assert_eq!(
            bars(&items),
            vec![(0, 3, 0, false, false), (1, 1, 1, false, false)]
        );
        let events = vec![EventUi::default(); items.len()];
        assert_eq!(lane_count(&all_day_bars(monday(), &events, &items)), 2);
    }
}
