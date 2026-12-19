//! Drawing the app.

use std::path::Path;

use attic_core::inventory::{DiskUsage, Kind};
use attic_core::kernel::{age, human};
use attic_core::suggestions::Warning;
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::Line;
use ratatui::widgets::{Block, Borders, Clear, List, ListItem, ListState, Paragraph, Wrap};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

use super::app::{App, Focus, Row, Sort, View};

const BAR_CELLS: usize = 20;
/// The least room a path gets before the columns beside it give way.
const MIN_PATH_CELLS: usize = 24;
const FOOTER_NOTE: &str = "Moving to the Trash frees space once the Trash is emptied.";
/// Added to the note when the config allows deleting for good.
const NOTE_PERMANENT: &str = " D deletes for good, with no Trash.";

/// Draws the whole screen.
pub fn draw(frame: &mut Frame, app: &App, home: &Path) {
    let mut note = if app.permanent_delete {
        format!("{FOOTER_NOTE}{NOTE_PERMANENT}")
    } else {
        FOOTER_NOTE.to_string()
    };
    if let Some(snapshots) = &app.snapshot_note {
        note.push(' ');
        note.push_str(snapshots);
    }
    // Banners and the footer take one line each when they fit and wrap onto
    // more when the screen is narrow, so no text is cut off.
    let width = frame.area().width;
    let banner_lines: u16 = app.banners.iter().map(|b| wrapped_lines(b, width)).sum();
    let keys = super::help::footer_keys();
    let footer_height = wrapped_lines(&note, width) + wrapped_lines(keys, width);
    let [banners, disk, main, footer] = Layout::vertical([
        Constraint::Length(banner_lines),
        Constraint::Length(2),
        Constraint::Fill(1),
        Constraint::Length(footer_height),
    ])
    .areas(frame.area());

    let bold = Style::default().add_modifier(Modifier::BOLD);
    frame.render_widget(
        Paragraph::new(
            app.banners
                .iter()
                .map(|b| Line::styled(b.as_str(), bold))
                .collect::<Vec<_>>(),
        )
        .wrap(Wrap { trim: true }),
        banners,
    );
    frame.render_widget(
        Paragraph::new(disk_line("Disk", &app.disk, frame.area().width as usize)),
        disk,
    );

    match app.base_view() {
        View::Browse(dir) => draw_browse(frame, app, dir, home, main),
        _ => draw_overview(frame, app, home, main),
    }
    frame.render_widget(
        Paragraph::new(vec![Line::from(note), Line::from(keys)]).wrap(Wrap { trim: true }),
        footer,
    );

    match &app.view {
        View::Confirm {
            target,
            size,
            warnings,
            known,
            second,
        } => {
            let mut lines = vec![
                Line::styled("Move to the Trash?", bold),
                Line::from(""),
                Line::from(display_path(target, home)),
                Line::from(human(*size)),
            ];
            lines.extend(known_lines(known));
            for w in warnings {
                lines.push(Line::styled(format!("! {}", warning_text(*w)), bold));
            }
            lines.push(Line::from(""));
            lines.push(Line::from(if *second {
                "Press y again to move it to the Trash. Any other key cancels."
            } else {
                "y: move it to the Trash · any other key: cancel"
            }));
            dialog(frame, lines);
        }
        View::ConfirmDelete {
            target,
            size,
            files,
            warnings,
            known,
            name,
            typed,
        } => {
            let mut lines = vec![
                Line::styled("Delete for good?", bold),
                Line::from(""),
                Line::from(display_path(target, home)),
                Line::from(format!("{} in {files} files", human(*size))),
            ];
            lines.extend(known_lines(known));
            for w in warnings {
                lines.push(Line::styled(format!("! {}", warning_text(*w)), bold));
            }
            lines.push(Line::from(""));
            lines.push(Line::styled(
                "It does not go to the Trash and cannot be undone.",
                bold,
            ));
            lines.push(Line::from(format!("Type {name} to confirm: {typed}_")));
            lines.push(Line::from("Enter: delete · Esc: cancel"));
            dialog(frame, lines);
        }
        View::Legend => legend(frame),
        View::Message(text) => {
            let mut lines: Vec<Line> = text.lines().map(Line::from).collect();
            lines.push(Line::from(""));
            lines.push(Line::from("Press any key."));
            dialog(frame, lines);
        }
        _ => {}
    }
}

