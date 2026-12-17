//! Fuzzy search over app names, with a bonus for apps opened often.
//! "vsc" finds "Visual Studio Code"; an app you open a lot climbs to the top.

use crate::apps::{data_dir, App};
use nucleo_matcher::pattern::{CaseMatching, Normalization, Pattern};
use nucleo_matcher::{Config, Matcher, Utf32Str};
use std::collections::HashMap;

/// How many times each app was opened (saved in %APPDATA%\Nultron\usage.json).
pub struct Usage(HashMap<String, u32>);

impl Usage {
    pub fn load() -> Self {
        let map = std::fs::read_to_string(data_dir().join("usage.json"))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        Usage(map)
    }

    pub fn record(&mut self, id: &str) {
        *self.0.entry(id.to_string()).or_insert(0) += 1;
        if let Ok(json) = serde_json::to_string(&self.0) {
            let _ = std::fs::write(data_dir().join("usage.json"), json);
        }
    }

    fn count(&self, id: &str) -> u32 {
        self.0.get(id).copied().unwrap_or(0)
    }
}

pub struct Searcher {
    matcher: Matcher,
}

impl Searcher {
    pub fn new() -> Self {
        Searcher { matcher: Matcher::new(Config::DEFAULT) }
    }

    /// Best matches first, at most `limit`. Returns indexes into `apps`.
    pub fn search(&mut self, query: &str, apps: &[App], usage: &Usage, limit: usize) -> Vec<usize> {
        let query = query.trim();
        if query.is_empty() {
            return Vec::new();
        }
        let pattern = Pattern::parse(query, CaseMatching::Ignore, Normalization::Smart);
        let q = query.to_lowercase();
        let mut buf = Vec::new();
        let mut scored: Vec<(u32, usize)> = apps
            .iter()
            .enumerate()
            .filter_map(|(i, app)| {
                let base = pattern.score(Utf32Str::new(&app.name, &mut buf), &mut self.matcher)?;
                let name = app.name.to_lowercase();
                // Extra weight when the name (or one of its words) starts with what was typed.
                let prefix = if name.starts_with(&q) {
                    120
                } else if name.split_whitespace().any(|w| w.starts_with(&q)) {
                    60
                } else {
                    0
                };
                let used = usage.count(&app.id).min(25) * 12;
                Some((base + prefix + used, i))
            })
            .collect();
        scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| apps[a.1].name.len().cmp(&apps[b.1].name.len())));
        scored.into_iter().take(limit).map(|(_, i)| i).collect()
    }
}
