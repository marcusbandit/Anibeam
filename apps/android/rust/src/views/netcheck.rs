//! The connection check in Settings: each step between the phone and its sources, as the
//! Slint app lists it, and the same lines as text to paste in a message.

use anibeam_core::i18n::tr;
use anibeam_core::{Call, Core, CoreError, NetCheck, Reply};
use serde::{Deserialize, Serialize};

/// The build asking, so the copied report says which one it came from.
#[derive(Debug, Default, Deserialize)]
pub struct Ask {
    #[serde(default)]
    version: String,
}

#[derive(Debug, Serialize)]
pub struct Report {
    /// All passed, or how many of how many failed.
    summary: String,
    #[serde(skip_serializing_if = "is_zero")]
    failed: usize,
    rows: Vec<Row>,
    /// Every line in plain text, for the clipboard.
    text: String,
}

#[derive(Debug, Serialize)]
pub struct Row {
    /// The step and how long it took.
    name: String,
    detail: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    ok: bool,
}

fn is_zero(n: &usize) -> bool {
    *n == 0
}

/// Runs the check. It waits on the network for seconds, so never on the UI thread.
pub fn run(core: &Core, ask: Ask) -> Result<Report, CoreError> {
    match core.call(Call::PhoneNetCheck)? {
        Reply::PhoneNetCheck { checks } => Ok(shape(&checks, &ask.version)),
        _ => Err(CoreError::internal("PhoneNetCheck answered something else")),
    }
}

/// The lines, failures and all, in the order the core ran them.
pub fn shape(checks: &[NetCheck], version: &str) -> Report {
    let version = if version.is_empty() {
        anibeam_core::VERSION
    } else {
        version
    };
    let failed = checks.iter().filter(|c| !c.ok).count();
    let summary = if failed == 0 {
        tr("more-check-all-ok", &[])
    } else {
        tr(
            "more-check-failed",
            &[("failed", failed.into()), ("total", checks.len().into())],
        )
    };
    let rows = checks
        .iter()
        .map(|c| Row {
            name: tr(
                "more-check-row",
                &[("step", c.name.as_str().into()), ("ms", c.ms.into())],
            ),
            detail: c.detail.clone(),
            ok: c.ok,
        })
        .collect();
    // The header and the marks stay in English for whoever helps; the core already
    // words the steps and their details in the phone's language
    let text = std::iter::once(format!("Anibeam {version} connection check"))
        .chain(checks.iter().map(|c| {
            format!(
                "{} {}: {} ({} ms)",
                if c.ok { "OK  " } else { "FAIL" },
                c.name,
                c.detail,
                c.ms
            )
        }))
        .collect::<Vec<_>>()
        .join("\n");
    Report {
        summary,
        failed,
        rows,
        text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(name: &str, ok: bool, detail: &str, ms: u64) -> NetCheck {
        NetCheck {
            name: name.into(),
            ok,
            detail: detail.into(),
            ms,
        }
    }

    #[test]
    fn a_line_per_step_with_pass_or_fail() {
        let checks = [
            check("DNS feeds.example.org", true, "203.0.113.4", 12),
            check("HTTPS feeds.example.org", false, "timed out", 5000),
        ];
        let r = shape(&checks, "3.1.0");
        assert_eq!(r.failed, 1);
        assert_eq!(r.rows.len(), 2);
        assert!(r.rows[0].ok);
        assert!(!r.rows[1].ok);
        assert!(r.rows[0].name.contains("DNS feeds.example.org"));
        assert!(r.rows[0].name.contains("12"));
        assert_eq!(r.rows[1].detail, "timed out");
        assert!(r.summary.contains('1') && r.summary.contains('2'));
        assert_eq!(
            r.text,
            "Anibeam 3.1.0 connection check\n\
             OK   DNS feeds.example.org: 203.0.113.4 (12 ms)\n\
             FAIL HTTPS feeds.example.org: timed out (5000 ms)"
        );
    }

    #[test]
    fn all_passed_says_so_and_leaves_out_what_is_off() {
        let r = shape(&[check("TCP feeds.example.org", true, "open", 30)], "");
        assert_eq!(r.failed, 0);
        assert_eq!(r.summary, tr("more-check-all-ok", &[]));
        assert!(
            r.text
                .starts_with(&format!("Anibeam {}", anibeam_core::VERSION))
        );
        let v = serde_json::to_value(&r).unwrap();
        assert!(v.get("failed").is_none());
        assert_eq!(v["rows"][0]["ok"], true);
        let v = serde_json::to_value(shape(&[check("x", false, "", 1)], "1")).unwrap();
        assert!(v["rows"][0].get("ok").is_none());
        assert_eq!(v["failed"], 1);
    }
}