/// The `?` screen: the keys, the tags and the notes, from `help.rs`, over
/// the whole terminal. What does not fit a short terminal is cut off.
fn legend(frame: &mut Frame) {
    use super::help::{BETA, COULD_FREE, KEYS, TAGS};
    let bold = Style::default().add_modifier(Modifier::BOLD);
    let mut lines = vec![Line::styled("Keys", bold)];
    for k in &KEYS {
        lines.push(Line::from(format!("  {:<12} {}", k.keys, k.does)));
    }
    lines.push(Line::styled("On a suggestion's row", bold));
    for t in &TAGS {
        lines.push(Line::from(format!("  {:<12} {}", t.name, t.means)));
    }
    lines.push(Line::styled("Could free", bold));
    for note in COULD_FREE {
        lines.push(Line::from(format!("  {note}")));
    }
    lines.push(Line::styled("Beta", bold));
    lines.push(Line::from(format!(
        "  {} may change in a minor release.",
        BETA.join(", ")
    )));
    let area = frame.area();
    frame.render_widget(Clear, area);
    frame.render_widget(
        Paragraph::new(lines).wrap(Wrap { trim: false }).block(
            Block::default()
                .borders(Borders::ALL)
                .title("Help · any key closes"),
        ),
        area,
    );
}

/// What a well-known folder is, and what to know before cleaning it.
fn known_lines(known: &Option<attic_core::suggestions::KnownJunk>) -> Vec<Line<'static>> {
    known
        .iter()
        .flat_map(|k| [Line::from(k.shown_label()), Line::from(k.hint)])
        .collect()
}

/// The screen while a delete for good runs: where it is, and how to stop it.
/// It replaces the whole screen, since the app is not free to draw its own.
pub fn draw_deleting(frame: &mut Frame, status: &super::app::DeleteStatus) {
    let bold = Style::default().add_modifier(Modifier::BOLD);
    dialog(
        frame,
        vec![
            Line::styled("Deleting for good…", bold),
            Line::from(""),
            Line::from(status.shown.to_string()),
            Line::from(format!(
                "{} of about {} files",
                status.files,
                status.of.max(status.files)
            )),
            Line::from(""),
            Line::from("Esc stops. What is already deleted stays deleted."),
        ],
    );
}

fn draw_overview(frame: &mut Frame, app: &App, home: &Path, area: Rect) {
    let [top, bottom] =
        Layout::vertical([Constraint::Percentage(45), Constraint::Fill(1)]).areas(area);
    let title = match app.sort {
        Sort::Size => "Largest folders",
        Sort::Oldest => "Largest folders · least recently used first",
    };
    list(frame, app, Focus::Largest, title, home, top);
    let title = format!("Could free ~{}", human(app.suggestions.total));
    list(frame, app, Focus::Suggestions, &title, home, bottom);
}

fn list(frame: &mut Frame, app: &App, focus: Focus, title: &str, home: &Path, area: Rect) {
    let rows = app.overview_rows(focus);
    let width = area.width.saturating_sub(4) as usize;
    let items: Vec<ListItem> = rows
        .iter()
        .map(|r| ListItem::new(row_text(r, home, width, focus)))
        .collect();
    let focused = app.view_is_list() && app.focus == focus;
    render_list(frame, items, title, focused.then_some(app.selected), area);
}

