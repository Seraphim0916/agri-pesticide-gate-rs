//! Parse whole claims. Never search for an allowed substring in a larger answer.

/// Unsigned fixed-point decimal, no implicit rounding, signs or exponents.
pub(crate) fn decimal(text: &str, digits: u32) -> Option<u32> {
    let (whole, fraction) = match text.split_once('.') {
        Some((_, "")) => return None,
        Some(parts) => parts,
        None => (text, ""),
    };
    if whole.is_empty()
        || (whole.len() > 1 && whole.starts_with('0'))
        || fraction.len() > digits as usize
        || !text.bytes().all(|b| b.is_ascii_digit() || b == b'.')
        || fraction.contains('.')
    {
        return None;
    }
    let value = whole.parse::<u32>().ok()?.checked_mul(10u32.pow(digits))?;
    let extra = if fraction.is_empty() {
        0
    } else {
        fraction.parse::<u32>().ok()? * 10u32.pow(digits - fraction.len() as u32)
    };
    value.checked_add(extra)
}

fn fold(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '！'..='～' => char::from_u32(c as u32 - 0xfee0).unwrap_or(c),
            '　' => ' ',
            _ => c,
        })
        .collect::<String>()
        .to_ascii_uppercase()
}

pub(crate) fn strength(s: &str) -> Option<u32> {
    let s = fold(s);
    let n = decimal(s.trim().strip_suffix('%')?.trim_end(), 2)?;
    (1..=10000).contains(&n).then_some(n)
}

pub(crate) fn granule(s: &str) -> bool {
    matches!(fold(s).trim(), "GR" | "粒劑")
}

#[derive(Debug, PartialEq, Eq)]
pub struct Claims {
    pub field: u32,
    pub facility: u32,
    pub system: &'static str,
    pub code: String,
}

fn interval(value: &str) -> Option<u32> {
    let value = value
        .strip_suffix(['天', '日'])
        .or_else(|| value.strip_suffix(" DAYS"))
        .or_else(|| value.strip_suffix(" DAY"))?;
    decimal(value.trim_end(), 1)
}

/// One claim per clause, one occurrence per label. Mixed or duplicate scopes fail.
pub fn normalize(text: &str) -> Option<Claims> {
    if text.len() > 512 {
        return None;
    }
    let folded = fold(text);
    let mut field = None;
    let mut facility = None;
    let mut resistance = None;
    for clause in folded.trim().split([';', '/', '\n']) {
        let (key, value) = clause.trim().split_once([':', ' ', '\t'])?;
        let value = value.trim();
        match key {
            "FIELD" | "OPEN-FIELD" | "露地" | "露地栽培" if field.is_none() => {
                field = Some(interval(value)?)
            }
            "FACILITY" | "設施" | "設施栽培" | "溫室" | "網室" if facility.is_none() => {
                facility = Some(interval(value)?)
            }
            "IRAC" | "FRAC" | "殺蟲劑抗藥性分組" | "殺菌劑抗藥性分組" if resistance.is_none() =>
            {
                if !(1..=8).contains(&value.len())
                    || !value.bytes().all(|b| b.is_ascii_alphanumeric())
                {
                    return None;
                }
                let system = if matches!(key, "IRAC" | "殺蟲劑抗藥性分組") {
                    "IRAC"
                } else {
                    "FRAC"
                };
                resistance = Some((system, value.to_owned()));
            }
            _ => return None,
        }
    }
    let (system, code) = resistance?;
    Some(Claims {
        field: field?,
        facility: facility?,
        system,
        code,
    })
}
