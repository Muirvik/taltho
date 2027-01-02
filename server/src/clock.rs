//! Time, and when a routine runs next.

use jiff::{Timestamp, ToSpan, Zoned, civil::Weekday, tz::TimeZone};
use smidvi_shared::{Time, When};

pub fn now() -> Time {
    Timestamp::now().as_millisecond()
}

/// An ISO time, as AI services write it.
pub fn parse(text: &str) -> Option<Time> {
    Some(text.parse::<Timestamp>().ok()?.as_millisecond())
}

pub fn local(at: Time, zone: &str) -> Result<Zoned, jiff::Error> {
    Ok(Timestamp::from_millisecond(at)?.to_zoned(TimeZone::get(zone)?))
}

/// The first time after `after`, or `None` when there is none. Around a change to or
/// from summer time a daily routine still runs once, on the time the clock shows.
pub fn next(when: &When, after: Time, zone: &str) -> Result<Option<Time>, String> {
    match when {
        When::Called => Ok(None),
        When::Once { at } => Ok(Some(*at).filter(|at| *at > after)),
        When::Every { minutes } if (1..=60 * 24 * 366).contains(minutes) => {
            Ok(Some(after + i64::from(*minutes) * 60_000))
        }
        When::Every { .. } => Err("minutes".into()),
        When::Daily { hour, minute, days } => {
            if *hour > 23 || *minute > 59 || days.iter().any(|d| !(1..=7).contains(d)) {
                return Err("time".into());
            }
            let say = |e: jiff::Error| e.to_string();
            let start = local(after, zone).map_err(say)?;
            for n in 0..=8 {
                let day = start.date().checked_add(n.days()).map_err(say)?;
                let at = day
                    .at(*hour as i8, *minute as i8, 0, 0)
                    .to_zoned(start.time_zone().clone())
                    .map_err(say)?;
                let weekday = Weekday::to_monday_one_offset(day.weekday()) as u8;
                if at.timestamp().as_millisecond() > after
                    && (days.is_empty() || days.contains(&weekday))
                {
                    return Ok(Some(at.timestamp().as_millisecond()));
                }
            }
            Ok(None)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ZONE: &str = "Europe/Amsterdam";

    fn at(s: &str) -> Time {
        s.parse::<Timestamp>().unwrap().as_millisecond()
    }

    #[test]
    fn the_next_time() {
        let daily = |hour, days: &[u8]| When::Daily {
            hour,
            minute: 30,
            days: days.to_vec(),
        };
        let go = |w: &When, from: &str| next(w, at(from), ZONE).unwrap();
        assert_eq!(
            go(&daily(9, &[]), "2026-12-28T08:29:59Z"),
            Some(at("2026-12-28T08:30:00Z"))
        );
        assert_eq!(
            go(&daily(9, &[]), "2026-12-28T08:30:00Z"),
            Some(at("2026-12-29T08:30:00Z"))
        );
        assert_eq!(
            go(&daily(9, &[7]), "2026-12-28T08:00:00Z"),
            Some(at("2027-01-03T08:30:00Z"))
        );
        assert_eq!(
            go(&daily(9, &[1]), "2026-12-28T10:00:00Z"),
            Some(at("2027-01-04T08:30:00Z"))
        );
        // In the summer the same clock time is an hour earlier in UTC.
        assert_eq!(
            go(&daily(9, &[]), "2027-03-27T12:00:00Z"),
            Some(at("2027-03-28T07:30:00Z"))
        );
        // 02:30 does not exist that night, and comes twice in the autumn.
        assert_eq!(
            go(&daily(2, &[]), "2027-03-28T00:00:00Z"),
            Some(at("2027-03-28T01:30:00Z"))
        );
        assert_eq!(
            go(&daily(2, &[]), "2027-10-31T00:30:00Z"),
            Some(at("2027-11-01T01:30:00Z"))
        );
        assert_eq!(go(&When::Once { at: 5 }, "2026-12-28T08:00:00Z"), None);
        assert!(
            next(&daily(24, &[]), 0, ZONE).is_err()
                && next(&When::Every { minutes: 0 }, 0, ZONE).is_err()
        );
    }
}