fn draw_browse(frame: &mut Frame, app: &App, dir: &Path, home: &Path, area: Rect) {
    let extra = u16::from(app.browse_disk.is_some()) + u16::from(app.other_files.is_some());
    let [head, body, tail] = Layout::vertical([
        Constraint::Length(u16::from(app.browse_disk.is_some())),
        Constraint::Fill(1),
        Constraint::Length(extra.min(1)),
    ])
    .areas(area);
    if let Some(usage) = &app.browse_disk {
        frame.render_widget(
            Paragraph::new(disk_line("Volume", usage, area.width as usize)),
            head,
        );
    }
    let width = body.width.saturating_sub(4) as usize;
    let items: Vec<ListItem> = app
        .browse
        .iter()
        .map(|r| ListItem::new(row_text(r, home, width, Focus::Largest)))
        .collect();
    let sort = match app.sort {
        Sort::Size => "",
        Sort::Oldest => " · least recently used first",
    };
    let title = format!("{}{sort}", display_path(dir, home));
    render_list(
        frame,
        items,
        &title,
        app.view_is_list().then_some(app.selected),
        body,
    );
    if let Some((count, bytes)) = app.other_files {
        let s = if count == 1 { "" } else { "s" };
        frame.render_widget(
            Paragraph::new(format!("  {count} other file{s}, {}", human(bytes))),
            tail,
        );
    }
}

fn render_list(
    frame: &mut Frame,
    items: Vec<ListItem>,
    title: &str,
    selected: Option<usize>,
    area: Rect,
) {
    let widget = List::new(items)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(title.to_string()),
        )
        .highlight_style(Style::default().add_modifier(Modifier::REVERSED));
    let mut state = ListState::default().with_selected(selected);
    frame.render_stateful_widget(widget, area, &mut state);
}

fn row_text(r: &Row, home: &Path, width: usize, focus: Focus) -> String {
    let indent = "  ".repeat(r.depth as usize);
    let marker = if focus == Focus::Suggestions {
        "▸ "
    } else {
        ""
    };
    let kind = if r.kind == Kind::Dir { "/" } else { "" };
    let left = format!("{indent}{marker}{}{kind}", display_path(&r.path, home));
    let right = right_column(r, focus, width);
    let room = width.saturating_sub(right.width() + 1);
    let left = truncate(&left, room);
    let pad = room.saturating_sub(left.width());
    format!("{left}{} {right}", " ".repeat(pad))
}

/// The columns right of the path, in the first layout that leaves the path
/// at least [`MIN_PATH_CELLS`] of `width`, or the narrowest. As the screen
/// narrows they give up, in order: the word before the age ("untouched"),
/// the `rebuildable` word, then the age. Rows outside the suggestions have no
/// tags. Widths are worked out first and only the winning layout is built,
/// because this runs for every visible row on every redraw.
fn right_column(r: &Row, focus: Focus, width: usize) -> String {
    let size = human(r.size);
    let short = age(r.idle_days);
    let size_w = size.width().max(8);
    let age_w = |min: usize| short.width().max(min);
    let fits = |columns: usize| width.saturating_sub(columns + 1) >= MIN_PATH_CELLS;
    if focus != Focus::Suggestions {
        return if fits(size_w + 2 + age_w(18)) {
            format!("{size:>8}  {short:>18}")
        } else if fits(size_w + 2 + age_w(9)) {
            format!("{size:>8}  {short:>9}")
        } else {
            format!("{size:>8}")
        };
    }
    // "untouched " and "used today" are both 10 cells; the tags are 15.
    let long_w = if r.idle_days == 0 {
        10
    } else {
        10 + short.width()
    };
    const TAGS_W: usize = 15;
    let mark = if r.warned { "!" } else { " " };
    // Fixed-width tags keep the size and age columns aligned.
    let tags = || {
        format!(
            "  {:<11} {mark}",
            if r.rebuildable { "rebuildable" } else { "" }
        )
    };
    if fits(size_w + 2 + long_w.max(18) + TAGS_W) {
        let long = if r.idle_days == 0 {
            "used today".to_string()
        } else {
            format!("untouched {short}")
        };
        format!("{size:>8}  {long:>18}{}", tags())
    } else if fits(size_w + 2 + age_w(9) + TAGS_W) {
        format!("{size:>8}  {short:>9}{}", tags())
    } else if fits(size_w + 2 + age_w(9) + 3) {
        format!("{size:>8}  {short:>9}  {mark}")
    } else {
        format!("{size:>8}  {mark}")
    }
}

