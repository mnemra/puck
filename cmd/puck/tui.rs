//! The picker for `puck home` (R4, #3902, `docs/specs/2026-10-16-puck-home.md`):
//! one function, [`select`], the first reusable terminal piece for the other
//! terminal programs Peter expects to add (activity 7218). No widget library,
//! no state framework, no second screen.
//!
//! The terminal is built explicitly and never through `ratatui::try_init`,
//! which hard-codes stdout, installs a global panic hook, and whose restore
//! does not show the cursor. Order: raw mode on, alternate screen on, a
//! `Terminal` over the injected writer, the event loop, cursor shown, the
//! `Terminal` dropped, alternate screen off, raw mode off, flush. Every step's
//! error is reported to the caller after a best-effort restore of the rest;
//! none is swallowed by `Terminal`'s `Drop`.
//!
//! ⚠ One deviation from the spec's sentence order: the `Terminal` is dropped
//! before the alternate screen is left, not after raw mode is disabled. The
//! drop writes nothing once the cursor is shown, so no byte depends on it.

use std::io::{self, Write};

use ratatui::backend::CrosstermBackend;
use ratatui::crossterm::cursor::Show;
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use ratatui::crossterm::execute;
use ratatui::crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use ratatui::style::{Modifier, Style};
use ratatui::widgets::{Block, List, ListState};
use ratatui::{Frame, Terminal};
#[cfg(test)]
use ratatui::{TerminalOptions, Viewport};

/// What the user did.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Selection {
    /// Enter, on the item at this index.
    Picked(usize),
    /// Esc or Ctrl-C.
    Cancelled,
}

/// Single-list select over `items` on `writer`: Up/Down move, Enter picks,
/// Esc or Ctrl-C cancels. `items` must be non-empty.
///
/// The backend writes to `writer` (the caller passes stdout; stderr stays the
/// message stream). Reads key events from stdin.
pub(crate) fn select<W: Write>(writer: W, title: &str, items: &[String]) -> io::Result<Selection> {
    select_in(writer, title, items, Surface::Terminal)
}

/// Where the picker draws. `Fixed` exists so a test can drive the same code
/// over a writer without touching the host terminal: no raw mode, and a
/// viewport of known size instead of one read from a tty.
#[derive(Debug, Clone, Copy)]
enum Surface {
    Terminal,
    #[cfg(test)]
    Fixed(ratatui::layout::Rect),
}

impl Surface {
    fn raw_mode(self) -> bool {
        matches!(self, Self::Terminal)
    }
}

/// Keeps the first error; later ones are the cost of a best-effort restore.
fn keep(first: &mut Option<io::Error>, step: io::Result<()>) {
    if let Err(err) = step
        && first.is_none()
    {
        *first = Some(err);
    }
}

fn select_in<W: Write>(
    mut writer: W,
    title: &str,
    items: &[String],
    surface: Surface,
) -> io::Result<Selection> {
    let raw = surface.raw_mode();
    if raw {
        enable_raw_mode()?;
    }
    // A panic in the event loop would otherwise leave the user's terminal in
    // raw mode on the alternate screen with no cursor. Best effort, to stdout,
    // and only while unwinding; the normal path restores through its own
    // steps below and disarms this.
    let mut on_panic = PanicRestore::new(move || {
        #[cfg(test)]
        PANIC_RESTORES.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        if raw {
            let mut out = io::stdout();
            drop(execute!(out, Show, LeaveAlternateScreen));
            drop(disable_raw_mode());
        }
    });
    let mut first: Option<io::Error> = None;
    let mut picked: Option<Selection> = None;
    let mut alt = false;
    match execute!(writer, EnterAlternateScreen) {
        Ok(()) => {
            alt = true;
            match drive(&mut writer, title, items, surface) {
                Ok(selection) => picked = Some(selection),
                Err(err) => first = Some(err),
            }
        }
        Err(err) => first = Some(err),
    }
    if alt {
        keep(&mut first, execute!(writer, LeaveAlternateScreen));
    }
    if raw {
        keep(&mut first, disable_raw_mode());
    }
    keep(&mut first, writer.flush());
    on_panic.disarm();
    match (first, picked) {
        (Some(err), _) => Err(err),
        (None, Some(selection)) => Ok(selection),
        (None, None) => Err(io::Error::other("the picker produced no selection")),
    }
}

/// The terminal's whole life: build it, run the loop, show the cursor, drop it.
fn drive<W: Write>(
    writer: &mut W,
    title: &str,
    items: &[String],
    surface: Surface,
) -> io::Result<Selection> {
    let backend = CrosstermBackend::new(&mut *writer);
    let mut terminal = match surface {
        Surface::Terminal => Terminal::new(backend)?,
        #[cfg(test)]
        Surface::Fixed(area) => Terminal::with_options(
            backend,
            TerminalOptions {
                viewport: Viewport::Fixed(area),
            },
        )?,
    };
    let mut state = ListState::default().with_selected(Some(0));
    let outcome = loop {
        terminal.draw(|frame| render(frame, title, items, &mut state))?;
        if let Some(outcome) = react(&mut state, items.len())? {
            break outcome;
        }
    };
    terminal.show_cursor()?;
    terminal.backend_mut().flush()?;
    Ok(outcome)
}

