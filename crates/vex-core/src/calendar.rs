use crate::state::vex_config_dir;
use chrono::{Datelike, Duration, NaiveDate};
use serde::{Deserialize, Serialize};
use std::fs;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CalendarDay {
    pub day: u32,
    pub is_current_month: bool,
    pub is_today: bool,
    pub date_iso: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AgendaEvent {
    pub id: String,
    pub date_iso: String,
    pub time: String,
    pub title: String,
}

/// Builds a 42-day (6-week) calendar grid starting on Sunday for the given `(year, month)`.
pub fn build_month_grid(year: i32, month: u32, today: NaiveDate) -> Vec<CalendarDay> {
    let first_of_month =
        NaiveDate::from_ymd_opt(year, month, 1).unwrap_or_else(|| NaiveDate::from_ymd_opt(2026, 1, 1).unwrap_or(today));
    let offset_days = i64::from(first_of_month.weekday().num_days_from_sunday());
    let grid_start = first_of_month - Duration::days(offset_days);

    (0..42)
        .map(|i| {
            let date = grid_start + Duration::days(i);
            CalendarDay {
                day: date.day(),
                is_current_month: date.month() == month && date.year() == year,
                is_today: date == today,
                date_iso: date.format("%Y-%m-%d").to_string(),
            }
        })
        .collect()
}

/// Loads local agenda events from `~/.vex/agenda.json`.
pub fn load_agenda() -> Vec<AgendaEvent> {
    let Some(dir) = vex_config_dir() else {
        return Vec::new();
    };
    let Ok(raw) = fs::read_to_string(dir.join("agenda.json")) else {
        return Vec::new();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

/// Saves local agenda events to `~/.vex/agenda.json`.
pub fn save_agenda(events: &[AgendaEvent]) -> Result<(), String> {
    let dir = vex_config_dir().ok_or_else(|| "Could not resolve home directory".to_string())?;
    fs::create_dir_all(&dir).map_err(|e| format!("Failed to create ~/.vex directory: {e}"))?;
    let json = serde_json::to_string_pretty(events)
        .map_err(|e| format!("Failed to serialize agenda: {e}"))?;
    fs::write(dir.join("agenda.json"), json)
        .map_err(|e| format!("Failed to write agenda.json: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_month_grid_returns_42_days_and_marks_today() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 21).unwrap();
        let grid = build_month_grid(2026, 12, today);
        assert_eq!(grid.len(), 42);
        let today_entries: Vec<_> = grid.iter().filter(|d| d.is_today).collect();
        assert_eq!(today_entries.len(), 1);
        assert_eq!(today_entries[0].date_iso, "2026-12-21");
    }
}