/// How many lines `text` takes when wrapped at spaces to `width` cells.
fn wrapped_lines(text: &str, width: u16) -> u16 {
    let width = usize::from(width.max(1));
    let (mut lines, mut used) = (1, 0);
    for word in text.split_whitespace() {
        let w = word.width();
        if used == 0 {
            used = w;
        } else if used + 1 + w <= width {
            used += 1 + w;
        } else {
            lines += 1;
            used = w;
        }
        // A word longer than the line breaks across lines.
        while used > width {
            lines += 1;
            used -= width;
        }
    }
    lines
}

/// Keeps the end of `text` (the file name matters most) within `room`
/// terminal cells, with `…` in front when something was cut.
fn truncate(text: &str, room: usize) -> String {
    if text.width() <= room {
        return text.to_string();
    }
    let mut kept = Vec::new();
    let mut used = 1;
    for c in text.chars().rev() {
        let w = c.width().unwrap_or(0);
        if used + w > room {
            break;
        }
        used += w;
        kept.push(c);
    }
    std::iter::once('…').chain(kept.into_iter().rev()).collect()
}
/// The disk usage line: label, a bar, and the numbers. The bar is left out
/// when the whole line would not fit in `width` cells.
fn disk_line(label: &str, usage: &DiskUsage, width: usize) -> String {
    let fraction = if usage.total == 0 {
        0.0
    } else {
        usage.used() as f64 / usage.total as f64
    };
    let numbers = format!(
        "{} used of {} ({:.0}%)",
        human(usage.used()),
        human(usage.total),
        fraction * 100.0
    );
    let filled = (fraction * BAR_CELLS as f64).round() as usize;
    let full = format!(
        "{label}  {}{}  {numbers}",
        "█".repeat(filled),
        "░".repeat(BAR_CELLS - filled.min(BAR_CELLS)),
    );
    if full.width() <= width {
        full
    } else {
        format!("{label}  {numbers}")
    }
}

fn dialog(frame: &mut Frame, lines: Vec<Line>) {
    let area = frame.area();
    let width = area.width.saturating_sub(8).min(80);
    let height = (lines.len() as u16 + 2).min(area.height);
    let rect = Rect {
        x: area.x + (area.width - width) / 2,
        y: area.y + (area.height - height) / 2,
        width,
        height,
    };
    frame.render_widget(Clear, rect);
    frame.render_widget(
        Paragraph::new(lines)
            .wrap(Wrap { trim: false })
            .block(Block::default().borders(Borders::ALL)),
        rect,
    );
}

fn warning_text(w: Warning) -> &'static str {
    match w {
        Warning::UnsavedRepo => {
            "Holds a git repository with uncommitted, stashed or unpushed work."
        }
        Warning::LibraryBundle => "A macOS library (Photos, Mail or Messages).",
        Warning::RecentlyUsed => "Used in the last week.",
    }
}

