//! Greedy lane assignment for overlapping intervals: each interval takes the first lane that is free at its
//! start; intervals that transitively overlap form a group sharing one lane count.

/// Half-open `[start, end)` range in any unit (days, minutes).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Interval {
    pub start: i32,
    pub end: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placement {
    pub lane: usize,
    /// Lanes used by the overlap group this interval belongs to.
    pub lane_count: usize,
}

/// Placements in input order. Intervals must be sorted by start, longer ones first on ties,
/// so long spans claim the upper lanes.
pub fn assign_lanes(intervals: &[Interval]) -> Vec<Placement> {
    let mut placements = Vec::with_capacity(intervals.len());
    let mut lane_ends: Vec<i32> = Vec::new();
    let mut group_start = 0;
    let mut group_end = i32::MIN;
    for (index, interval) in intervals.iter().enumerate() {
        if index > group_start && interval.start >= group_end {
            finish_group(&mut placements[group_start..], lane_ends.len());
            group_start = index;
            lane_ends.clear();
        }
        let lane = first_free_lane(&lane_ends, interval.start);
        if lane == lane_ends.len() {
            lane_ends.push(interval.end);
        } else {
            lane_ends[lane] = interval.end;
        }
        group_end = group_end.max(interval.end);
        placements.push(Placement {
            lane,
            lane_count: 0,
        });
    }
    finish_group(&mut placements[group_start..], lane_ends.len());
    placements
}

fn first_free_lane(lane_ends: &[i32], start: i32) -> usize {
    lane_ends
        .iter()
        .position(|&end| end <= start)
        .unwrap_or(lane_ends.len())
}

fn finish_group(group: &mut [Placement], lane_count: usize) {
    group
        .iter_mut()
        .for_each(|placement| placement.lane_count = lane_count);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lanes(ranges: &[(i32, i32)]) -> Vec<(usize, usize)> {
        let intervals: Vec<Interval> = ranges
            .iter()
            .map(|&(start, end)| Interval { start, end })
            .collect();
        assign_lanes(&intervals)
            .into_iter()
            .map(|p| (p.lane, p.lane_count))
            .collect()
    }

    #[test]
    fn disjoint_intervals_share_the_first_lane() {
        assert_eq!(
            lanes(&[(0, 2), (2, 4), (5, 6)]),
            vec![(0, 1), (0, 1), (0, 1)]
        );
    }

    #[test]
    fn overlapping_intervals_stack_and_reuse_freed_lanes() {
        assert_eq!(
            lanes(&[(0, 4), (1, 2), (2, 3), (3, 5)]),
            vec![(0, 2), (1, 2), (1, 2), (1, 2)]
        );
    }

    #[test]
    fn lane_count_is_per_overlap_group() {
        assert_eq!(
            lanes(&[(0, 2), (1, 3), (4, 5)]),
            vec![(0, 2), (1, 2), (0, 1)]
        );
    }

    #[test]
    fn three_way_overlap_uses_three_lanes() {
        assert_eq!(
            lanes(&[(0, 3), (0, 2), (1, 2)]),
            vec![(0, 3), (1, 3), (2, 3)]
        );
    }

    #[test]
    fn empty_input_has_no_placements() {
        assert!(assign_lanes(&[]).is_empty());
    }
}
