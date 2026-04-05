use std::io::{self, BufWriter, Stdout, Write};

use crossterm::{
    cursor::MoveTo,
    style::{Attribute, Color, Print, ResetColor, SetAttribute, SetForegroundColor},
    terminal::{Clear, ClearType},
    QueueableCommand,
};

use crate::app::{App, MenuItem, Screen, Theme, MENU_ITEMS};
use crate::layout::GlyphPos;

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Cell {
    pub ch: char,
    pub fg: Color,
    pub attr: CellAttr,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CellAttr {
    None,
    Underline,
    #[allow(dead_code)]
    Bold,
}

impl Default for Cell {
    fn default() -> Self {
        Self {
            ch: ' ',
            fg: Color::Reset,
            attr: CellAttr::None,
        }
    }
}

pub struct Renderer {
    prev: Vec<Cell>,
    next: Vec<Cell>,
    /// Per-row dirty flag: set when any cell in the row is written during compose.
    row_dirty: Vec<bool>,
    cols: u16,
    rows: u16,
    force_full: bool,
    /// Reusable format buffer to avoid per-frame heap allocations.
    fmt_buf: String,
    /// Persistent stdout handle — locked once per flush via BufWriter.
    stdout: Stdout,
}

impl Renderer {
    pub fn new(cols: u16, rows: u16) -> Self {
        let size = (cols as usize) * (rows as usize);
        Self {
            prev: vec![Cell::default(); size],
            next: vec![Cell::default(); size],
            row_dirty: vec![false; rows as usize],
            cols,
            rows,
            force_full: true,
            fmt_buf: String::with_capacity(128),
            stdout: io::stdout(),
        }
    }

    pub fn resize(&mut self, cols: u16, rows: u16) {
        let size = (cols as usize) * (rows as usize);
        self.prev = vec![Cell::default(); size];
        self.next = vec![Cell::default(); size];
        self.row_dirty = vec![false; rows as usize];
        self.cols = cols;
        self.rows = rows;
        self.force_full = true;
    }

    #[inline(always)]
    fn idx(&self, col: u16, row: u16) -> usize {
        (row as usize) * (self.cols as usize) + (col as usize)
    }

    #[inline]
    fn put(&mut self, col: u16, row: u16, ch: char, fg: Color, attr: CellAttr) {
        if col < self.cols && row < self.rows {
            let i = self.idx(col, row);
            self.next[i] = Cell { ch, fg, attr };
            self.row_dirty[row as usize] = true;
        }
    }

    /// Write a string into the buffer with a single bounds check on the row.
    fn put_str(&mut self, col: u16, row: u16, s: &str, fg: Color, attr: CellAttr) {
        if row >= self.rows {
            return;
        }
        self.row_dirty[row as usize] = true;
        let row_start = self.idx(col, row);
        let max_col = self.cols as usize;
        for (i, ch) in s.chars().enumerate() {
            let c = col as usize + i;
            if c >= max_col {
                break;
            }
            self.next[row_start + i] = Cell { ch, fg, attr };
        }
    }

    fn clear_next(&mut self) {
        self.next.fill(Cell::default());
        self.row_dirty.fill(false);
    }

    pub fn compose(&mut self, app: &App) {
        self.clear_next();

        match app.screen {
            Screen::Menu => self.compose_menu(app),
            Screen::Typing => self.compose_typing(app),
            Screen::Results => self.compose_results(app),
            Screen::History => self.compose_history(app),
        }
    }

    fn compose_menu(&mut self, app: &App) {
        let accent = Theme::accent();

        let logo: &[&str] = &[
            "████████╗██╗   ██╗██████╗ ██╗ ██████╗ █████╗ ██╗     ",
            "╚══██╔══╝╚██╗ ██╔╝██╔══██╗██║██╔════╝██╔══██╗██║     ",
            "   ██║    ╚████╔╝ ██████╔╝██║██║     ███████║██║     ",
            "   ██║     ╚██╔╝  ██╔═══╝ ██║██║     ██╔══██║██║     ",
            "   ██║      ██║   ██║     ██║╚██████╗██║  ██║███████╗",
            "   ╚═╝      ╚═╝   ╚═╝     ╚═╝ ╚═════╝╚═╝  ╚═╝╚══════╝",
        ];

        let logo_height = logo.len() as u16;
        let menu_height = MENU_ITEMS.len() as u16;
        let total_height = logo_height + 2 + menu_height;
        let top_row = self.rows.saturating_sub(total_height) / 2;

        for (i, line) in logo.iter().enumerate() {
            let row = top_row + i as u16;
            let col = self.cols.saturating_sub(line.chars().count() as u16) / 2;
            self.put_str(col, row, line, accent, CellAttr::None);
        }

        // Build labels inline, find max width, render — reuse fmt_buf
        let start_row = top_row + logo_height + 2;
        let mut max_width: usize = 0;

        // First pass: compute max width
        for item in MENU_ITEMS.iter() {
            // "● " or "  " is 2 display chars + label len
            let label_len = item.label(app).chars().count() + 2;
            if label_len > max_width {
                max_width = label_len;
            }
        }
        let block_col = self.cols.saturating_sub(max_width as u16) / 2;

        // Second pass: render
        for (i, item) in MENU_ITEMS.iter().enumerate() {
            let label = item.label(app);
            let selected = i == app.menu_cursor;

            self.fmt_buf.clear();
            if selected {
                self.fmt_buf.push_str("● ");
            } else {
                self.fmt_buf.push_str("  ");
            }
            self.fmt_buf.push_str(&label);

            let fg = if selected { Color::White } else { Color::DarkGrey };
            let row = start_row + i as u16;
            self.put_str(block_col, row, &self.fmt_buf.clone(), fg, CellAttr::None);
        }

        let selected_item = MENU_ITEMS[app.menu_cursor];
        if matches!(selected_item, MenuItem::Mode) {
            let hint = "enter to cycle";
            let hint_row = start_row + MENU_ITEMS.len() as u16 + 2;
            let hint_col = self.cols.saturating_sub(hint.len() as u16) / 2;
            self.put_str(hint_col, hint_row, hint, Color::DarkGrey, CellAttr::None);
        }
    }

    fn compose_typing(&mut self, app: &App) {
        let layout = &app.layout;
        // Use pre-cached passage_chars — zero allocation.
        let chars = &app.passage_chars;

        for (i, &ch) in chars.iter().enumerate() {
            let GlyphPos { col, row } = layout.positions[i];

            let (fg, attr) = if i < app.cursor {
                if app.typed[i] {
                    (Theme::correct(), CellAttr::None)
                } else {
                    (Theme::incorrect(), CellAttr::None)
                }
            } else if i == app.cursor {
                (Theme::cursor(), CellAttr::Underline)
            } else {
                (Theme::upcoming(), CellAttr::None)
            };

            self.put(col, row, ch, fg, attr);
        }

        if let Some(started) = app.started_at {
            let elapsed = started.elapsed().as_secs_f64();
            let wpm = app.wpm();
            let acc = app.accuracy();

            self.fmt_buf.clear();
            if let Some(limit) = app.mode.time_limit() {
                let remaining = (limit - elapsed).max(0.0);
                use std::fmt::Write;
                let _ = write!(
                    self.fmt_buf,
                    " WPM: {:.0}  |  Accuracy: {:.0}%  |  Time: {:.0}s ",
                    wpm, acc, remaining
                );
            } else {
                use std::fmt::Write;
                let _ = write!(
                    self.fmt_buf,
                    " WPM: {:.0}  |  Accuracy: {:.0}%  |  Time: {:.1}s ",
                    wpm, acc, elapsed
                );
            }

            let stats_row = self.rows.saturating_sub(2);
            let stats_col = self.cols.saturating_sub(self.fmt_buf.len() as u16) / 2;
            let s = self.fmt_buf.clone();
            self.put_str(stats_col, stats_row, &s, Theme::accent(), CellAttr::None);
        }

        let help = " Esc to menu  |  Backspace to correct ";
        let help_row = self.rows.saturating_sub(1);
        let help_col = self.cols.saturating_sub(help.len() as u16) / 2;
        self.put_str(help_col, help_row, help, Color::DarkGrey, CellAttr::None);
    }

    fn compose_results(&mut self, app: &App) {
        let wpm = app.wpm();
        let acc = app.accuracy();
        let elapsed = app.elapsed();

        // Write directly using fmt_buf to avoid per-line String allocations.
        let num_lines: u16 = 6;
        let start_row = self.rows.saturating_sub(num_lines) / 2;

        // Line 0: wpm
        self.fmt_buf.clear();
        { use std::fmt::Write; let _ = write!(self.fmt_buf, "wpm - {:.0}", wpm); }
        let s = self.fmt_buf.clone();
        let col = self.cols.saturating_sub(s.len() as u16) / 2;
        self.put_str(col, start_row, &s, Theme::correct(), CellAttr::None);

        // Line 1: accuracy
        self.fmt_buf.clear();
        { use std::fmt::Write; let _ = write!(self.fmt_buf, "accuracy - {:.0}%", acc); }
        let s = self.fmt_buf.clone();
        let col = self.cols.saturating_sub(s.len() as u16) / 2;
        self.put_str(col, start_row + 1, &s, Color::Cyan, CellAttr::None);

        // Line 2: time
        self.fmt_buf.clear();
        { use std::fmt::Write; let _ = write!(self.fmt_buf, "time - {:.1}s", elapsed); }
        let s = self.fmt_buf.clone();
        let col = self.cols.saturating_sub(s.len() as u16) / 2;
        self.put_str(col, start_row + 2, &s, Color::Magenta, CellAttr::None);

        // Line 3: correct
        self.fmt_buf.clear();
        { use std::fmt::Write; let _ = write!(self.fmt_buf, "correct - {} / {}", app.correct_count, app.passage.len()); }
        let s = self.fmt_buf.clone();
        let col = self.cols.saturating_sub(s.len() as u16) / 2;
        self.put_str(col, start_row + 3, &s, Color::White, CellAttr::None);

        // Line 5: help
        let help = "r restart  \u{00b7}  m menu  \u{00b7}  q quit";
        let col = self.cols.saturating_sub(help.chars().count() as u16) / 2;
        self.put_str(col, start_row + 5, help, Color::DarkGrey, CellAttr::None);
    }

    fn compose_history(&mut self, app: &App) {
        let title = "history";
        let title_row = 1;
        let title_col = self.cols.saturating_sub(title.len() as u16) / 2;
        self.put_str(title_col, title_row, title, Theme::accent(), CellAttr::None);

        if app.history.records.is_empty() {
            let msg = "no results yet";
            let row = self.rows / 2;
            let col = self.cols.saturating_sub(msg.len() as u16) / 2;
            self.put_str(col, row, msg, Color::DarkGrey, CellAttr::None);
        } else {
            // Header — constant, no allocation needed
            let header = "date               mode          wpm      acc    time";
            let header_row = 3;
            let table_col = self.cols.saturating_sub(header.len() as u16) / 2;
            self.put_str(table_col, header_row, header, Color::DarkGrey, CellAttr::None);

            // Separator — write '─' chars directly instead of allocating a String
            let sep_row = header_row + 1;
            if sep_row < self.rows {
                self.row_dirty[sep_row as usize] = true;
                let row_start = self.idx(table_col, sep_row);
                let max_c = self.cols as usize;
                for i in 0..header.len() {
                    let c = table_col as usize + i;
                    if c >= max_c { break; }
                    self.next[row_start + i] = Cell { ch: '─', fg: Color::DarkGrey, attr: CellAttr::None };
                }
            }

            // Iterate records in reverse without collecting into a Vec
            let available_rows = (self.rows.saturating_sub(7)) as usize;
            let total = app.history.records.len();
            let scroll = app.history_scroll.min(total.saturating_sub(available_rows));
            let end = total.saturating_sub(scroll);
            let start = end.saturating_sub(available_rows);

            for (i, rec) in app.history.records[start..end].iter().rev().enumerate() {
                let row = header_row + 2 + i as u16;
                if row >= self.rows.saturating_sub(2) { break; }

                self.fmt_buf.clear();
                {
                    use std::fmt::Write;
                    let _ = write!(
                        self.fmt_buf,
                        "{:<18} {:>12} {:>5.0} {:>7.0}% {:>5.1}s",
                        rec.timestamp, rec.mode, rec.wpm, rec.accuracy, rec.elapsed_secs
                    );
                }
                let s = self.fmt_buf.clone();
                self.put_str(table_col, row, &s, Color::White, CellAttr::None);
            }

            if total > available_rows {
                self.fmt_buf.clear();
                {
                    use std::fmt::Write;
                    let _ = write!(self.fmt_buf, "{}/{}", scroll + 1, total.saturating_sub(available_rows) + 1);
                }
                let s = self.fmt_buf.clone();
                let ind_row = self.rows.saturating_sub(2);
                let ind_col = self.cols.saturating_sub(s.len() as u16) / 2;
                self.put_str(ind_col, ind_row, &s, Color::DarkGrey, CellAttr::None);
            }
        }

        let help = "\u{2191}\u{2193} scroll  \u{00b7}  Esc back";
        let help_row = self.rows.saturating_sub(1);
        let help_col = self.cols.saturating_sub(help.chars().count() as u16) / 2;
        self.put_str(help_col, help_row, help, Color::DarkGrey, CellAttr::None);
    }

    /// Diff-flush: only emit terminal commands for changed cells.
    /// Uses row-level dirty flags to skip entire unchanged rows.
    pub fn flush(&mut self) -> io::Result<()> {
        let mut out = BufWriter::new(self.stdout.lock());

        out.queue(crossterm::terminal::BeginSynchronizedUpdate)?;

        if self.force_full {
            out.queue(Clear(ClearType::All))?;
        }

        let mut last_fg = Color::Reset;
        let mut last_attr = CellAttr::None;
        let cols = self.cols;

        for row in 0..self.rows {
            // Skip rows that weren't touched during compose AND aren't force-full
            if !self.force_full && !self.row_dirty[row as usize] {
                // Also need to check if prev had content that should now be cleared.
                // Since we cleared next to default, if prev row was also default, skip.
                // For simplicity on non-force frames, check if prev row is all default too.
                let row_base = self.idx(0, row);
                let row_slice_prev = &self.prev[row_base..row_base + cols as usize];
                let row_slice_next = &self.next[row_base..row_base + cols as usize];
                if row_slice_prev == row_slice_next {
                    continue;
                }
            }

            let row_base = self.idx(0, row);
            for col in 0..cols {
                let i = row_base + col as usize;
                let next = self.next[i];

                if !self.force_full && self.prev[i] == next {
                    continue;
                }

                out.queue(MoveTo(col, row))?;

                if next.fg != last_fg {
                    if next.fg == Color::Reset {
                        out.queue(ResetColor)?;
                    } else {
                        out.queue(SetForegroundColor(next.fg))?;
                    }
                    last_fg = next.fg;
                }

                match (last_attr, next.attr) {
                    (CellAttr::Underline, CellAttr::Underline) => {}
                    (_, CellAttr::Underline) => {
                        out.queue(SetAttribute(Attribute::Underlined))?;
                    }
                    (CellAttr::Underline, _) => {
                        out.queue(SetAttribute(Attribute::NoUnderline))?;
                    }
                    (CellAttr::Bold, CellAttr::Bold) => {}
                    (_, CellAttr::Bold) => {
                        out.queue(SetAttribute(Attribute::Bold))?;
                    }
                    (CellAttr::Bold, _) => {
                        out.queue(SetAttribute(Attribute::NormalIntensity))?;
                    }
                    _ => {}
                }
                last_attr = next.attr;

                out.queue(Print(next.ch))?;
            }
        }

        out.queue(ResetColor)?;
        out.queue(SetAttribute(Attribute::Reset))?;
        out.queue(crossterm::terminal::EndSynchronizedUpdate)?;
        out.flush()?;

        std::mem::swap(&mut self.prev, &mut self.next);
        self.force_full = false;

        Ok(())
    }
}