/// A path for one line of the screen: `~` for the home folder, control
/// characters (a newline in a name) shown as `?`.
pub fn display_path(path: &Path, home: &Path) -> String {
    let text = match path.strip_prefix(home) {
        Ok(rest) if rest.as_os_str().is_empty() => "~".to_string(),
        Ok(rest) => format!("~/{}", rest.to_string_lossy()),
        Err(_) => path.to_string_lossy().into_owned(),
    };
    text.chars()
        .map(|c| if c.is_control() { '?' } else { c })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tui::app::tests::fixture;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    fn render(app: &crate::tui::app::App, home: &std::path::Path) -> String {
        let mut terminal = Terminal::new(TestBackend::new(100, 40)).unwrap();
        terminal.draw(|f| draw(f, app, home)).unwrap();
        let buffer = terminal.backend().buffer().clone();
        let mut out = String::new();
        for y in 0..buffer.area.height {
            for x in 0..buffer.area.width {
                out.push_str(buffer[(x, y)].symbol());
            }
            out.push('\n');
        }
        out
    }

    #[test]
    fn overview_lists_largest_and_suggestions() {
        let f = fixture();
        let screen = render(&f.app(), &f.home);
        assert!(screen.contains("510 GB used of 1.0 TB (51%)"), "{screen}");
        assert!(screen.contains("Largest folders"), "{screen}");
        assert!(screen.contains("~/old"), "{screen}");
        assert!(screen.contains("Could free ~"), "{screen}");
        assert!(screen.contains("once the Trash is emptied"), "{screen}");
    }

    #[test]
    fn the_footer_offers_d_only_when_the_config_allows_it() {
        let mut f = fixture();
        let off = render(&f.app(), &f.home);
        assert!(!off.contains("D deletes for good"), "{off}");
        f.ctx.cfg.allow_permanent_delete = true;
        let on = render(&f.app(), &f.home);
        assert!(on.contains("D deletes for good"), "{on}");
    }

    #[test]
    fn the_delete_dialog_says_it_is_for_good_and_shows_what_to_type() {
        let f = fixture();
        let mut app = f.app();
        app.view = crate::tui::app::View::ConfirmDelete {
            target: f.home.join("old"),
            size: 601_000,
            files: 2,
            warnings: Vec::new(),
            known: None,
            name: "old".into(),
            typed: "ol".into(),
        };
        let screen = render(&app, &f.home);
        assert!(screen.contains("Delete for good?"), "{screen}");
        assert!(screen.contains("~/old"), "{screen}");
        assert!(screen.contains("in 2 files"), "{screen}");
        assert!(screen.contains("cannot be undone"), "{screen}");
        assert!(screen.contains("Type old to confirm: ol_"), "{screen}");
    }

    #[test]
    fn browse_shows_other_files_row() {
        let f = fixture();
        let mut app = f.app();
        app.view = crate::tui::app::View::Browse(f.home.join("old"));
        app.reload(&f.store, &f.ctx, &f.probe).unwrap();
        let screen = render(&app, &f.home);
        assert!(screen.contains("1 other file"), "{screen}");
    }

    #[test]
    fn messages_keep_their_line_breaks() {
        let f = fixture();
        let mut app = f.app();
        app.view = crate::tui::app::View::Message("first line\n  ~/second".into());
        let screen = render(&app, &f.home);
        let rows: Vec<&str> = screen.lines().collect();
        let i = rows
            .iter()
            .position(|r| r.contains("first line"))
            .expect(&screen);
        assert!(rows[i + 1].contains("~/second"), "{screen}");
    }

    fn render_at(
        app: &crate::tui::app::App,
        home: &std::path::Path,
        width: u16,
        height: u16,
    ) -> String {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal.draw(|f| draw(f, app, home)).unwrap();
        let buffer = terminal.backend().buffer().clone();
        let mut out = String::new();
        for y in 0..buffer.area.height {
            for x in 0..buffer.area.width {
                out.push_str(buffer[(x, y)].symbol());
            }
            out.push('\n');
        }
        out
    }

    fn row(path: &str, rebuildable: bool, warned: bool, idle_days: u64) -> Row {
        Row {
            path: path.into(),
            kind: Kind::File,
            size: 3_100_000_000,
            idle_days,
            depth: 0,
            rebuildable,
            warned,
        }
    }

    #[test]
    fn a_full_width_suggestion_row_keeps_its_layout() {
        // The README demos draw this layout, so it must not move.
        let r = row("/h/old/a.bin", true, true, 800);
        let text = row_text(&r, std::path::Path::new("/h"), 96, Focus::Suggestions);
        assert_eq!(
            text,
            format!(
                "{:<52} {:>8}  {:>18}  {:<11} {}",
                "▸ ~/old/a.bin", "3.1 GB", "untouched 2 years", "rebuildable", "!"
            )
        );
        let largest = row_text(&r, std::path::Path::new("/h"), 96, Focus::Largest);
        assert_eq!(
            largest,
            format!("{:<67} {:>8}  {:>18}", "~/old/a.bin", "3.1 GB", "2 years")
        );
    }

    #[test]
    fn a_narrow_suggestion_row_gives_the_path_its_room() {
        let home = std::path::Path::new("/h");
        let r = row("/h/projects/client-work/big-video.mov", true, true, 800);
        let text = row_text(&r, home, 56, Focus::Suggestions);
        assert_eq!(text.width(), 56, "{text}");
        assert!(text.contains("client-work/big-video.mov"), "{text}");
        assert!(text.contains("3.1 GB"), "{text}");
        assert!(text.contains("2 years"), "{text}");
        assert!(text.trim_end().ends_with('!'), "the warning stays: {text}");
    }

    #[test]
    fn the_columns_give_way_in_order_as_the_screen_narrows() {
        let home = std::path::Path::new("/h");
        let r = row("/h/projects/client-work/big-video.mov", true, true, 800);
        let at = |w| row_text(&r, home, w, Focus::Suggestions);
        let wide = at(96);
        assert!(
            wide.contains("untouched 2 years") && wide.contains("rebuildable"),
            "{wide}"
        );
        let mid = at(64);
        assert!(
            !mid.contains("untouched") && mid.contains("rebuildable"),
            "{mid}"
        );
        let narrow = at(56);
        assert!(
            !narrow.contains("rebuildable") && narrow.contains('!'),
            "{narrow}"
        );
        let tiny = at(34);
        assert!(tiny.contains("3.1 GB") && tiny.contains('!'), "{tiny}");
        for t in [&wide, &mid, &narrow, &tiny] {
            assert!(t.width() <= 96);
        }
        assert_eq!(tiny.width(), 34, "{tiny}");
    }

    #[test]
    fn the_footer_wraps_instead_of_cutting_the_key_hints() {
        let mut f = fixture();
        f.ctx.cfg.allow_permanent_delete = true;
        let app = f.app();
        for width in [80, 60, 40] {
            let screen = render_at(&app, &f.home, width, 30);
            let flat: String = screen.split_whitespace().collect::<Vec<_>>().join(" ");
            for part in ["c clean", "u unreadable", "q quit", "D deletes for good"] {
                assert!(flat.contains(part), "{part} missing at {width}: {screen}");
            }
        }
    }

    #[test]
    fn a_long_banner_wraps_so_its_end_stays_readable() {
        let mut f = fixture();
        f.ctx.agent_loaded = true;
        let mut app = f.app();
        app.banners = vec![
            "3 folders could not be read (press u to list them). Grant Full Disk Access to /opt/homebrew/bin/attic in System Settings."
                .into(),
        ];
        for width in [100, 60] {
            let screen = render_at(&app, &f.home, width, 30);
            let flat: String = screen.split_whitespace().collect::<Vec<_>>().join(" ");
            assert!(
                flat.contains("System Settings."),
                "cut at {width}: {screen}"
            );
        }
        // A banner that fits keeps its single line, so the list does not move.
        app.banners = vec!["short".into()];
        let screen = render_at(&app, &f.home, 100, 30);
        let rows: Vec<&str> = screen.lines().collect();
        assert!(rows[0].starts_with("short"), "{screen}");
        assert!(rows[1].starts_with("Disk"), "{screen}");
    }

    #[test]
    fn the_delete_screen_shows_the_path_the_counts_and_how_to_stop() {
        use crate::tui::app::DeleteStatus;
        for width in [100, 50] {
            let mut terminal = Terminal::new(TestBackend::new(width, 12)).unwrap();
            let status = DeleteStatus {
                shown: "~/projects/client-work/build",
                files: 1_200,
                of: 40_000,
            };
            terminal.draw(|f| draw_deleting(f, &status)).unwrap();
            let buffer = terminal.backend().buffer().clone();
            let mut screen = String::new();
            for y in 0..buffer.area.height {
                for x in 0..buffer.area.width {
                    screen.push_str(buffer[(x, y)].symbol());
                }
                screen.push('\n');
            }
            let flat: String = screen.split_whitespace().collect::<Vec<_>>().join(" ");
            for part in [
                "Deleting for good",
                "1200 of about 40000 files",
                "Esc stops",
            ] {
                assert!(flat.contains(part), "{part} missing at {width}: {screen}");
            }
        }
    }

    #[test]
    fn the_disk_line_drops_its_bar_before_it_is_cut() {
        let f = fixture();
        let app = f.app();
        let wide = render_at(&app, &f.home, 100, 30);
        assert!(wide.contains("█") && wide.contains("(51%)"), "{wide}");
        for width in [50, 40, 36] {
            let screen = render_at(&app, &f.home, width, 30);
            let disk = screen
                .lines()
                .find(|l| l.starts_with("Disk"))
                .expect(&screen);
            assert!(disk.contains("(51%)"), "cut at {width}: {disk}");
        }
        let bar = render_at(&app, &f.home, 60, 30);
        assert!(
            bar.contains("█") || bar.contains("░"),
            "the bar stays when it fits: {bar}"
        );
    }

    #[test]
    fn wrapped_lines_counts_like_a_word_wrapper() {
        assert_eq!(wrapped_lines("", 10), 1);
        assert_eq!(wrapped_lines("one two", 10), 1);
        assert_eq!(wrapped_lines("one two", 6), 2);
        assert_eq!(wrapped_lines("aaa bbb ccc", 7), 2);
        assert_eq!(wrapped_lines("aaaaaaaaaa", 4), 3);
        assert_eq!(wrapped_lines("a b", 0), 2);
    }

    #[test]
    fn a_tiny_terminal_draws_without_panicking() {
        let f = fixture();
        let app = f.app();
        for (w, h) in [(1, 1), (10, 3), (20, 6), (30, 8)] {
            render_at(&app, &f.home, w, h);
        }
    }

    #[test]
    fn a_wide_terminal_keeps_the_two_line_footer() {
        let f = fixture();
        let screen = render_at(&f.app(), &f.home, 120, 30);
        let rows: Vec<&str> = screen.lines().collect();
        let note = rows
            .iter()
            .position(|r| r.contains("once the Trash is emptied"))
            .unwrap();
        assert!(rows[note + 1].contains("q quit"), "{screen}");
        assert_eq!(note + 2, rows.len(), "nothing below the keys: {screen}");
    }

    #[test]
    fn the_footer_says_when_local_snapshots_may_hold_the_space() {
        let mut f = fixture();
        let app = f.app();
        let plain = render(&app, &f.home);
        assert!(!plain.contains("Time Machine"), "{plain}");
        f.probe.snapshots = Some(attic_core::suggestions::LocalSnapshots {
            count: 3,
            oldest: f.ctx.now - 2 * 86_400,
        });
        let app = f.app();
        let screen = render(&app, &f.home);
        // The sentence wraps with the rest of the footer, so look at it
        // with the line breaks and padding gone.
        let flat = screen.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(
            flat.contains("3 local Time Machine snapshots, the oldest 2 days old. Deleted space may not come back until macOS thins them."),
            "{screen}"
        );
        assert!(
            screen.contains("Moving to the Trash frees space"),
            "{screen}"
        );
        assert!(screen.contains("q quit"), "keys stay visible: {screen}");
    }

    #[test]
    fn the_legend_fits_80_by_24_and_explains_every_section() {
        let f = fixture();
        let mut app = f.app();
        app.view = crate::tui::app::View::Legend;
        let screen = render_at(&app, &f.home, 80, 24);
        for key in crate::tui::help::KEYS {
            assert!(screen.contains(key.keys), "key row {}: {screen}", key.keys);
            assert!(screen.contains(key.does), "{}: {screen}", key.does);
        }
        for tag in crate::tui::help::TAGS {
            assert!(
                screen.contains(tag.name) && screen.contains(tag.means),
                "{screen}"
            );
        }
        for note in crate::tui::help::COULD_FREE {
            assert!(screen.contains(note), "{note}: {screen}");
        }
        // The beta line wraps, so look at it with the breaks and padding gone.
        let flat = screen
            .replace('│', " ")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        assert!(flat.contains("may change in a minor release."), "{screen}");
        assert!(screen.contains("Help · any key closes"), "{screen}");
    }

    #[test]
    fn the_footer_with_the_help_hint_fits_80_columns_in_two_lines() {
        let f = fixture();
        let app = f.app();
        let screen = render_at(&app, &f.home, 80, 24);
        assert!(screen.contains("? help"), "{screen}");
        let hint = crate::tui::help::footer_keys();
        assert!(wrapped_lines(hint, 80) <= 2, "{hint}");
        assert!(!screen.contains("Help · any key closes"));
    }

    #[test]
    fn every_tag_a_suggestion_row_can_draw_has_a_legend_row() {
        let wide = row_text(
            &row("~/old/a.bin", true, true, 800),
            "/h".as_ref(),
            120,
            Focus::Suggestions,
        );
        for tag in crate::tui::help::TAGS {
            assert!(wide.contains(tag.name), "{} is not drawn: {wide}", tag.name);
        }
    }

    #[test]
    fn the_dialogs_say_what_a_known_folder_is() {
        let f = fixture();
        let known = attic_core::suggestions::known_junk(
            &f.home.join("Library/Developer/Xcode/DerivedData"),
            &f.home,
        );
        assert!(known.is_some());
        let mut app = f.app();
        app.view = crate::tui::app::View::Confirm {
            target: f.home.join("Library/Developer/Xcode/DerivedData"),
            size: 9_000_000_000,
            warnings: Vec::new(),
            known,
            second: false,
        };
        let screen = render(&app, &f.home);
        assert!(screen.contains("Xcode build output"), "{screen}");
        assert!(screen.contains("Xcode build output (beta)"), "{screen}");
        assert!(screen.contains("Xcode builds it again."), "{screen}");
        app.view = crate::tui::app::View::ConfirmDelete {
            target: f.home.join("Library/Developer/Xcode/DerivedData"),
            size: 9_000_000_000,
            files: 10,
            warnings: Vec::new(),
            known,
            name: "DerivedData".into(),
            typed: String::new(),
        };
        let screen = render(&app, &f.home);
        assert!(screen.contains("Xcode build output"), "{screen}");
        assert!(screen.contains("Delete for good?"), "{screen}");
    }

    #[test]
    fn truncation_counts_display_width() {
        use unicode_width::UnicodeWidthStr;
        let t = truncate("/Users/me/写真/とても長いフォルダ名", 12);
        assert!(t.width() <= 12, "{t:?} is {} wide", t.width());
        assert!(t.starts_with('…'));
    }

    #[test]
    fn odd_names_are_drawn_on_one_line() {
        assert_eq!(
            display_path(
                std::path::Path::new("/h/a\nb\tc"),
                std::path::Path::new("/h")
            ),
            "~/a?b?c"
        );
        assert_eq!(
            display_path(
                std::path::Path::new("/elsewhere/x"),
                std::path::Path::new("/h")
            ),
            "/elsewhere/x"
        );
    }
}
