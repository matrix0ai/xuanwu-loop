//! RFC 0015: headless libghostty-vt terminal that mirrors what xterm.js shows.

use ghostty_vt::fmt::{Formatter, FormatterOptions};
use ghostty_vt::terminal::{Options, Terminal};

/// Not `Send`: it lives on the PTY reader thread.
pub struct Screen {
    terminal: Terminal,
    size: (u16, u16),
}

impl Screen {
    pub fn new(rows: u16, cols: u16) -> Result<Self, String> {
        let terminal = Terminal::new(Options {
            cols,
            rows,
            max_scrollback: 0,
        })
        .map_err(|e| e.to_string())?;
        Ok(Self {
            terminal,
            size: (rows, cols),
        })
    }

    pub fn resize(&mut self, rows: u16, cols: u16) -> Result<(), String> {
        if (rows, cols) == self.size || rows == 0 || cols == 0 {
            return Ok(());
        }
        self.terminal
            .resize(cols, rows, 0, 0)
            .map_err(|e| e.to_string())?;
        self.size = (rows, cols);
        Ok(())
    }

    pub fn write(&mut self, bytes: &[u8]) {
        self.terminal.vt_write(bytes);
        drop(self.terminal.events());
    }

    /// The visible grid as plain text.
    pub fn text(&self) -> Result<String, String> {
        let options = FormatterOptions::new().with_trim(true);
        let mut formatter =
            Formatter::new(&self.terminal, options).map_err(|e| e.to_string())?;
        let bytes = formatter.format_alloc().map_err(|e| e.to_string())?;
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::Screen;

    #[test]
    fn a_redraw_replaces_the_old_text() {
        let mut screen = Screen::new(5, 40).unwrap();
        screen.write(b"working...\r\nold line");
        screen.write(b"\x1b[2J\x1b[HDo you want to proceed?\r\n\x1b[32m> 1. Yes\x1b[0m");
        let text = screen.text().unwrap();
        assert!(text.contains("Do you want to proceed?"), "{text:?}");
        assert!(text.contains("> 1. Yes"));
        assert!(!text.contains("old line"));
    }

    #[test]
    fn resize_changes_wrapping() {
        let mut screen = Screen::new(5, 40).unwrap();
        screen.resize(5, 10).unwrap();
        screen.write(b"0123456789abc");
        assert!(screen.text().unwrap().contains("0123456789\nabc"));
    }
}
