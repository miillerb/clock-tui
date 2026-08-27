//! Value parsers for the command line and the config file.
//!
//! Both read the same strings, so both go through here: a duration written in
//!  must be accepted exactly as one typed as an argument, or the
//! two would disagree about what "10m" means.

use std::sync::OnceLock;

use chrono::{
    DateTime, Duration, Local, LocalResult, NaiveDate, NaiveDateTime, NaiveTime, TimeZone,
};
use chrono_tz::Tz;
use ratatui::style::Color;
use regex::Regex;

fn duration_regex() -> &'static Regex {
    static DURATION_REGEX: OnceLock<Regex> = OnceLock::new();
    DURATION_REGEX.get_or_init(|| Regex::new(r"^(\d+)([smhdSMHD])$").expect("valid duration regex"))
}

fn hex_color_regex() -> &'static Regex {
    static HEX_COLOR_REGEX: OnceLock<Regex> = OnceLock::new();
    HEX_COLOR_REGEX.get_or_init(|| Regex::new(r"^#([0-9a-f]{6})$").expect("valid color regex"))
}

pub(super) fn parse_duration(s: &str) -> Result<Duration, String> {
    let cap = duration_regex()
        .captures(s)
        .ok_or_else(|| format!("{} is not a valid duration", s))?;

    let num = cap
        .get(1)
        .expect("duration regex captures number")
        .as_str()
        .parse::<i64>()
        .map_err(|_| format!("Duration is too large: {}", s))?;
    let unit = cap.get(2).unwrap().as_str().to_lowercase();

    let duration = match unit.as_str() {
        "s" => Duration::try_seconds(num),
        "m" => Duration::try_minutes(num),
        "h" => Duration::try_hours(num),
        "d" => Duration::try_days(num),
        _ => return Err(format!("Invalid duration: {}", s)),
    };

    duration.ok_or_else(|| format!("Duration is too large: {}", s))
}

pub(super) fn parse_size(s: &str) -> Result<u16, String> {
    let size = s
        .parse::<u16>()
        .map_err(|_| format!("Invalid clock size: {}", s))?;

    if size == 0 {
        Err("Clock size must be at least 1".to_string())
    } else {
        Ok(size)
    }
}

pub(super) fn parse_theme_name(value: &str) -> Result<String, String> {
    let theme = value.trim();
    if theme.is_empty() {
        Err("theme must not be empty".to_string())
    } else {
        Ok(theme.to_string())
    }
}

pub(super) fn parse_color(s: &str) -> Result<Color, String> {
    let s = s.to_lowercase();
    let s = s.trim();

    if let Some(index) = s
        .strip_prefix("colour")
        .or_else(|| s.strip_prefix("color"))
        .or(Some(s))
        .filter(|rest| !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()))
    {
        return index
            .parse::<u8>()
            .map(Color::Indexed)
            .map_err(|_| format!("Invalid palette index: {s} (valid range is 0-255)"));
    }

    match s {
        "black" => Ok(Color::Black),
        "red" => Ok(Color::Red),
        "green" => Ok(Color::Green),
        "yellow" => Ok(Color::Yellow),
        "blue" => Ok(Color::Blue),
        "magenta" => Ok(Color::Magenta),
        "cyan" => Ok(Color::Cyan),
        "gray" => Ok(Color::Gray),
        "darkgray" => Ok(Color::DarkGray),
        "lightred" => Ok(Color::LightRed),
        "lightgreen" => Ok(Color::LightGreen),
        "lightyellow" => Ok(Color::LightYellow),
        "lightblue" => Ok(Color::LightBlue),
        "lightmagenta" => Ok(Color::LightMagenta),
        "lightcyan" => Ok(Color::LightCyan),
        "white" => Ok(Color::White),
        s => {
            let cap = hex_color_regex()
                .captures(s)
                .ok_or_else(|| format!("Invalid color: {}", s))?;
            let hex = cap.get(1).expect("color regex captures hex value").as_str();
            let r = u8::from_str_radix(&hex[0..2], 16)
                .map_err(|error| format!("Invalid red channel in color {}: {}", s, error))?;
            let g = u8::from_str_radix(&hex[2..4], 16)
                .map_err(|error| format!("Invalid green channel in color {}: {}", s, error))?;
            let b = u8::from_str_radix(&hex[4..], 16)
                .map_err(|error| format!("Invalid blue channel in color {}: {}", s, error))?;
            Ok(Color::Rgb(r, g, b))
        }
    }
}

fn local_datetime(date_time: NaiveDateTime) -> Result<DateTime<Local>, String> {
    match Local.from_local_datetime(&date_time) {
        LocalResult::Single(date_time) => Ok(date_time),
        LocalResult::Ambiguous(_, _) => Err(format!("Ambiguous local time: {}", date_time)),
        LocalResult::None => Err(format!("Invalid local time: {}", date_time)),
    }
}

pub(super) fn parse_datetime(s: &str) -> Result<DateTime<Local>, String> {
    let s = s.trim();
    let today = Local::now().date_naive();

    let time = NaiveTime::parse_from_str(s, "%H:%M");
    if let Ok(time) = time {
        let time = NaiveDateTime::new(today, time);
        return local_datetime(time);
    }

    let time = NaiveTime::parse_from_str(s, "%H:%M:%S");
    if let Ok(time) = time {
        let time = NaiveDateTime::new(today, time);
        return local_datetime(time);
    }

    let date = NaiveDate::parse_from_str(s, "%Y-%m-%d");
    if let Ok(date) = date {
        let time = NaiveDateTime::new(date, NaiveTime::from_hms_opt(0, 0, 0).unwrap());
        return local_datetime(time);
    }

    let date_time = NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S");
    if let Ok(date_time) = date_time {
        return local_datetime(date_time);
    }

    let rfc_time = DateTime::parse_from_rfc3339(s);
    if let Ok(rfc_time) = rfc_time {
        return Ok(rfc_time.with_timezone(&Local));
    }

    Err("Invalid time format".to_string())
}

pub(super) fn parse_timezone(s: &str) -> Result<Tz, String> {
    s.parse::<Tz>().map_err(|error| error.to_string())
}
