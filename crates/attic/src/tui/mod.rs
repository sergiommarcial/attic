//! The terminal app.

pub mod app;
pub mod help;
pub mod ui;

use std::ops::ControlFlow;
use std::time::{Duration, Instant};

use attic_core::cleanup::FinderTrasher;
use attic_core::inventory::{Store, volume_usage};
use attic_core::kernel::{AtticError, Paths, Result, load_config, now, roots};
use attic_core::suggestions::{CachedProbe, SystemProbe};
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEventKind};

use crate::commands::agent_loaded;
use app::{App, Context, DeleteStatus, Deps, Flow};

/// How often the app checks whether the service changed anything.
const REFRESH: Duration = Duration::from_secs(5);
/// The least time between two redraws of a long delete's progress.
const DELETE_REDRAW: Duration = Duration::from_millis(100);
/// How long a Spotlight or git answer is reused.
const PROBE_TTL: Duration = Duration::from_secs(300);

/// Runs the terminal app until `q`.
///
/// # Errors
///
/// When the store or the terminal fails.
pub fn run(paths: &Paths) -> Result<()> {
    let cfg = load_config(paths);
    let mut ctx = Context {
        roots: roots(&cfg, &paths.home),
        paths: paths.clone(),
        cfg,
        now: now(),
        disk: volume_usage(&paths.home)?,
        agent_loaded: agent_loaded(),
    };
    let mut store = Store::open(&paths.db)?;
    let probe = CachedProbe::new(SystemProbe, PROBE_TTL);
    let trasher = FinderTrasher;
    let mut app = App::load(&store, &ctx)?;
    let mut probed = false;

    let mut terminal = ratatui::try_init().map_err(|e| AtticError::Command {
        program: "terminal".into(),
        message: format!("none to draw in ({e}). `attic status` works without one."),
    })?;
    let result = (|| -> Result<()> {
        let terminal_error = |e: std::io::Error| AtticError::io("terminal", e);
        let mut seen = store.activity()?;
        loop {
            terminal
                .draw(|f| ui::draw(f, &app, &ctx.paths.home))
                .map_err(terminal_error)?;
            if !probed {
                // The first frame went out without waiting on Spotlight and
                // git; now fill in dates and warnings.
                probed = true;
                app.reload(&store, &ctx, &probe)?;
                continue;
            }
            if event::poll(REFRESH).map_err(terminal_error)? {
                if let Event::Key(key) = event::read().map_err(terminal_error)?
                    && key.kind == KeyEventKind::Press
                {
                    // A long delete calls this every few dozen removals: show
                    // how far it is and stop when Esc is pressed.
                    let mut last_draw = Instant::now().checked_sub(DELETE_REDRAW);
                    let mut watch = |status: &DeleteStatus| {
                        if last_draw.is_none_or(|t| t.elapsed() >= DELETE_REDRAW) {
                            last_draw = Some(Instant::now());
                            let _ = terminal.draw(|f| ui::draw_deleting(f, status));
                        }
                        while event::poll(Duration::ZERO).unwrap_or(false) {
                            if let Ok(Event::Key(key)) = event::read()
                                && key.kind == KeyEventKind::Press
                                && key.code == KeyCode::Esc
                            {
                                return ControlFlow::Break(());
                            }
                        }
                        ControlFlow::Continue(())
                    };
                    let mut deps = Deps {
                        store: &mut store,
                        trasher: &trasher,
                        probe: &probe,
                        watch: &mut watch,
                    };
                    if app.on_key(key.code, &ctx, &mut deps)? == Flow::Quit {
                        return Ok(());
                    }
                }
            } else {
                let current = store.activity()?;
                if current != seen {
                    seen = current;
                    ctx.now = now();
                    ctx.disk = volume_usage(&ctx.paths.home)?;
                    ctx.agent_loaded = agent_loaded();
                    app.reload(&store, &ctx, &probe)?;
                }
            }
        }
    })();
    ratatui::restore();
    result
}
