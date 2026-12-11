//! What the service tells the person who runs it: a full line on stderr, which
//! launchd keeps in `~/Library/Logs/attic`, and a second line for macOS
//! unified logging that never names a folder.

use std::ffi::CString;
use std::fmt;
use std::io::Write;
use std::str::FromStr;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

/// How much a message matters, from the one nobody can miss to the one only
/// a person debugging wants. A level chosen in the config keeps its own
/// messages and every one before it in this order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    /// Something stopped or failed.
    Error,
    /// Something went wrong and attic carried on.
    Warning,
    /// Something happened that explains what the service is doing.
    Notice,
    /// What each step did: a batch applied, a notification sent.
    Info,
    /// Why a step did or did not act.
    Debug,
}

/// A level name that is not one of `error`, `warning`, `notice`, `info`,
/// `debug`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownLevel;

impl fmt::Display for UnknownLevel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("expected error, warning, notice, info or debug")
    }
}

impl FromStr for Level {
    type Err = UnknownLevel;

    fn from_str(text: &str) -> std::result::Result<Level, UnknownLevel> {
        match text.trim().to_ascii_lowercase().as_str() {
            "error" => Ok(Level::Error),
            "warning" => Ok(Level::Warning),
            "notice" => Ok(Level::Notice),
            "info" => Ok(Level::Info),
            "debug" => Ok(Level::Debug),
            _ => Err(UnknownLevel),
        }
    }
}

impl Level {
    const ALL: [Level; 5] = [
        Level::Error,
        Level::Warning,
        Level::Notice,
        Level::Info,
        Level::Debug,
    ];
}

/// Where a message goes besides stderr.
trait Sink {
    fn write(&self, level: Level, text: &str);
}

/// `syslog(3)`, which macOS routes into unified logging under the process
/// name, so `log show --predicate 'process == "attic"'` finds it.
struct SystemLog;

impl Sink for SystemLog {
    fn write(&self, level: Level, text: &str) {
        let message = c_text(text);
        // SAFETY: both arguments are NUL-terminated C strings that outlive
        // the call, and `%s` consumes exactly the one string given.
        unsafe { libc::syslog(priority(level), c"%s".as_ptr(), message.as_ptr()) };
    }
}

static SYSTEM_LOG: AtomicBool = AtomicBool::new(false);
static LEVEL: AtomicU8 = AtomicU8::new(Level::Notice as u8);

/// Keeps messages up to `level` from now on, on stderr and in the system log.
/// The service sets it from the config when it starts and each time it
/// reloads the config.
pub fn set_log_level(level: Level) {
    LEVEL.store(level as u8, Ordering::Relaxed);
}

/// The level messages are kept up to. [`Level::Notice`] until
/// [`set_log_level`] says otherwise.
pub fn log_level() -> Level {
    let stored = LEVEL.load(Ordering::Relaxed);
    Level::ALL
        .into_iter()
        .find(|l| *l as u8 == stored)
        .unwrap_or(Level::Notice)
}

fn enabled(level: Level, chosen: Level) -> bool {
    level <= chosen
}

/// Sends later [`record`] calls to unified logging as well. Only the
/// background service turns this on, so tests and the terminal app never
/// write to the system log.
pub fn enable_system_log() {
    SYSTEM_LOG.store(true, Ordering::Relaxed);
}

/// Writes `full` to stderr and, once [`enable_system_log`] was called,
/// `public` to unified logging at `level`, unless `level` is past the one
/// [`set_log_level`] chose. `public` must not name a folder
/// or file, quote an error that does, or carry file contents: the system log
/// is kept by macOS, shown in Console and bundled by sysdiagnose.
pub fn record(level: Level, full: &str, public: &str) {
    let system: Option<&dyn Sink> = SYSTEM_LOG.load(Ordering::Relaxed).then_some(&SystemLog);
    record_to(
        &mut std::io::stderr(),
        system,
        log_level(),
        level,
        full,
        public,
    );
}

/// [`record`] for a message with nothing private in it: the same text goes
/// to stderr and to the system log.
pub fn record_public(level: Level, text: &str) {
    record(level, text, text);
}

/// Writes `public` to unified logging only, for the terminal app, whose
/// screen stderr would garble. It does nothing until [`enable_system_log`]
/// was called.
pub fn record_system(level: Level, public: &str) {
    let system: Option<&dyn Sink> = SYSTEM_LOG.load(Ordering::Relaxed).then_some(&SystemLog);
    record_system_to(system, log_level(), level, public);
}

fn record_system_to(system: Option<&dyn Sink>, chosen: Level, level: Level, public: &str) {
    if let Some(system) = system
        && enabled(level, chosen)
    {
        system.write(level, public);
    }
}

fn record_to(
    stderr: &mut dyn Write,
    system: Option<&dyn Sink>,
    chosen: Level,
    level: Level,
    full: &str,
    public: &str,
) {
    if !enabled(level, chosen) {
        return;
    }
    // A closed stderr must not stop the service.
    let _ = writeln!(stderr, "{full}");
    if let Some(system) = system {
        system.write(level, public);
    }
}

