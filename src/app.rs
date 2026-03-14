use crate::poem::{self, Poem};
use crossterm::event::{KeyCode, KeyEvent};
use std::collections::HashSet;
use std::time::Instant;

pub const CATEGORIES: &[&str] = &[
    "五言绝句",
    "七言绝句",
    "五言律诗",
    "七言律诗",
    "五言古诗",
    "七言古诗",
    "乐府",
];

pub enum Screen {
    Menu(MenuState),
    Typing(TypingState),
    Results(ResultsState),
    _Placeholder,
}

pub struct App {
    pub poems: Vec<Poem>,
    pub history: HashSet<String>,
    pub screen: Screen,
}

pub struct MenuState {
    pub selected: usize,
    pub scroll: usize,
    /// (display_text, poem_index; usize::MAX = category header)
    pub flat_list: Vec<(String, usize)>,
}

/// Typing state — treats the entire poem as a flat stream of pinyin letters.
/// Position = (cursor_line, cursor_char, cursor_letter).
/// typed_letters[li][ci][letter] = Some(what user typed) or None (not yet reached).
pub struct TypingState {
    pub poem: Poem,
    pub pinyin: Vec<Vec<String>>,      // [line][char] = pinyin syllable (ASCII)
    pub cursor_line: usize,
    pub cursor_char: usize,
    pub cursor_letter: usize,          // index within current syllable
    pub typed_letters: Vec<Vec<Vec<Option<char>>>>,  // [line][char][letter]
    pub start_time: Instant,
    pub speed_samples: Vec<u64>,
    pub last_sample_time: Instant,
    pub total_errors: usize,
    pub completed: bool,
}

pub struct ResultsState {
    pub title: String,
    pub author: String,
    pub category: String,
    pub char_count: usize,
    pub error_count: usize,
    pub duration_secs: f64,
    pub cpm: f64,
    pub speed_samples: Vec<u64>,
}

// ─── App ─────────────────────────────────────────────────────────────────────

impl App {
    pub fn new() -> Self {
        let poems = poem::load_poems();
        let history = poem::load_history();
        let menu = MenuState::new(&poems, &history);
        App { poems, history, screen: Screen::Menu(menu) }
    }

    pub fn handle_key(&mut self, key: KeyEvent) -> bool {
        let old = std::mem::replace(&mut self.screen, Screen::_Placeholder);
        let (new_screen, quit) = match old {
            Screen::Menu(s) => self.process_menu(s, key),
            Screen::Typing(s) => self.process_typing(s, key),
            Screen::Results(s) => self.process_results(s, key),
            Screen::_Placeholder => (Screen::_Placeholder, false),
        };
        self.screen = new_screen;
        quit
    }

    fn process_menu(&mut self, mut state: MenuState, key: KeyEvent) -> (Screen, bool) {
        match key.code {
            KeyCode::Char('q') | KeyCode::Esc => return (Screen::Menu(state), true),
            KeyCode::Up | KeyCode::Char('k') => {
                let mut idx = state.selected;
                loop {
                    if idx == 0 { break; }
                    idx -= 1;
                    if state.flat_list[idx].1 != usize::MAX {
                        state.selected = idx;
                        break;
                    }
                }
            }
            KeyCode::Down | KeyCode::Char('j') => {
                let mut idx = state.selected;
                loop {
                    if idx + 1 >= state.flat_list.len() { break; }
                    idx += 1;
                    if state.flat_list[idx].1 != usize::MAX {
                        state.selected = idx;
                        break;
                    }
                }
            }
            KeyCode::Enter | KeyCode::Char(' ') => {
                let poem_idx = state.flat_list[state.selected].1;
                if poem_idx != usize::MAX {
                    let poem = self.poems[poem_idx].clone();
                    return (Screen::Typing(TypingState::new(poem)), false);
                }
            }
            _ => {}
        }
        (Screen::Menu(state), false)
    }

