use jiff::Span;
use jiff::civil::Date;

pub struct HeatmapWeek {
    pub start: Date,
    pub days: [Option<Date>; 7],
}

impl HeatmapWeek {
    fn new(first: Date, count: i32, start: i32) -> Self {
        let days = std::array::from_fn(|row| {
            let ordinal = start + i32::try_from(row).ok()?;
            if !(0..count).contains(&ordinal) {
                return None;
            }
            first.checked_add(Span::new().days(ordinal)).ok()
        });
        Self { start: first.saturating_add(Span::new().days(start)), days }
    }

    pub fn month_label_date(&self, first: Date) -> Option<Date> {
        self.days.iter().flatten().find(|date| date.day() == 1 || **date == first).copied()
    }
}

pub fn first_day(today: Date) -> Date {
    today.saturating_sub(Span::new().years(1)).saturating_add(Span::new().days(1))
}

pub fn week_index(first: Date, date: Date) -> usize {
    let week = ((date - first).get_days() + sunday_offset(first)) / 7;
    week as usize
}

pub fn heatmap_weeks(first: Date, last: Date) -> impl Iterator<Item = HeatmapWeek> {
    let offset = sunday_offset(first);
    let count = (last - first).get_days() + 1;
    let weeks = (offset + count + 6) / 7;
    (0..weeks).map(move |week| HeatmapWeek::new(first, count, week * 7 - offset))
}

fn sunday_offset(date: Date) -> i32 {
    i32::from(date.weekday().to_sunday_zero_offset())
}
