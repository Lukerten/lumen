//! Lays out the month grid: multi-day occurrences become one bar per week row, single-day
//! occurrences fill the remaining slots of their day, and whatever does not fit is counted
//! as the day's "+N" overflow. Each cell shows at most `VISIBLE_LANES` rows, so the UI cost
//! stays constant however busy a day is.

use jiff::civil::Date;

use crate::{
    EventUi, SpanItemUi,
    lanes::{Interval, assign_lanes},
    model::Occurrence,
};

/// Event rows per day cell.
pub const VISIBLE_LANES: usize = 2;
const DAYS_PER_WEEK: i32 = 7;

pub struct MonthLayout {
    pub items: Vec<SpanItemUi>,
    /// Hidden occurrences per grid day, in grid order.
    pub overflow: Vec<i32>,
}

/// Days an occurrence touches, as offsets from the first grid day (unclipped).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct DaySpan {
    occurrence: usize,
    first: i32,
    last: i32,
}

impl DaySpan {
    fn is_multi_day(self) -> bool {
        self.last > self.first
    }
}

/// `events[i]` must be the UI form of `occurrences[i]`, which are sorted by start.
pub fn layout(
    first_day: Date,
    day_count: usize,
    events: &[EventUi],
    occurrences: &[Occurrence],
) -> MonthLayout {
    let mut grid = Grid::new(day_count);
    let spans = day_spans(first_day, occurrences, grid.day_count());
    let (bars, singles): (Vec<DaySpan>, Vec<DaySpan>) =
        spans.into_iter().partition(|span| span.is_multi_day());
    let mut items = Vec::new();
    for row in 0..grid.row_count() {
        items.extend(place_bars(&mut grid, row, &bars, events));
    }
    items.extend(
        singles
            .iter()
            .filter_map(|span| place_chip(&mut grid, *span, events)),
    );
    MonthLayout {
        items,
        overflow: grid.hidden,
    }
}

fn day_spans(first_day: Date, occurrences: &[Occurrence], day_count: i32) -> Vec<DaySpan> {
    let offset = |date: Date| (date - first_day).get_days();
    occurrences
        .iter()
        .enumerate()
        .filter_map(|(occurrence, item)| {
            let (first, last) = item.touched_days()?;
            Some(DaySpan {
                occurrence,
                first: offset(first),
                last: offset(last),
            })
        })
        .filter(|span| span.last >= 0 && span.first < day_count)
        .collect()
}

/// A bar's part inside one week row, in row columns `[start, end)`.
struct Segment {
    span: DaySpan,
    start: i32,
    end: i32,
}

fn row_segments(row: i32, bars: &[DaySpan]) -> Vec<Segment> {
    let (row_start, row_end) = (row * DAYS_PER_WEEK, (row + 1) * DAYS_PER_WEEK);
    let mut segments: Vec<Segment> = bars
        .iter()
        .filter(|span| span.first < row_end && span.last >= row_start)
        .map(|span| Segment {
            span: *span,
            start: span.first.max(row_start) - row_start,
            end: (span.last + 1).min(row_end) - row_start,
        })
        .collect();
    segments.sort_by_key(|segment| (segment.start, -segment.end));
    segments
}

fn place_bars(grid: &mut Grid, row: i32, bars: &[DaySpan], events: &[EventUi]) -> Vec<SpanItemUi> {
    let segments = row_segments(row, bars);
    let intervals: Vec<Interval> = segments
        .iter()
        .map(|s| Interval {
            start: s.start,
            end: s.end,
        })
        .collect();
    let row_start = row * DAYS_PER_WEEK;
    segments
        .iter()
        .zip(assign_lanes(&intervals))
        .filter_map(|(segment, placement)| {
            let days = (row_start + segment.start)..(row_start + segment.end);
            if placement.lane >= VISIBLE_LANES {
                days.for_each(|day| grid.hide(day));
                return None;
            }
            days.for_each(|day| grid.occupy(day, placement.lane));
            Some(SpanItemUi {
                event: events[segment.span.occurrence].clone(),
                row,
                column: segment.start,
                span: segment.end - segment.start,
                lane: placement.lane as i32,
                is_bar: true,
                continues_before: segment.span.first < row_start,
                continues_after: segment.span.last >= row_start + DAYS_PER_WEEK,
            })
        })
        .collect()
}

fn place_chip(grid: &mut Grid, span: DaySpan, events: &[EventUi]) -> Option<SpanItemUi> {
    let Some(lane) = grid.free_lane(span.first) else {
        grid.hide(span.first);
        return None;
    };
    grid.occupy(span.first, lane);
    Some(SpanItemUi {
        event: events[span.occurrence].clone(),
        row: span.first / DAYS_PER_WEEK,
        column: span.first % DAYS_PER_WEEK,
        span: 1,
        lane: lane as i32,
        is_bar: false,
        continues_before: false,
        continues_after: false,
    })
}

/// Which lanes of each day are taken, and how many occurrences each day had to hide.
struct Grid {
    occupied: Vec<[bool; VISIBLE_LANES]>,
    hidden: Vec<i32>,
}

impl Grid {
    fn new(day_count: usize) -> Self {
        Self {
            occupied: vec![[false; VISIBLE_LANES]; day_count],
            hidden: vec![0; day_count],
        }
    }

