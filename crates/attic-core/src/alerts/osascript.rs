//! Showing a notification with `osascript`.

use std::process::Command;

use super::notifier::Notifier;
use crate::kernel::{AtticError, Result};

/// Uses `osascript`'s `display notification`. Clicking it does nothing,
/// since that needs a signed app bundle.
#[derive(Debug, Clone, Copy, Default)]
pub struct OsascriptNotifier;

impl Notifier for OsascriptNotifier {
    fn send(&self, title: &str, body: &str) -> Result<()> {
        let fail = |message: String| AtticError::Command {
            program: "osascript".into(),
            message,
        };
        let out = Command::new("osascript")
            .arg("-e")
            .arg(applescript(title, body))
            .output()
            .map_err(|e| fail(e.to_string()))?;
        if out.status.success() {
            Ok(())
        } else {
            Err(fail(
                String::from_utf8_lossy(&out.stderr).trim().to_string(),
            ))
        }
    }
}

/// The AppleScript line for a notification, with `"` and `\` escaped.
pub fn applescript(title: &str, body: &str) -> String {
    let quote = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
    format!(
        "display notification \"{}\" with title \"{}\"",
        quote(body),
        quote(title)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_quotes_and_backslashes() {
        assert_eq!(
            applescript("attic", r#"say "hi" \ bye"#),
            r#"display notification "say \"hi\" \\ bye" with title "attic""#
        );
    }
}
