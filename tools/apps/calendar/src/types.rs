use jiff::civil::Date;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    pub const fn from_hex(hex: u32) -> Self {
        Self {
            r: ((hex >> 16) & 0xff) as u8,
            g: ((hex >> 8) & 0xff) as u8,
            b: (hex & 0xff) as u8,
        }
    }

    pub const fn to_u32(self) -> u32 {
        ((self.r as u32) << 16) | ((self.g as u32) << 8) | (self.b as u32)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ViewMode {
    #[default]
    Month,
    Week,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PanelMode {
    #[default]
    Agenda,
    Detail,
    Edit,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EditorAction {
    #[default]
    New,
    Edit,
    Move,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EditorPopover {
    #[default]
    None,
    Calendar,
    StartTime,
    EndTime,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CalendarRow {
    pub id: String,
    pub name: String,
    pub color: Rgb,
    pub color_slot: String,
    pub visible: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ColorSlot {
    pub slot: String,
    pub color: Rgb,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EventItem {
    pub calendar_id: String,
    pub calendar_name: String,
    pub uid: String,
    pub recurrence_id: String,
    pub recurring: bool,
    pub title: String,
    pub color: Rgb,
    pub all_day: bool,
    pub local_start: String,
    pub local_end: String,
    pub date: String,
    pub time_label: String,
    pub duration_label: String,
}

impl EventItem {
    pub fn key(&self) -> crate::model::EventKey {
        crate::model::EventKey {
            calendar_id: self.calendar_id.clone(),
            uid: self.uid.clone(),
            local_start: self.local_start.clone(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DayCell {
    pub date: Date,
    pub date_iso: String,
    pub day_label: String,
    pub weekday_label: String,
    pub in_period: bool,
    pub is_today: bool,
    pub is_selected: bool,
    pub overflow: i32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SpanItem {
    pub event: EventItem,
    pub row: i32,
    pub column: i32,
    pub span: i32,
    pub lane: i32,
    pub is_bar: bool,
    pub continues_before: bool,
    pub continues_after: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WeekEvent {
    pub event: EventItem,
    pub day: i32,
    pub start_minute: i32,
    pub end_minute: i32,
    pub lane: i32,
    pub lane_count: i32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EventDetailsView {
    pub loaded: bool,
    pub description: String,
    pub location: String,
}