    fn process_typing(&mut self, mut state: TypingState, key: KeyEvent) -> (Screen, bool) {
        if !state.completed {
            match key.code {
                KeyCode::Esc => {
                    let menu = MenuState::new(&self.poems, &self.history);
                    return (Screen::Menu(menu), false);
                }
                KeyCode::Backspace => {
                    state.go_back();
                }
                KeyCode::Char(c) if c.is_ascii_alphabetic() => {
                    let c = c.to_ascii_lowercase();
                    // expected letter at cursor
                    let exp = state.pinyin[state.cursor_line][state.cursor_char]
                        .chars()
                        .nth(state.cursor_letter)
                        .unwrap_or(c);
                    state.typed_letters[state.cursor_line][state.cursor_char]
                        [state.cursor_letter] = Some(c);
                    if c != exp {
                        state.total_errors += 1;
                    }
                    state.advance_cursor();
                }
                _ => {}
            }
        }

        if state.completed {
            let results = ResultsState::from_typing(&state);
            self.history.insert(state.poem.id());
            poem::save_history(&self.history);
            return (Screen::Results(results), false);
        }

        (Screen::Typing(state), false)
    }

    fn process_results(&mut self, state: ResultsState, key: KeyEvent) -> (Screen, bool) {
        match key.code {
            KeyCode::Char('q') | KeyCode::Esc | KeyCode::Enter => {
                let menu = MenuState::new(&self.poems, &self.history);
                (Screen::Menu(menu), false)
            }
            _ => (Screen::Results(state), false),
        }
    }

    pub fn tick(&mut self) {
        if let Screen::Typing(ref mut state) = self.screen {
            if state.last_sample_time.elapsed().as_secs() >= 1 {
                let elapsed = state.start_time.elapsed().as_secs_f64();
                if elapsed > 0.0 {
                    let cpm = (state.count_completed_chars() as f64 / elapsed * 60.0) as u64;
                    state.speed_samples.push(cpm);
                }
                state.last_sample_time = Instant::now();
            }
        }
    }
}

// ─── MenuState ───────────────────────────────────────────────────────────────

impl MenuState {
    pub fn new(poems: &[Poem], history: &HashSet<String>) -> Self {
        let mut flat_list: Vec<(String, usize)> = Vec::new();
        for cat in CATEGORIES {
            let cat_poems: Vec<_> = poems
                .iter()
                .enumerate()
                .filter(|(_, p)| p.category == *cat)
                .collect();
            if !cat_poems.is_empty() {
                flat_list.push((cat.to_string(), usize::MAX));
                for (idx, p) in cat_poems {
                    let done = history.contains(&p.id());
                    let marker = if done { "  ✓" } else { "" };
                    flat_list.push((format!("  {} · {}{}", p.title, p.author, marker), idx));
                }
            }
        }
        let selected = flat_list
            .iter()
            .position(|(_, i)| *i != usize::MAX)
            .unwrap_or(0);
        MenuState { selected, scroll: 0, flat_list }
    }
}

// ─── TypingState ─────────────────────────────────────────────────────────────

impl TypingState {
    pub fn new(poem: Poem) -> Self {
        let pinyin = poem.all_pinyin();
        let typed_letters = pinyin
            .iter()
            .map(|line_py| line_py.iter().map(|py| vec![None; py.len()]).collect())
            .collect();
        TypingState {
            poem,
            pinyin,
            cursor_line: 0,
            cursor_char: 0,
            cursor_letter: 0,
            typed_letters,
            start_time: Instant::now(),
            speed_samples: Vec::new(),
            last_sample_time: Instant::now(),
            total_errors: 0,
            completed: false,
        }
    }

    /// Move cursor forward one letter. Crosses syllable and line boundaries automatically.
    pub fn advance_cursor(&mut self) {
        let syl_len = self.pinyin[self.cursor_line][self.cursor_char].len();
        if self.cursor_letter + 1 < syl_len {
            self.cursor_letter += 1;
        } else {
            let line_chars = self.poem.lines[self.cursor_line].chars().count();
            if self.cursor_char + 1 < line_chars {
                self.cursor_char += 1;
                self.cursor_letter = 0;
            } else if self.cursor_line + 1 < self.poem.lines.len() {
                self.cursor_line += 1;
                self.cursor_char = 0;
                self.cursor_letter = 0;
            } else {
                self.completed = true;
            }
        }
    }

