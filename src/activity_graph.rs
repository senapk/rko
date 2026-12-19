//! Study time aggregation, independent of terminal presentation.
use crate::history::HistoryEvent;
use chrono::{DateTime, Duration, NaiveDate};
use std::collections::BTreeMap;

pub type StudyDays = BTreeMap<NaiveDate, i64>;

/// Count gaps within the same task and calendar day, up to 30 minutes.
pub fn study_days(events: &[HistoryEvent]) -> StudyDays {
    let mut timeline: Vec<_> = events
        .iter()
        .filter_map(|event| {
            DateTime::parse_from_rfc3339(&event.timestamp)
                .ok()
                .map(|time| (time, event.reference.as_str()))
        })
        .collect();
    timeline.sort_by_key(|(time, reference)| (*time, *reference));
    let mut days = StudyDays::new();
    for (time, _) in &timeline {
        days.entry(time.date_naive()).or_default();
    }
    for pair in timeline.windows(2) {
        let (before, old) = pair[0];
        let (after, current) = pair[1];
        let seconds = (after - before).num_seconds();
        if old == current
            && before.date_naive() == after.date_naive()
            && (0..=1800).contains(&seconds)
        {
            *days.entry(after.date_naive()).or_default() += seconds;
        }
    }
    days
}

/// The daily view counts activity across tasks and ignores gaps of an hour or more.
pub fn daily_log_days(events: &[HistoryEvent]) -> StudyDays {
    let mut timeline = BTreeMap::<NaiveDate, Vec<DateTime<chrono::FixedOffset>>>::new();
    for event in events {
        if !matches!(
            event
                .payload
                .get("log_type")
                .and_then(|value| value.as_str()),
            Some("MOVE" | "EXEC" | "SELF")
        ) {
            continue;
        }
        if let Ok(time) = DateTime::parse_from_rfc3339(&event.timestamp) {
            timeline.entry(time.date_naive()).or_default().push(time);
        }
    }
    timeline
        .into_iter()
        .map(|(day, mut times)| {
            times.sort_unstable();
            let seconds = times
                .windows(2)
                .map(|pair| (pair[1] - pair[0]).num_seconds())
                .filter(|seconds| *seconds < 3600)
                .sum();
            (day, seconds)
        })
        .collect()
}

pub fn weekly_matrix(days: &StudyDays) -> Vec<[Option<i64>; 7]> {
    let (Some(first), Some(last)) = (days.keys().next(), days.keys().next_back()) else {
        return Vec::new();
    };
    let sunday = |day: NaiveDate| day - Duration::days(day.weekday().num_days_from_sunday() as i64);
    let first = sunday(*first);
    let mut week = sunday(*last);
    let mut rows = Vec::new();
    loop {
        let mut cells = [None; 7];
        for (i, cell) in cells.iter_mut().enumerate() {
            *cell = days.get(&(week + Duration::days(i as i64))).copied();
        }
        rows.push(cells);
        if week <= first {
            break;
        }
        week -= Duration::days(7);
    }
    rows
}

use chrono::Datelike;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn matrix_is_sunday_first_and_newest_first() {
        let days = [
            (NaiveDate::from_ymd_opt(2026, 12, 13).unwrap(), 60),
            (NaiveDate::from_ymd_opt(2026, 12, 21).unwrap(), 120),
        ]
        .into_iter()
        .collect();
        let matrix = weekly_matrix(&days);
        assert_eq!(matrix.len(), 2);
        assert_eq!(matrix[0][1], Some(120));
        assert_eq!(matrix[1][0], Some(60));
    }
}
