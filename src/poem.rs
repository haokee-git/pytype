use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Poem {
    pub title: String,
    pub author: String,
    pub category: String,
    pub lines: Vec<String>,
}

impl Poem {
    pub fn id(&self) -> String {
        format!("{}-{}", self.title, self.author)
    }

    pub fn char_count(&self) -> usize {
        self.lines.iter().map(|l| l.chars().count()).sum()
    }

    pub fn char_to_pinyin(c: char) -> String {
        use pinyin::ToPinyin;
        let s = c.to_string();
        for py in s.as_str().to_pinyin() {
            if let Some(p) = py {
                return p.plain().to_string().replace('ü', "v");
            }
        }
        // fallback for characters not in pinyin database
        s
    }

    pub fn all_pinyin(&self) -> Vec<Vec<String>> {
        self.lines
            .iter()
            .map(|line| line.chars().map(Self::char_to_pinyin).collect())
            .collect()
    }
}

pub fn load_poems() -> Vec<Poem> {
    let data = include_str!("../resources/poems.json");
    serde_json::from_str(data).unwrap_or_else(|e| {
        eprintln!("Error loading poems: {e}");
        vec![]
    })
}

fn history_path() -> PathBuf {
    let mut p = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("."));
    p.pop();
    p.push("history.json");
    p
}

pub fn load_history() -> HashSet<String> {
    let path = history_path();
    if path.exists() {
        let data = std::fs::read_to_string(&path).unwrap_or_default();
        serde_json::from_str(&data).unwrap_or_default()
    } else {
        HashSet::new()
    }
}

pub fn save_history(history: &HashSet<String>) {
    let path = history_path();
    if let Ok(data) = serde_json::to_string(history) {
        let _ = std::fs::write(path, data);
    }
}