fn render(frame: &mut Frame<'_>, title: &str, items: &[String], state: &mut ListState) {
    let list = List::new(items.iter().map(String::as_str))
        .block(Block::bordered().title(title))
        .highlight_symbol("> ")
        .highlight_style(Style::new().add_modifier(Modifier::REVERSED));
    frame.render_stateful_widget(list, frame.area(), state);
}

/// Blocks for one event. `Some` ends the loop; `None` redraws.
fn react(state: &mut ListState, len: usize) -> io::Result<Option<Selection>> {
    let Event::Key(key) = event::read()? else {
        return Ok(None);
    };
    if key.kind != KeyEventKind::Press {
        return Ok(None);
    }
    let selected = state.selected().unwrap_or(0);
    Ok(match key.code {
        KeyCode::Up => {
            state.select(Some(selected.saturating_sub(1)));
            None
        }
        KeyCode::Down => {
            state.select(Some((selected + 1).min(len.saturating_sub(1))));
            None
        }
        KeyCode::Enter => Some(Selection::Picked(selected)),
        KeyCode::Esc => Some(Selection::Cancelled),
        // Raw mode turns Ctrl-C into a key event instead of SIGINT.
        KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
            Some(Selection::Cancelled)
        }
        _ => None,
    })
}

/// Counts how often `select_in`'s panic restore ran, so a test can tell that
/// it is armed (a unit test of `PanicRestore` alone cannot).
#[cfg(test)]
static PANIC_RESTORES: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Runs `on_panic` if dropped while unwinding from a panic and still armed.
struct PanicRestore<F: FnMut()> {
    on_panic: F,
    armed: bool,
}

impl<F: FnMut()> PanicRestore<F> {
    fn new(on_panic: F) -> Self {
        Self {
            on_panic,
            armed: true,
        }
    }

    fn disarm(&mut self) {
        self.armed = false;
    }
}

impl<F: FnMut()> Drop for PanicRestore<F> {
    fn drop(&mut self) {
        if self.armed && std::thread::panicking() {
            (self.on_panic)();
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::{self, Write};

    use ratatui::layout::Rect;

    use super::{PanicRestore, Surface, select_in};

    /// `select_in` itself arms the guard: a panic inside the terminal's life
    /// reaches the restore. Fails if the guard stops being created or is
    /// disarmed before the loop.
    #[test]
    fn r4_select_in_arms_the_panic_restore() {
        struct PanicWriter(u32);
        impl Write for PanicWriter {
            #[expect(
                clippy::panic_in_result_fn,
                reason = "the point of this writer is to panic inside the terminal's life"
            )]
            fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
                // Let the alternate-screen enter (the first write) succeed;
                // panic inside the terminal's life.
                self.0 += 1;
                if self.0 > 1 {
                    panic!("simulated panic while drawing");
                }
                Ok(buf.len())
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        let before = super::PANIC_RESTORES.load(std::sync::atomic::Ordering::SeqCst);
        let items = vec!["main".to_string()];
        let outcome = std::panic::catch_unwind(|| {
            select_in(
                PanicWriter(0),
                "pick",
                &items,
                Surface::Fixed(Rect::new(0, 0, 40, 10)),
            )
        });
        assert!(outcome.is_err(), "the writer was meant to panic");
        let after = super::PANIC_RESTORES.load(std::sync::atomic::Ordering::SeqCst);
        assert!(after > before, "select_in did not arm the panic restore");
    }

    /// A panic in the event loop must put the terminal back.
    #[test]
    fn r4_a_panic_runs_the_restore() {
        let mut ran = false;
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _guard = PanicRestore::new(|| ran = true);
            panic!("simulated failure in the event loop");
        }));
        assert!(outcome.is_err());
        assert!(ran, "the guard did not restore on panic");
    }

    /// The normal path restores through its own steps, so the guard must not
    /// run a second time.
    #[test]
    fn r4_a_disarmed_guard_does_nothing_on_drop() {
        let mut ran = false;
        {
            let mut guard = PanicRestore::new(|| ran = true);
            guard.disarm();
        }
        assert!(!ran);
        let mut ran_armed_without_panic = false;
        drop(PanicRestore::new(|| ran_armed_without_panic = true));
        assert!(
            !ran_armed_without_panic,
            "an armed guard must only act while panicking"
        );
    }

    /// A writer whose first write fails with a recognisable OS error.
    struct FailingWriter;

    impl Write for FailingWriter {
        fn write(&mut self, _buf: &[u8]) -> io::Result<usize> {
            Err(io::Error::from_raw_os_error(libc::EIO))
        }
        fn flush(&mut self) -> io::Result<()> {
            Err(io::Error::from_raw_os_error(libc::EIO))
        }
    }

    /// R4: a failing backend write surfaces as the writer's own OS error,
    /// not as a swallowed `Terminal` drop or a raw-mode error.
    #[test]
    fn r4_failing_writer_yields_its_own_os_error() {
        let items = vec!["main".to_string(), "repo-a".to_string()];
        let err = select_in(
            FailingWriter,
            "pick",
            &items,
            Surface::Fixed(Rect::new(0, 0, 40, 10)),
        )
        .expect_err("a failing writer must fail the picker");
        assert_eq!(err.raw_os_error(), Some(libc::EIO), "{err:?}");
    }
}
