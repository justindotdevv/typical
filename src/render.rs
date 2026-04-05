use std::io::{self, BufWriter, Write};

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
    cols: u16,
    rows: u16,
    force_full: bool,
}

impl Renderer {
    pub fn new(cols: u16, rows: u16) -> Self {
        let size = (cols as usize) * (rows as usize);
        Self {
            prev: vec![Cell::default(); size],
            next: vec![Cell::default(); size],
            cols,
            rows,
            force_full: true,
        }
    }

    pub fn resize(&mut self, cols: u16, rows: u16) {
        let size = (cols as usize) * (rows as usize);
        self.prev = vec![Cell::default(); size];
        self.next = vec![Cell::default(); size];
        self.cols = cols;
        self.rows = rows;
        self.force_full = true;
    }

    fn idx(&self, col: u16, row: u16) -> usize {
        (row as usize) * (self.cols as usize) + (col as usize)
    }

    fn put(&mut self, col: u16, row: u16, ch: char, fg: Color, attr: CellAttr) {
        if col < self.cols && row < self.rows {
            let i = self.idx(col, row);
            self.next[i] = Cell { ch, fg, attr };
        }
    }

    fn put_str(&mut self, col: u16, row: u16, s: &str, fg: Color, attr: CellAttr) {
        for (i, ch) in s.chars().enumerate() {
            self.put(col + i as u16, row, ch, fg, attr);
        }
    }

    fn clear_next(&mut self) {
        self.next.fill(Cell::default());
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

        // ASCII art logo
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
        let total_height = logo_height + 2 + menu_height; // 2 = gap between logo and menu
        let top_row = self.rows.saturating_sub(total_height) / 2;

        for (i, line) in logo.iter().enumerate() {
            let row = top_row + i as u16;
            let col = self.cols.saturating_sub(line.chars().count() as u16) / 2;
            self.put_str(col, row, line, accent, CellAttr::None);
        }

        // Menu items — left-aligned within a centered block
        let start_row = top_row + logo_height + 2;

        // Build display strings and find the widest one
        let items: Vec<(String, Color)> = MENU_ITEMS
            .iter()
            .enumerate()
            .map(|(i, item)| {
                let label = item.label(app);
                let selected = i == app.menu_cursor;
                let display = if selected {
                    format!("● {}", label)
                } else {
                    format!("  {}", label)
                };
                let fg = if selected { Color::White } else { Color::DarkGrey };
                (display, fg)
            })
            .collect();

        let max_width = items.iter().map(|(s, _)| s.chars().count()).max().unwrap_or(0) as u16;
        let block_col = self.cols.saturating_sub(max_width) / 2;

        for (i, (display, fg)) in items.iter().enumerate() {
            let row = start_row + i as u16;
            self.put_str(block_col, row, display, *fg, CellAttr::None);
        }

        // Hint for toggleable items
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
        let chars: Vec<char> = app.passage.chars().collect();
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

        // Stats line
        if let Some(started) = app.started_at {
            let elapsed = started.elapsed().as_secs_f64();
            let wpm = app.wpm();
            let acc = app.accuracy();

            let stats = if let Some(limit) = app.mode.time_limit() {
                let remaining = (limit - elapsed).max(0.0);
                format!(
                    " WPM: {:.0}  |  Accuracy: {:.0}%  |  Time: {:.0}s ",
                    wpm, acc, remaining
                )
            } else {
                format!(
                    " WPM: {:.0}  |  Accuracy: {:.0}%  |  Time: {:.1}s ",
                    wpm, acc, elapsed
                )
            };

            let stats_row = self.rows.saturating_sub(2);
            let stats_col = self.cols.saturating_sub(stats.len() as u16) / 2;
            self.put_str(stats_col, stats_row, &stats, Theme::accent(), CellAttr::None);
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

        let lines: Vec<(String, Color)> = vec![
            (format!("wpm - {:.0}", wpm), Theme::correct()),
            (format!("accuracy - {:.0}%", acc), Color::Cyan),
            (format!("time - {:.1}s", elapsed), Color::Magenta),
            (format!("correct - {} / {}", app.correct_count, app.passage.len()), Color::White),
            (String::new(), Color::Reset),
            ("r restart  ·  m menu  ·  q quit".to_string(), Color::DarkGrey),
        ];

        let start_row = self.rows.saturating_sub(lines.len() as u16) / 2;

        for (i, (line, fg)) in lines.iter().enumerate() {
            if line.is_empty() {
                continue;
            }
            let row = start_row + i as u16;
            let col = self.cols.saturating_sub(line.chars().count() as u16) / 2;
            self.put_str(col, row, line, *fg, CellAttr::None);
        }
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
            // Table header
            let header = format!(
                "{:<18} {:>12} {:>6} {:>8} {:>7}",
                "date", "mode", "wpm", "acc", "time"
            );
            let header_row = 3;
            let table_col = self.cols.saturating_sub(header.len() as u16) / 2;
            self.put_str(table_col, header_row, &header, Color::DarkGrey, CellAttr::None);

            // Separator
            let sep = "─".repeat(header.len());
            self.put_str(table_col, header_row + 1, &sep, Color::DarkGrey, CellAttr::None);

            // Show records in reverse (newest first), scrollable
            let available_rows = (self.rows.saturating_sub(7)) as usize; // header + footer
            let records: Vec<_> = app.history.records.iter().rev().collect();
            let total = records.len();
            let scroll = app.history_scroll.min(total.saturating_sub(available_rows));

            let visible = &records[scroll..total.min(scroll + available_rows)];

            for (i, rec) in visible.iter().enumerate() {
                let row = header_row + 2 + i as u16;
                let line = format!(
                    "{:<18} {:>12} {:>5.0} {:>7.0}% {:>5.1}s",
                    rec.timestamp, rec.mode, rec.wpm, rec.accuracy, rec.elapsed_secs
                );
                self.put_str(table_col, row, &line, Color::White, CellAttr::None);
            }

            // Scroll indicator
            if total > available_rows {
                let indicator = format!("{}/{}", scroll + 1, total.saturating_sub(available_rows) + 1);
                let ind_row = self.rows.saturating_sub(2);
                let ind_col = self.cols.saturating_sub(indicator.len() as u16) / 2;
                self.put_str(ind_col, ind_row, &indicator, Color::DarkGrey, CellAttr::None);
            }
        }

        let help = "↑↓ scroll  ·  Esc back";
        let help_row = self.rows.saturating_sub(1);
        let help_col = self.cols.saturating_sub(help.len() as u16) / 2;
        self.put_str(help_col, help_row, help, Color::DarkGrey, CellAttr::None);
    }

    pub fn flush(&mut self) -> io::Result<()> {
        let stdout = io::stdout();
        let mut out = BufWriter::new(stdout.lock());

        out.queue(crossterm::terminal::BeginSynchronizedUpdate)?;

        if self.force_full {
            out.queue(Clear(ClearType::All))?;
        }

        let mut last_fg = Color::Reset;
        let mut last_attr = CellAttr::None;

        for row in 0..self.rows {
            for col in 0..self.cols {
                let i = self.idx(col, row);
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