    fn day_count(&self) -> i32 {
        self.occupied.len() as i32
    }

    fn row_count(&self) -> i32 {
        (self.day_count() + DAYS_PER_WEEK - 1) / DAYS_PER_WEEK
    }

    fn free_lane(&self, day: i32) -> Option<usize> {
        self.occupied
            .get(day as usize)?
            .iter()
            .position(|taken| !taken)
    }

    fn occupy(&mut self, day: i32, lane: usize) {
        if let Some(lanes) = self.occupied.get_mut(day as usize) {
            lanes[lane] = true;
        }
    }

    fn hide(&mut self, day: i32) {
        if let Some(count) = self.hidden.get_mut(day as usize) {
            *count += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    fn occurrence(title: &str, start: &str, end: &str, all_day: bool) -> Occurrence {
        Occurrence {
            calendar_id: "c".into(),
            calendar_name: "C".into(),
            uid: title.into(),
            title: title.into(),
            all_day,
            recurring: false,
            recurrence_id: None,
            local_start: start.into(),
            local_end: end.into(),
        }
    }

    /// Grid of two weeks from Monday 2026-12-07.
    fn run(occurrences: &[Occurrence]) -> MonthLayout {
        let events: Vec<EventUi> = occurrences
            .iter()
            .map(|o| EventUi {
                title: o.title.as_str().into(),
                ..EventUi::default()
            })
            .collect();
        layout(date(2026, 12, 7), 14, &events, occurrences)
    }

    fn summary(item: &SpanItemUi) -> (String, i32, i32, i32, i32, bool, bool, bool) {
        (
            item.event.title.to_string(),
            item.row,
            item.column,
            item.span,
            item.lane,
            item.is_bar,
            item.continues_before,
            item.continues_after,
        )
    }

    #[test]
    fn multi_day_event_is_split_at_the_week_boundary() {
        let layout = run(&[occurrence("Trip", "2026-12-12", "2026-12-16", true)]);
        let items: Vec<_> = layout.items.iter().map(summary).collect();
        assert_eq!(
            items,
            vec![
                ("Trip".into(), 0, 5, 2, 0, true, false, true),
                ("Trip".into(), 1, 0, 2, 0, true, true, false),
            ]
        );
    }

    #[test]
    fn event_starting_before_the_grid_continues_from_the_left() {
        let layout = run(&[occurrence("Old", "2026-12-01", "2026-12-09", true)]);
        assert_eq!(
            summary(&layout.items[0]),
            ("Old".into(), 0, 0, 2, 0, true, true, false)
        );
    }

    #[test]
    fn timed_event_crossing_midnight_is_a_bar() {
        let layout = run(&[occurrence(
            "Late",
            "2026-12-08T22:00:00",
            "2026-12-09T02:00:00",
            false,
        )]);
        assert_eq!(
            summary(&layout.items[0]),
            ("Late".into(), 0, 1, 2, 0, true, false, false)
        );
    }

    #[test]
    fn timed_event_ending_at_midnight_stays_a_chip() {
        let layout = run(&[occurrence(
            "Eve",
            "2026-12-08T20:00:00",
            "2026-12-09T00:00:00",
            false,
        )]);
        assert!(!layout.items[0].is_bar);
        assert_eq!(layout.items[0].span, 1);
    }

    #[test]
    fn overlapping_bars_take_separate_lanes() {
        let layout = run(&[
            occurrence("A", "2026-12-07", "2026-12-10", true),
            occurrence("B", "2026-12-08", "2026-12-12", true),
        ]);
        let lanes: Vec<_> = layout
            .items
            .iter()
            .map(|item| (item.event.title.to_string(), item.lane))
            .collect();
        assert_eq!(lanes, vec![("A".into(), 0), ("B".into(), 1)]);
    }

    #[test]
    fn chips_fill_lanes_left_free_by_bars_and_the_rest_overflows() {
        let layout = run(&[
            occurrence("Bar", "2026-12-07", "2026-12-09", true),
            occurrence("One", "2026-12-07T09:00:00", "2026-12-07T10:00:00", false),
            occurrence("Two", "2026-12-07T11:00:00", "2026-12-07T12:00:00", false),
            occurrence("Three", "2026-12-08T11:00:00", "2026-12-08T12:00:00", false),
        ]);
        let chips: Vec<_> = layout
            .items
            .iter()
            .filter(|i| !i.is_bar)
            .map(|i| (i.event.title.to_string(), i.column, i.lane))
            .collect();
        assert_eq!(chips, vec![("One".into(), 0, 1), ("Three".into(), 1, 1)]);
        assert_eq!(&layout.overflow[..3], &[1, 0, 0]);
    }

    #[test]
    fn bars_beyond_the_visible_lanes_count_as_overflow_on_each_day() {
        let layout = run(&[
            occurrence("A", "2026-12-07", "2026-12-09", true),
            occurrence("B", "2026-12-07", "2026-12-09", true),
            occurrence("C", "2026-12-07", "2026-12-09", true),
        ]);
        assert_eq!(layout.items.len(), 2);
        assert_eq!(&layout.overflow[..3], &[1, 1, 0]);
    }
}