    /// Move cursor back one letter, clearing the typed value at the vacated position.
    pub fn go_back(&mut self) {
        let (pl, pc, plet) = if self.cursor_letter > 0 {
            (self.cursor_line, self.cursor_char, self.cursor_letter - 1)
        } else if self.cursor_char > 0 {
            let pc = self.cursor_char - 1;
            let plet = self.pinyin[self.cursor_line][pc].len().saturating_sub(1);
            (self.cursor_line, pc, plet)
        } else if self.cursor_line > 0 {
            let pl = self.cursor_line - 1;
            let pc = self.poem.lines[pl].chars().count().saturating_sub(1);
            let plet = self.pinyin[pl][pc].len().saturating_sub(1);
            (pl, pc, plet)
        } else {
            return; // already at the very first letter
        };

        // Undo error count if this position was wrong
        if let Some(typed_ch) = self.typed_letters[pl][pc][plet] {
            let exp = self.pinyin[pl][pc].chars().nth(plet).unwrap_or(typed_ch);
            if typed_ch != exp {
                self.total_errors = self.total_errors.saturating_sub(1);
            }
        }
        self.typed_letters[pl][pc][plet] = None;
        self.cursor_line = pl;
        self.cursor_char = pc;
        self.cursor_letter = plet;
    }

    /// Number of Chinese characters fully completed (all letters typed).
    pub fn count_completed_chars(&self) -> usize {
        let mut n = 0;
        for li in 0..self.cursor_line {
            n += self.poem.lines[li].chars().count();
        }
        n += self.cursor_char;
        n
    }

    /// Total pinyin letters typed so far (flat cursor position).
    pub fn count_typed_letters(&self) -> usize {
        let mut n = 0;
        for li in 0..self.cursor_line {
            for ci in 0..self.poem.lines[li].chars().count() {
                n += self.pinyin[li][ci].len();
            }
        }
        for ci in 0..self.cursor_char {
            n += self.pinyin[self.cursor_line][ci].len();
        }
        n += self.cursor_letter;
        n
    }

    pub fn elapsed_secs(&self) -> f64 {
        self.start_time.elapsed().as_secs_f64()
    }

    pub fn current_cpm(&self) -> f64 {
        let e = self.elapsed_secs();
        if e > 0.5 { self.count_completed_chars() as f64 / e * 60.0 } else { 0.0 }
    }

    pub fn progress(&self) -> (usize, usize) {
        (self.count_completed_chars(), self.poem.char_count())
    }

    pub fn accuracy(&self) -> f64 {
        let total = self.count_typed_letters();
        if total == 0 { return 100.0; }
        let correct = total.saturating_sub(self.total_errors);
        correct as f64 / total as f64 * 100.0
    }

    pub fn format_elapsed(&self) -> String {
        let s = self.elapsed_secs() as u64;
        format!("{:02}:{:02}", s / 60, s % 60)
    }
}

// ─── ResultsState ────────────────────────────────────────────────────────────

impl ResultsState {
    pub fn from_typing(state: &TypingState) -> Self {
        let duration = state.elapsed_secs();
        let char_count = state.poem.char_count();
        let cpm = if duration > 0.0 { char_count as f64 / duration * 60.0 } else { 0.0 };
        ResultsState {
            title: state.poem.title.clone(),
            author: state.poem.author.clone(),
            category: state.poem.category.clone(),
            char_count,
            error_count: state.total_errors,
            duration_secs: duration,
            cpm,
            speed_samples: state.speed_samples.clone(),
        }
    }

    pub fn accuracy(&self) -> f64 {
        if self.char_count == 0 { return 100.0; }
        let correct = self.char_count.saturating_sub(self.error_count);
        correct as f64 / self.char_count as f64 * 100.0
    }

    pub fn format_duration(&self) -> String {
        let s = self.duration_secs as u64;
        format!("{:02}:{:02}", s / 60, s % 60)
    }
}
