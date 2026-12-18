use crate::editor_dates;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SegmentAction {
    None,
    Edited,
    Advance,
    MovePrev,
    MoveNext,
    DeleteBackward,
    Accepted,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SegmentSpec {
    pub size: usize,
    pub placeholder: &'static str,
    pub minimum: i32,
    pub maximum: i32,
    pub step: i32,
    pub fallback: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SegmentBuffer {
    pub spec: SegmentSpec,
    pub text: String,
    pub selected_all: bool,
}

impl SegmentBuffer {
    pub fn new(spec: SegmentSpec) -> Self {
        Self {
            spec,
            text: String::new(),
            selected_all: false,
        }
    }

    pub fn set_text(&mut self, value: String) {
        self.text = value;
        self.selected_all = false;
    }

    pub fn focus_all(&mut self) {
        self.selected_all = !self.text.is_empty();
    }

    pub fn focus_end(&mut self) {
        self.selected_all = false;
    }

    pub fn focus_start(&mut self) {
        self.selected_all = false;
    }

    pub fn normalize(&mut self) -> bool {
        if self.spec.size == 2 && self.text.len() == 1 {
            self.text = format!("0{}", self.text);
            return true;
        }
        if self.spec.size == 4 && self.text.len() == 2 {
            self.text = format!("20{}", self.text);
            return true;
        }
        false
    }

    pub fn drop_last_digit(&mut self) {
        self.text.pop();
        self.selected_all = false;
    }

    pub fn step_by(&mut self, direction: i32) {
        let current: Option<i32> = self.text.parse().ok();
        let step = self.spec.step.max(1);
        let snapped = match current {
            None => self.spec.fallback,
            Some(v) if direction > 0 => (v.div_euclid(step)) * step + step,
            Some(v) => {
                let ceil = if v % step == 0 {
                    v
                } else {
                    (v.div_euclid(step) + 1) * step
                };
                ceil - step
            }
        };
        let range = self.spec.maximum - self.spec.minimum + 1;
        let next = if self.spec.size == 4 {
            snapped.clamp(self.spec.minimum, self.spec.maximum)
        } else {
            (snapped - self.spec.minimum).rem_euclid(range) + self.spec.minimum
        };
        self.text = format!("{:0width$}", next, width = self.spec.size);
        self.selected_all = true;
    }

    pub fn type_char(&mut self, ch: char) -> SegmentAction {
        if is_separator(ch) {
            if !self.text.is_empty() {
                self.normalize();
                self.selected_all = false;
                return SegmentAction::Advance;
            }
            return SegmentAction::None;
        }
        if !ch.is_ascii_digit() {
            return SegmentAction::None;
        }
        if self.selected_all {
            self.text.clear();
            self.selected_all = false;
        }
        if self.text.len() >= self.spec.size {
            return SegmentAction::None;
        }
        self.text.push(ch);
        if self.spec.size == 2
            && self.text.len() == 1
            && let Ok(digit) = self.text.parse::<i32>()
            && digit * 10 > self.spec.maximum
        {
            self.text = format!("0{}", self.text);
        }
        if self.text.len() >= self.spec.size {
            SegmentAction::Advance
        } else {
            SegmentAction::Edited
        }
    }

    pub fn backspace(&mut self) -> SegmentAction {
        if self.selected_all {
            self.text.clear();
            self.selected_all = false;
            return SegmentAction::Edited;
        }
        if self.text.is_empty() {
            return SegmentAction::DeleteBackward;
        }
        self.text.pop();
        SegmentAction::Edited
    }
}

fn is_separator(ch: char) -> bool {
    matches!(ch, '.' | ':' | '/' | '-' | ',' | ' ')
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DateFieldState {
    pub segments: [SegmentBuffer; 3],
    pub active: Option<usize>,
}

impl DateFieldState {
    pub fn new(today_iso: &str) -> Self {
        let today = editor_dates::date_segments(today_iso);
        let fallback_day = today.day.parse().unwrap_or(1);
        let fallback_month = today.month.parse().unwrap_or(1);
        let fallback_year = today.year.parse().unwrap_or(2026);
        Self {
            segments: [
                SegmentBuffer::new(SegmentSpec {
                    size: 2,
                    placeholder: "dd",
                    minimum: 1,
                    maximum: 31,
                    step: 1,
                    fallback: fallback_day,
                }),
                SegmentBuffer::new(SegmentSpec {
                    size: 2,
                    placeholder: "mm",
                    minimum: 1,
                    maximum: 12,
                    step: 1,
                    fallback: fallback_month,
                }),
                SegmentBuffer::new(SegmentSpec {
                    size: 4,
                    placeholder: "yyyy",
                    minimum: 1900,
                    maximum: 2199,
                    step: 1,
                    fallback: fallback_year,
                }),
            ],
            active: None,
        }
    }

    pub fn set_iso(&mut self, iso: &str) {
        let segs = editor_dates::date_segments(iso);
        self.segments[0].set_text(segs.day);
        self.segments[1].set_text(segs.month);
        self.segments[2].set_text(segs.year);
    }

    pub fn value(&self) -> String {
        let complete = self.segments[0].text.len() == 2
            && self.segments[1].text.len() == 2
            && self.segments[2].text.len() == 4;
        if !complete {
            return String::new();
        }
        let iso = format!(
            "{}-{}-{}",
            self.segments[2].text, self.segments[1].text, self.segments[0].text
        );
        if editor_dates::is_valid_date(&iso) {
            iso
        } else {
            String::new()
        }
    }

    pub fn is_broken(&self) -> bool {
        let complete = self.segments[0].text.len() == 2
            && self.segments[1].text.len() == 2
            && self.segments[2].text.len() == 4;
        if complete {
            self.value().is_empty()
        } else {
            self.active.is_none() && self.segments.iter().any(|s| !s.text.is_empty())
        }
    }

    pub fn focus_segment(&mut self, index: usize) {
        let prev = self.active;
        if let Some(p) = prev
            && p != index
        {
            self.segments[p].normalize();
        }
        self.active = Some(index.min(2));
        self.segments[index.min(2)].focus_all();
    }

    pub fn focus_first_open(&mut self) {
        for (i, seg) in self.segments.iter_mut().enumerate() {
            if seg.text.len() < seg.spec.size {
                self.active = Some(i);
                seg.focus_end();
                return;
            }
        }
        self.active = Some(0);
        self.segments[0].focus_all();
    }

    pub fn blur(&mut self) -> bool {
        let mut changed = false;
        if let Some(idx) = self.active.take() {
            changed = self.segments[idx].normalize();
            self.segments[idx].selected_all = false;
        }
        changed
    }

    pub fn type_char(&mut self, ch: char) -> (bool, bool) {
        let Some(idx) = self.active else {
            return (false, false);
        };
        match self.segments[idx].type_char(ch) {
            SegmentAction::None => (false, false),
            SegmentAction::Edited => (true, false),
            SegmentAction::Advance => {
                if idx + 1 < 3 {
                    self.active = Some(idx + 1);
                    self.segments[idx + 1].focus_all();
                    (true, false)
                } else {
                    (true, true)
                }
            }
            _ => (false, false),
        }
    }

    pub fn backspace(&mut self) -> bool {
        let Some(idx) = self.active else {
            return false;
        };
        match self.segments[idx].backspace() {
            SegmentAction::Edited => true,
            SegmentAction::DeleteBackward if idx > 0 => {
                self.active = Some(idx - 1);
                self.segments[idx - 1].drop_last_digit();
                self.segments[idx - 1].focus_end();
                true
            }
            _ => false,
        }
    }

    pub fn move_left(&mut self) -> bool {
        if let Some(idx) = self.active
            && idx > 0
        {
            self.segments[idx].normalize();
            self.active = Some(idx - 1);
            self.segments[idx - 1].focus_end();
            return true;
        }
        false
    }

    pub fn move_right(&mut self) -> bool {
        if let Some(idx) = self.active
            && idx + 1 < 3
        {
            self.segments[idx].normalize();
            self.active = Some(idx + 1);
            self.segments[idx + 1].focus_start();
            return true;
        }
        false
    }

    pub fn step(&mut self, direction: i32) -> bool {
        let Some(idx) = self.active else {
            return false;
        };
        self.segments[idx].step_by(direction);
        true
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimeFieldState {
    pub segments: [SegmentBuffer; 2],
    pub active: Option<usize>,
}

impl Default for TimeFieldState {
    fn default() -> Self {
        Self::new()
    }
}

impl TimeFieldState {
    pub fn new() -> Self {
        Self {
            segments: [
                SegmentBuffer::new(SegmentSpec {
                    size: 2,
                    placeholder: "hh",
                    minimum: 0,
                    maximum: 23,
                    step: 1,
                    fallback: 9,
                }),
                SegmentBuffer::new(SegmentSpec {
                    size: 2,
                    placeholder: "mm",
                    minimum: 0,
                    maximum: 59,
                    step: 5,
                    fallback: 0,
                }),
            ],
            active: None,
        }
    }

    pub fn set_time(&mut self, time: &str) {
        let segs = editor_dates::time_segments(time);
        self.segments[0].set_text(segs.hour);
        self.segments[1].set_text(segs.minute);
    }

    pub fn value(&self) -> String {
        if self.segments[0].text.len() != 2 || self.segments[1].text.len() != 2 {
            return String::new();
        }
        let candidate = format!("{}:{}", self.segments[0].text, self.segments[1].text);
        if editor_dates::parse_time(&candidate).is_some() {
            candidate
        } else {
            String::new()
        }
    }

    pub fn is_broken(&self) -> bool {
        self.value().is_empty()
            && self.active.is_none()
            && self.segments.iter().any(|s| !s.text.is_empty())
    }

    pub fn focus_segment(&mut self, index: usize) {
        let prev = self.active;
        if let Some(p) = prev
            && p != index
        {
            self.segments[p].normalize();
        }
        self.active = Some(index.min(1));
        self.segments[index.min(1)].focus_all();
    }

    pub fn focus_first_open(&mut self) {
        for (i, seg) in self.segments.iter_mut().enumerate() {
            if seg.text.len() < seg.spec.size {
                self.active = Some(i);
                seg.focus_end();
                return;
            }
        }
        self.active = Some(0);
        self.segments[0].focus_all();
    }

    pub fn blur(&mut self) -> bool {
        let mut changed = false;
        if let Some(idx) = self.active.take() {
            changed = self.segments[idx].normalize();
            self.segments[idx].selected_all = false;
        }
        changed
    }

    pub fn type_char(&mut self, ch: char) -> (bool, bool) {
        let Some(idx) = self.active else {
            return (false, false);
        };
        match self.segments[idx].type_char(ch) {
            SegmentAction::None => (false, false),
            SegmentAction::Edited => (true, false),
            SegmentAction::Advance => {
                if idx + 1 < 2 {
                    self.active = Some(1);
                    self.segments[1].focus_all();
                    (true, false)
                } else {
                    (true, true)
                }
            }
            _ => (false, false),
        }
    }

    pub fn backspace(&mut self) -> bool {
        let Some(idx) = self.active else {
            return false;
        };
        match self.segments[idx].backspace() {
            SegmentAction::Edited => true,
            SegmentAction::DeleteBackward if idx > 0 => {
                self.active = Some(0);
                self.segments[0].drop_last_digit();
                self.segments[0].focus_end();
                true
            }
            _ => false,
        }
    }

    pub fn move_left(&mut self) -> bool {
        if self.active == Some(1) {
            self.segments[1].normalize();
            self.active = Some(0);
            self.segments[0].focus_end();
            return true;
        }
        false
    }

    pub fn move_right(&mut self) -> bool {
        if self.active == Some(0) {
            self.segments[0].normalize();
            self.active = Some(1);
            self.segments[1].focus_start();
            return true;
        }
        false
    }

    pub fn step(&mut self, direction: i32) -> bool {
        let Some(idx) = self.active else {
            return false;
        };
        self.segments[idx].step_by(direction);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typing_high_digit_auto_pads_and_advances() {
        let mut date = DateFieldState::new("2026-12-17");
        date.set_iso("2026-12-17");
        date.focus_segment(0);
        let (edited, completed) = date.type_char('4');
        assert!(edited);
        assert!(!completed);
        assert_eq!(date.segments[0].text, "04");
        assert_eq!(date.active, Some(1));
        assert_eq!(date.value(), "2026-12-04");
    }

    #[test]
    fn typing_19_replaces_selected_day_and_advances() {
        let mut date = DateFieldState::new("2026-12-17");
        date.set_iso("2026-12-17");
        date.focus_segment(0);
        date.type_char('1');
        date.type_char('9');
        assert_eq!(date.value(), "2026-12-19");
        assert_eq!(date.active, Some(1));
    }

    #[test]
    fn typing_2330_in_time_fills_both_segments_and_completes() {
        let mut time = TimeFieldState::new();
        time.set_time("09:00");
        time.focus_segment(0);
        time.type_char('2');
        time.type_char('3');
        assert_eq!(time.active, Some(1));
        time.type_char('3');
        let (edited, completed) = time.type_char('0');
        assert!(edited);
        assert!(completed);
        assert_eq!(time.value(), "23:30");
    }

    #[test]
    fn minute_stepping_snaps_to_5_and_wraps() {
        let mut time = TimeFieldState::new();
        time.set_time("09:57");
        time.focus_segment(1);
        time.step(1);
        assert_eq!(time.segments[1].text, "00");
        time.step(-1);
        assert_eq!(time.segments[1].text, "55");
    }
}
