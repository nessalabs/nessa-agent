use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(try_from = "String", into = "String")]
pub struct Time {
    told: String,
    day: bool,
}

impl TryFrom<String> for Time {
    type Error = &'static str;

    fn try_from(told: String) -> Result<Self, Self::Error> {
        Self::read(&told).ok_or("not a day or a minute")
    }
}

impl From<Time> for String {
    fn from(time: Time) -> Self {
        time.told
    }
}

impl Time {
    pub fn read(told: &str) -> Option<Self> {
        let (day, minute) = match told.split_once(' ') {
            Some((day, minute)) => (day, Some(minute)),
            None => (told, None),
        };
        let fits = is_a_day(day) && minute.is_none_or(is_a_minute);
        fits.then(|| Self {
            told: told.to_owned(),
            day: minute.is_none(),
        })
    }

    pub fn as_str(&self) -> &str {
        &self.told
    }

    pub fn is_day(&self) -> bool {
        self.day
    }
}

fn numbers<const N: usize>(told: &str, between: char, digits: [usize; N]) -> Option<[u32; N]> {
    let mut parts = told.split(between);
    let mut read = [0; N];
    for (number, digits) in read.iter_mut().zip(digits) {
        let part = parts.next()?;
        if part.len() != digits || !part.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        *number = part.parse().ok()?;
    }
    parts.next().is_none().then_some(read)
}

fn is_a_day(told: &str) -> bool {
    let Some([year, month, day]) = numbers(told, '-', [4, 2, 2]) else {
        return false;
    };
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    (1..=days).contains(&day)
}

fn is_a_minute(told: &str) -> bool {
    numbers(told, ':', [2, 2]).is_some_and(|[hour, minute]| hour < 24 && minute < 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_messages_013_a_day_that_is_none_is_no_time() {
        for day in ["2026-12-30", "2028-02-29", "2000-02-29"] {
            assert!(Time::read(day).unwrap().is_day(), "{day}");
        }
        assert!(!Time::read("2026-12-30 09:15").unwrap().is_day());
        for odd in [
            "",
            "yesterday",
            "now",
            "2026-1-3",
            "2026-02-29",
            "2100-02-29",
            "2026-04-31",
            "2026-13-01",
            "2026-00-10",
            "2026-01-00",
            "30/12/2026",
            "2026-12-30T09:15",
            "2026-12-30 24:00",
            "2026-12-30 09:60",
            "2026-12-30 ",
            "2026-12-30 09:15:00",
            "2026-12-30-01",
            "+026-12-30",
        ] {
            assert_eq!(Time::read(odd), None, "{odd:?}");
        }
    }
}