fn priority(level: Level) -> libc::c_int {
    match level {
        Level::Error => libc::LOG_ERR,
        Level::Warning => libc::LOG_WARNING,
        Level::Notice => libc::LOG_NOTICE,
        Level::Info => libc::LOG_INFO,
        Level::Debug => libc::LOG_DEBUG,
    }
}

/// `text` as a C string. A NUL inside it would end the message early, so it
/// is dropped.
fn c_text(text: &str) -> CString {
    CString::new(text.replace('\0', "")).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[derive(Default)]
    struct Recording(RefCell<Vec<(Level, String)>>);

    impl Sink for Recording {
        fn write(&self, level: Level, text: &str) {
            self.0.borrow_mut().push((level, text.to_string()));
        }
    }

    #[test]
    fn stderr_gets_the_full_line_and_the_system_log_the_public_one() {
        let mut stderr = Vec::new();
        let system = Recording::default();
        record_to(
            &mut stderr,
            Some(&system),
            Level::Debug,
            Level::Warning,
            "attic: slow rescan of /Users/x/secret took 2.0s",
            "attic: a rescan took 2.0s",
        );
        assert_eq!(
            String::from_utf8(stderr).unwrap(),
            "attic: slow rescan of /Users/x/secret took 2.0s\n"
        );
        assert_eq!(
            *system.0.borrow(),
            [(Level::Warning, "attic: a rescan took 2.0s".to_string())]
        );
    }

    #[test]
    fn without_the_system_log_only_stderr_is_written() {
        let mut stderr = Vec::new();
        record_to(
            &mut stderr,
            None,
            Level::Debug,
            Level::Notice,
            "full",
            "public",
        );
        assert_eq!(String::from_utf8(stderr).unwrap(), "full\n");
    }

    #[test]
    fn a_closed_stderr_does_not_stop_the_system_log() {
        struct Closed;
        impl Write for Closed {
            fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
                Err(std::io::Error::other("closed"))
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let system = Recording::default();
        record_to(
            &mut Closed,
            Some(&system),
            Level::Debug,
            Level::Error,
            "full",
            "public",
        );
        assert_eq!(system.0.borrow().len(), 1);
    }

    #[test]
    fn levels_map_to_syslog_priorities() {
        assert_eq!(priority(Level::Error), libc::LOG_ERR);
        assert_eq!(priority(Level::Warning), libc::LOG_WARNING);
        assert_eq!(priority(Level::Notice), libc::LOG_NOTICE);
        assert_eq!(priority(Level::Info), libc::LOG_INFO);
        assert_eq!(priority(Level::Debug), libc::LOG_DEBUG);
    }

    #[test]
    fn a_level_parses_by_name_in_any_case() {
        for (text, level) in [
            ("error", Level::Error),
            ("WARNING", Level::Warning),
            (" notice ", Level::Notice),
            ("Info", Level::Info),
            ("debug", Level::Debug),
        ] {
            assert_eq!(text.parse::<Level>(), Ok(level), "{text}");
        }
        assert!("loud".parse::<Level>().is_err());
        assert!("".parse::<Level>().is_err());
    }

    #[test]
    fn a_message_is_kept_only_up_to_the_chosen_level() {
        let mut stderr = Vec::new();
        let system = Recording::default();
        for level in [
            Level::Error,
            Level::Warning,
            Level::Notice,
            Level::Info,
            Level::Debug,
        ] {
            record_to(
                &mut stderr,
                Some(&system),
                Level::Notice,
                level,
                "full",
                "public",
            );
        }
        let kept: Vec<Level> = system.0.borrow().iter().map(|(l, _)| *l).collect();
        assert_eq!(kept, [Level::Error, Level::Warning, Level::Notice]);
        assert_eq!(String::from_utf8(stderr).unwrap(), "full\n".repeat(3));
    }

    #[test]
    fn debug_keeps_everything_and_error_only_errors() {
        assert!(enabled(Level::Debug, Level::Debug));
        assert!(enabled(Level::Error, Level::Debug));
        assert!(!enabled(Level::Warning, Level::Error));
        assert!(enabled(Level::Error, Level::Error));
    }

    #[test]
    fn the_chosen_level_is_kept_for_later_messages() {
        set_log_level(Level::Info);
        assert_eq!(log_level(), Level::Info);
        set_log_level(Level::Notice);
        assert_eq!(log_level(), Level::Notice);
    }

    #[test]
    fn a_system_only_message_skips_stderr_and_respects_the_level() {
        let system = Recording::default();
        record_system_to(Some(&system), Level::Notice, Level::Notice, "kept");
        record_system_to(Some(&system), Level::Notice, Level::Debug, "dropped");
        record_system_to(None, Level::Debug, Level::Notice, "nowhere");
        assert_eq!(*system.0.borrow(), [(Level::Notice, "kept".to_string())]);
    }

    #[test]
    fn a_nul_in_a_message_is_dropped_not_fatal() {
        assert_eq!(c_text("a\0b").to_str().unwrap(), "ab");
        assert_eq!(c_text("").to_str().unwrap(), "");
    }
}
