//! Display codes and labels for extras and episode codes. Shared by the
//! series page and the player header through the records, so the two never
//! drift. Carried from src/shared/extraLabels.ts.

use super::classifier::format_number;
use anibeam_contract::ExtraKind;

pub fn extra_code(kind: ExtraKind) -> &'static str {
    match kind {
        ExtraKind::Op => "OP",
        ExtraKind::Ed => "ED",
        ExtraKind::Pv => "PV",
        ExtraKind::Sp => "SP",
        ExtraKind::Other => "EXTRA",
    }
}

/// `Extra.code`: the code plus the index, `OP1`; the bare code without one.
pub fn extra_code_with_index(kind: ExtraKind, index: Option<u32>) -> String {
    match index {
        Some(i) => format!("{}{i}", extra_code(kind)),
        None => extra_code(kind).to_string(),
    }
}

pub fn extra_label(
    kind: ExtraKind,
    index: Option<u32>,
    variant: Option<&str>,
    raw_label: Option<&str>,
) -> String {
    let idx_part = match (index, variant) {
        (Some(i), Some(v)) => format!(" {i}{v}"),
        (Some(i), None) => format!(" {i}"),
        (None, Some(v)) => format!(" {v}"),
        (None, None) => String::new(),
    };
    match kind {
        ExtraKind::Op => format!("Opening{idx_part}"),
        ExtraKind::Ed => format!("Ending{idx_part}"),
        ExtraKind::Pv => format!("Preview{idx_part}"),
        ExtraKind::Sp => format!("Special{idx_part}"),
        ExtraKind::Other => match raw_label {
            Some(raw) if !raw.is_empty() => {
                let mut chars = raw.chars();
                let first = chars.next().unwrap().to_uppercase().collect::<String>();
                format!("{first}{}", chars.as_str().to_lowercase())
            }
            _ => "Bonus".to_string(),
        },
    }
}

/// `S01E03` with a season, `EP 3` without, the number rendered canonically.
pub fn episode_code(season: Option<u32>, number: f64) -> String {
    match season {
        Some(s) => {
            let n = if number.fract() == 0.0 {
                format!("{:02}", number as i64)
            } else {
                format_number(number)
            };
            format!("S{s:02}E{n}")
        }
        None => format!("EP {}", format_number(number)),
    }
}
