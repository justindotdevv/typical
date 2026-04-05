use std::time::Instant;

use crate::history::{History, Record};
use crate::layout::Layout;
use crate::passage;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Menu,
    Typing,
    Results,
    History,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum MenuItem {
    Start,
    Mode,
    History,
    Quit,
}

pub const MENU_ITEMS: &[MenuItem] = &[
    MenuItem::Start,
    MenuItem::Mode,
    MenuItem::History,
    MenuItem::Quit,
];

impl MenuItem {
    pub fn label(self, app: &App) -> String {
        match self {
            MenuItem::Start => "start".to_string(),
            MenuItem::Mode => format!("mode - {}", app.mode.label()),
            MenuItem::History => "history".to_string(),
            MenuItem::Quit => "quit".to_string(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Passage,
    Timed10,
    Timed30,
    Timed60,
    NoPunctuation,
    Code,
}

const MODES: &[Mode] = &[
    Mode::Passage,
    Mode::Timed10,
    Mode::Timed30,
    Mode::Timed60,
    Mode::NoPunctuation,
    Mode::Code,
];

impl Mode {
    pub fn label(self) -> &'static str {
        match self {
            Mode::Passage => "passage",
            Mode::Timed10 => "timed 10s",
            Mode::Timed30 => "timed 30s",
            Mode::Timed60 => "timed 60s",
            Mode::NoPunctuation => "no punctuation",
            Mode::Code => "code",
        }
    }

    pub fn time_limit(self) -> Option<f64> {
        match self {
            Mode::Timed10 => Some(10.0),
            Mode::Timed30 => Some(30.0),
            Mode::Timed60 => Some(60.0),
            _ => None,
        }
    }
}

pub struct Theme;

impl Theme {
    pub fn correct() -> crossterm::style::Color { crossterm::style::Color::Green }
    pub fn incorrect() -> crossterm::style::Color { crossterm::style::Color::Red }
    pub fn cursor() -> crossterm::style::Color { crossterm::style::Color::White }
    pub fn upcoming() -> crossterm::style::Color { crossterm::style::Color::DarkGrey }
    pub fn accent() -> crossterm::style::Color { crossterm::style::Color::DarkYellow }
}

pub struct App {
    pub screen: Screen,
    pub passage: &'static str,
    passage_index: usize,
    pub passage_chars: Vec<char>,

    pub typed: Vec<bool>,
    pub cursor: usize,
    pub correct_count: usize,
    pub incorrect_count: usize,

    pub started_at: Option<Instant>,
    pub finished_at: Option<Instant>,

    pub layout: Layout,
    pub should_quit: bool,

    pub menu_cursor: usize,
    pub mode: Mode,

    pub history: History,
    pub history_scroll: usize,
}

impl App {
    pub fn new(cols: u16, rows: u16) -> Self {
        let index = rand_index();
        let passage = passage::get_passage(index);
        let layout = Layout::compute(passage, cols, rows);
        let passage_chars = passage.chars().collect();

        Self {
            screen: Screen::Menu,
            passage,
            passage_index: index,
            passage_chars,
            typed: Vec::new(),
            cursor: 0,
            correct_count: 0,
            incorrect_count: 0,
            started_at: None,
            finished_at: None,
            layout,
            should_quit: false,
            menu_cursor: 0,
            mode: Mode::Passage,
            history: History::load(),
            history_scroll: 0,
        }
    }

    pub fn handle_resize(&mut self, cols: u16, rows: u16) {
        self.layout = Layout::compute(self.passage, cols, rows);
    }

    // -- Menu actions --

    pub fn menu_up(&mut self) {
        if self.menu_cursor > 0 {
            self.menu_cursor -= 1;
        } else {
            self.menu_cursor = MENU_ITEMS.len() - 1;
        }
    }

    pub fn menu_down(&mut self) {
        if self.menu_cursor < MENU_ITEMS.len() - 1 {
            self.menu_cursor += 1;
        } else {
            self.menu_cursor = 0;
        }
    }

    pub fn menu_select(&mut self) {
        match MENU_ITEMS[self.menu_cursor] {
            MenuItem::Start => {
                self.start_game();
            }
            MenuItem::Mode => {
                self.cycle_mode();
            }
            MenuItem::History => {
                self.history_scroll = 0;
                self.screen = Screen::History;
            }
            MenuItem::Quit => {
                self.should_quit = true;
            }
        }
    }

    fn cycle_mode(&mut self) {
        let idx = MODES.iter().position(|m| *m == self.mode).unwrap_or(0);
        self.mode = MODES[(idx + 1) % MODES.len()];
    }

    fn start_game(&mut self) {
        let (cols, rows) = (self.layout.valid_for_cols, self.layout.valid_for_rows);
        self.passage_index = rand_index();
        self.passage = match self.mode {
            Mode::NoPunctuation => passage::get_no_punctuation(self.passage_index),
            Mode::Code => passage::get_code(self.passage_index),
            _ => passage::get_passage(self.passage_index),
        };
        self.passage_chars = self.passage.chars().collect();
        self.typed.clear();
        self.cursor = 0;
        self.correct_count = 0;
        self.incorrect_count = 0;
        self.started_at = None;
        self.finished_at = None;
        self.screen = Screen::Typing;
        self.layout = Layout::compute(self.passage, cols, rows);
    }

    fn finish_game(&mut self) {
        self.finished_at = Some(Instant::now());
        self.screen = Screen::Results;

        let record = Record::new(
            self.mode.label(),
            self.wpm(),
            self.accuracy(),
            self.elapsed(),
            self.correct_count,
            self.passage.len(),
        );
        self.history.push(record);
    }

    // -- Typing actions --

    pub fn type_char(&mut self, c: char) {
        if self.screen != Screen::Typing || self.cursor >= self.passage_chars.len() {
            return;
        }

        if self.started_at.is_none() {
            self.started_at = Some(Instant::now());
        }

        let expected = self.passage_chars[self.cursor];
        let correct = c == expected;

        self.typed.push(correct);
        if correct {
            self.correct_count += 1;
        } else {
            self.incorrect_count += 1;
        }
        self.cursor += 1;

        if self.cursor >= self.passage_chars.len() {
            self.finish_game();
        }
    }

    pub fn backspace(&mut self) {
        if self.screen != Screen::Typing || self.cursor == 0 {
            return;
        }

        self.cursor -= 1;
        let was_correct = self.typed.pop().unwrap_or(false);
        if was_correct {
            self.correct_count = self.correct_count.saturating_sub(1);
        } else {
            self.incorrect_count = self.incorrect_count.saturating_sub(1);
        }
    }

    pub fn check_time_limit(&mut self) {
        if let Some(limit) = self.mode.time_limit() {
            if let Some(started) = self.started_at {
                if started.elapsed().as_secs_f64() >= limit && self.finished_at.is_none() {
                    self.finish_game();
                }
            }
        }
    }

    // -- History navigation --

    pub fn history_up(&mut self) {
        self.history_scroll = self.history_scroll.saturating_sub(1);
    }

    pub fn history_down(&mut self) {
        let max = self.history.records.len().saturating_sub(1);
        if self.history_scroll < max {
            self.history_scroll += 1;
        }
    }

    pub fn restart(&mut self) {
        self.start_game();
    }

    pub fn back_to_menu(&mut self) {
        self.screen = Screen::Menu;
    }

    pub fn wpm(&self) -> f64 {
        let elapsed = match self.started_at {
            Some(start) => {
                let end = self.finished_at.unwrap_or_else(Instant::now);
                end.duration_since(start).as_secs_f64()
            }
            None => return 0.0,
        };

        if elapsed < 0.1 {
            return 0.0;
        }

        let words = self.correct_count as f64 / 5.0;
        let minutes = elapsed / 60.0;
        words / minutes
    }

    pub fn accuracy(&self) -> f64 {
        let total = self.correct_count + self.incorrect_count;
        if total == 0 {
            return 100.0;
        }
        (self.correct_count as f64 / total as f64) * 100.0
    }

    pub fn elapsed(&self) -> f64 {
        self.started_at
            .map(|s| {
                let end = self.finished_at.unwrap_or_else(Instant::now);
                end.duration_since(s).as_secs_f64()
            })
            .unwrap_or(0.0)
    }
}

fn rand_index() -> usize {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .subsec_nanos();
    nanos as usize % passage::PASSAGES.len()
}
