use crate::calc;
use crate::usage::{usage_key, UsageStore};

/// Kind of actionable item displayed in the launcher results list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EntryKind {
    Calc {
        expression: String,
        result: String,
    },
    App {
        exec: String,
        terminal: bool,
        icon: Option<String>,
    },
    Script {
        path: String,
        category: String,
        terminal: bool,
        output: bool,
    },
    Copy {
        text: String,
    },
    Emoji {
        glyph: String,
    },
    Submenu {
        category: String,
    },
    Settings,
}

/// Unified searchable entry in the launcher.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchItem {
    pub title: String,
    pub subtitle: String,
    pub keywords: Vec<String>,
    pub kind: EntryKind,
}

/// Computes a fuzzy match score for `query` against `target`.
///
/// Higher scores indicate better matches (prefix > word boundary > scattered subsequence).
pub fn fuzzy_score(query: &str, target: &str) -> Option<i32> {
    let q: Vec<char> = query.trim().to_lowercase().chars().collect();
    if q.is_empty() {
        return Some(0);
    }
    let t: Vec<char> = target.to_lowercase().chars().collect();
    if t.is_empty() {
        return None;
    }

    let mut qi = 0;
    let mut score = 0i32;
    let mut prev_match: Option<usize> = None;

    for (ti, &tc) in t.iter().enumerate() {
        if qi < q.len() && tc == q[qi] {
            score += 10;
            if ti == 0 {
                score += 25;
            } else {
                let prev = t[ti - 1];
                if prev == ' ' || prev == '-' || prev == '_' || prev == '.' {
                    score += 15;
                }
            }
            if let Some(pm) = prev_match {
                if ti == pm + 1 {
                    score += 12;
                }
            }
            prev_match = Some(ti);
            qi += 1;
        }
    }

    if qi != q.len() {
        return None;
    }

    // Prefer tighter / shorter targets on ties.
    score -= (t.len() as i32 - q.len() as i32).min(40);
    Some(score)
}

/// Ranks items against `query`, prepending an inline calculator result when applicable.
///
/// Queries starting with `:` search only the embedded emoji catalog.
pub fn rank_items(
    query: &str,
    items: &[SearchItem],
    limit: usize,
    usage: &UsageStore,
) -> Vec<SearchItem> {
    let trimmed = query.trim();
    if trimmed.starts_with(':') {
        return crate::emojis::search_emojis(trimmed, limit, usage);
    }
    let mut results = Vec::new();

    if let Some(calc_result) = calc::evaluate(trimmed) {
        results.push(SearchItem {
            title: calc_result.clone(),
            subtitle: trimmed.to_string(),
            keywords: vec![],
            kind: EntryKind::Calc {
                expression: trimmed.to_string(),
                result: calc_result,
            },
        });
    }

    rank_matches(trimmed, items, limit, results, usage)
}

fn rank_matches(
    query: &str,
    items: &[SearchItem],
    limit: usize,
    mut results: Vec<SearchItem>,
    usage: &UsageStore,
) -> Vec<SearchItem> {
    if query.is_empty() {
        results.extend(items.iter().take(limit).cloned());
        return results;
    }
    let mut scored: Vec<_> = items
        .iter()
        .filter_map(|item| {
            let title_score = fuzzy_score(query, &item.title).map(|s| s + 20);
            let sub_score = fuzzy_score(query, &item.subtitle);
            let kw_score = item
                .keywords
                .iter()
                .filter_map(|kw| fuzzy_score(query, kw))
                .max();
            let best = [title_score, sub_score, kw_score]
                .into_iter()
                .flatten()
                .max()?;
            let count = usage_key(item).as_deref().map_or(0, |key| usage.count(key));
            Some(((best, count), item))
        })
        .collect();

    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.title.cmp(&b.1.title)));

    let remaining = limit.saturating_sub(results.len());
    results.extend(
        scored
            .into_iter()
            .take(remaining)
            .map(|(_, item)| item.clone()),
    );
    results
}

/// Top-level filter chip active in the launcher.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterMode {
    All,
    Applications,
    Scripts,
}

impl FilterMode {
    /// Cycles `All -> Applications -> Scripts -> All`.
    pub fn next(self) -> Self {
        match self {
            Self::All => Self::Applications,
            Self::Applications => Self::Scripts,
            Self::Scripts => Self::All,
        }
    }
}

/// Returns the category entries for top-level browsing, in catalog order.
pub fn top_level_entries(items: &[SearchItem]) -> Vec<SearchItem> {
    items
        .iter()
        .filter(|item| matches!(item.kind, EntryKind::Submenu { .. }))
        .cloned()
        .collect()
}

/// Returns the section header label for an entry kind.
pub fn section_label(kind: &EntryKind) -> &'static str {
    match kind {
        EntryKind::App { .. } => "Applications",
        EntryKind::Script { .. } => "Scripts",
        EntryKind::Calc { .. } => "Calculator",
        EntryKind::Submenu { .. } => "Categories",
        EntryKind::Settings => "Settings",
        EntryKind::Copy { .. } => "Actions",
        EntryKind::Emoji { .. } => "Emojis",
    }
}

/// Groups item indices by section label in first-seen order.
pub fn group_sections(items: &[SearchItem]) -> Vec<(&'static str, Vec<usize>)> {
    let mut groups: Vec<(&'static str, Vec<usize>)> = Vec::new();
    for (idx, item) in items.iter().enumerate() {
        let label = section_label(&item.kind);
        if let Some((_, indices)) = groups.iter_mut().find(|(l, _)| *l == label) {
            indices.push(idx);
        } else {
            groups.push((label, vec![idx]));
        }
    }
    groups
}

/// Lists or ranks items according to the active top-level filter chip.
pub fn browse_entries(
    mode: FilterMode,
    query: &str,
    catalog: &[SearchItem],
    limit: usize,
    usage: &UsageStore,
) -> Vec<SearchItem> {
    let trimmed = query.trim();
    match mode {
        FilterMode::All => {
            if trimmed.is_empty() {
                top_level_entries(catalog)
            } else {
                rank_items(trimmed, catalog, limit, usage)
            }
        }
        FilterMode::Applications => {
            let filtered: Vec<SearchItem> = catalog
                .iter()
                .filter(|item| matches!(item.kind, EntryKind::App { .. }))
                .cloned()
                .collect();
            if trimmed.is_empty() {
                filtered
            } else {
                rank_items(trimmed, &filtered, limit, usage)
            }
        }
        FilterMode::Scripts => {
            let filtered: Vec<SearchItem> = catalog
                .iter()
                .filter(|item| matches!(item.kind, EntryKind::Script { .. }))
                .cloned()
                .collect();
            if trimmed.is_empty() {
                filtered
            } else {
                rank_items(trimmed, &filtered, limit, usage)
            }
        }
    }
}

/// Filters items belonging to a given submenu category (`Apps`, `Scripts`, `Install`, `System`).
pub fn filter_by_category(category: &str, items: &[SearchItem]) -> Vec<SearchItem> {
    items
        .iter()
        .filter(|item| match &item.kind {
            EntryKind::App { .. } => category.eq_ignore_ascii_case("Apps"),
            EntryKind::Script { category: cat, .. } => cat.eq_ignore_ascii_case(category),
            EntryKind::Calc { .. }
            | EntryKind::Copy { .. }
            | EntryKind::Emoji { .. }
            | EntryKind::Submenu { .. }
            | EntryKind::Settings => false,
        })
        .cloned()
        .collect()
}

/// Lists all category items when browsing and ranks only those items for a query.
pub fn submenu_entries(
    query: &str,
    category: &str,
    catalog: &[SearchItem],
    limit: usize,
    usage: &UsageStore,
) -> Vec<SearchItem> {
    let items = filter_by_category(category, catalog);
    let query = query.trim();
    if query.is_empty() {
        items
    } else {
        rank_matches(query, &items, limit, Vec::new(), usage)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rank_breaks_equal_scores_by_usage_then_title() {
        let items = [app("Demo Beta"), app("Demo Able")];
        let mut usage = UsageStore::default();
        assert_eq!(
            rank_items("demo", &items, 8, &usage),
            [items[1].clone(), items[0].clone()]
        );

        usage.record("app:Demo Beta");
        assert_eq!(rank_items("demo", &items, 8, &usage), items);
        assert_eq!(submenu_entries("demo", "Apps", &items, 8, &usage), items);

        let alphabetical = [items[1].clone(), items[0].clone()];
        assert_eq!(rank_items("", &alphabetical, 8, &usage), alphabetical);
        assert_eq!(
            submenu_entries("", "Apps", &alphabetical, 8, &usage),
            alphabetical
        );
    }

    #[test]
    fn rank_keeps_fuzzy_score_ahead_of_usage() {
        let items = [app("Another Demo"), app("Demo App")];
        let mut usage = UsageStore::default();
        usage.record("app:Another Demo");
        usage.record("app:Another Demo");
        assert_eq!(
            rank_items("demo", &items, 8, &usage),
            [items[1].clone(), items[0].clone()]
        );
    }

    fn app(title: &str) -> SearchItem {
        SearchItem {
            title: title.into(),
            subtitle: String::new(),
            keywords: vec![],
            kind: EntryKind::App {
                exec: title.into(),
                terminal: false,
                icon: None,
            },
        }
    }

    #[test]
    fn filter_by_category_matches_script_tags_case_insensitively() {
        let installer = SearchItem {
            title: "Package installer".into(),
            subtitle: String::new(),
            keywords: vec![],
            kind: EntryKind::Script {
                path: "installer".into(),
                category: "Install".into(),
                terminal: false,
                output: false,
            },
        };
        let items = [app("Browser"), installer.clone()];

        for category in ["Install", "install"] {
            assert_eq!(filter_by_category(category, &items), [installer.clone()]);
        }
        assert!(filter_by_category("Webapps", &items).is_empty());
        assert!(filter_by_category("Scripts", &items).is_empty());
        assert_eq!(filter_by_category("Apps", &items), [items[0].clone()]);
    }

    #[test]
    fn submenu_entries_browses_all_apps_and_caps_typed_queries() {
        let mut items: Vec<_> = (1..=12)
            .map(|index| app(&format!("Demo app {index:02}")))
            .collect();
        let apps = items.clone();
        items.push(SearchItem {
            title: "Demo app installer".into(),
            subtitle: String::new(),
            keywords: vec![],
            kind: EntryKind::Script {
                path: "installer".into(),
                category: "Install".into(),
                terminal: false,
                output: false,
            },
        });

        let usage = UsageStore::default();
        assert_eq!(submenu_entries(" ", "Apps", &items, 8, &usage), apps);
        assert_eq!(
            submenu_entries("demo", "Apps", &items, 8, &usage),
            apps[..8]
        );
        assert!(submenu_entries("2+2", "Apps", &items, 8, &usage).is_empty());
    }

    #[test]
    fn top_level_entries_returns_only_categories_in_catalog_order() {
        let categories = ["Apps", "Scripts", "Install", "Webapps", "System"];
        let mut items: Vec<_> = categories
            .iter()
            .map(|&category| SearchItem {
                title: category.into(),
                subtitle: String::new(),
                keywords: vec![],
                kind: EntryKind::Submenu {
                    category: category.into(),
                },
            })
            .collect();
        items.insert(2, app("Browser"));

        let entries = top_level_entries(&items);
        let titles: Vec<_> = entries.iter().map(|item| item.title.as_str()).collect();
        assert_eq!(titles, categories);
    }

    #[test]
    fn prioritizes_prefix_and_word_boundary_matches() {
        let prefix = fuzzy_score("gho", "Ghostty").unwrap();
        let mid = fuzzy_score("gho", "Big Host").unwrap();
        assert!(prefix > mid);
        assert_eq!(fuzzy_score("xyz", "Ghostty"), None);
    }

    #[test]
    fn calculator_row_shows_the_result_and_the_expression() {
        let ranked = rank_items("2+2*10", &[], 8, &UsageStore::default());
        assert_eq!(ranked[0].title, "22");
        assert_eq!(ranked[0].subtitle, "2+2*10");
    }

    #[test]
    fn colon_queries_search_only_the_emoji_catalog() {
        let items = [app("Fire App")];
        let usage = UsageStore::default();
        let ranked = rank_items(":fire", &items, 8, &usage);
        assert!(!ranked.is_empty());
        assert!(ranked
            .iter()
            .all(|item| matches!(item.kind, EntryKind::Emoji { .. })));
        assert!(ranked.iter().any(|item| item.title == "fire"));
    }

    #[test]
    fn bare_colon_lists_top_emojis_without_touching_the_catalog() {
        let usage = UsageStore::default();
        let ranked = rank_items(":", &[], 8, &usage);
        assert_eq!(ranked.len(), 8);
        assert!(ranked
            .iter()
            .all(|item| matches!(item.kind, EntryKind::Emoji { .. })));
    }

    #[test]
    fn plain_queries_never_return_emojis() {
        let usage = UsageStore::default();
        assert!(rank_items("fire", &[], 8, &usage).is_empty());
    }

    #[test]
    fn puts_calc_result_first_when_query_is_math() {
        let items = vec![SearchItem {
            title: "2048".to_string(),
            subtitle: "Game".to_string(),
            keywords: vec![],
            kind: EntryKind::App {
                exec: "2048".to_string(),
                terminal: false,
                icon: None,
            },
        }];
        let ranked = rank_items("2+2", &items, 8, &UsageStore::default());
        assert!(!ranked.is_empty());
        assert_eq!(
            ranked[0].kind,
            EntryKind::Calc {
                expression: "2+2".to_string(),
                result: "4".to_string(),
            }
        );
    }

    #[test]
    fn settings_entry_matches_settings_and_config_queries() {
        let items = vec![SearchItem {
            title: "Settings".to_string(),
            subtitle: "Open config.json in default editor".to_string(),
            keywords: vec![
                "settings".to_string(),
                "config".to_string(),
                "config.json".to_string(),
            ],
            kind: EntryKind::Settings,
        }];
        let by_settings = rank_items("settings", &items, 8, &UsageStore::default());
        assert_eq!(by_settings.len(), 1);
        assert_eq!(by_settings[0].kind, EntryKind::Settings);

        let by_config = rank_items("config", &items, 8, &UsageStore::default());
        assert_eq!(by_config.len(), 1);
        assert_eq!(by_config[0].kind, EntryKind::Settings);
    }

    #[test]
    fn filter_mode_browses_and_filters_by_kind() {
        let items = vec![
            SearchItem {
                title: "Apps".to_string(),
                subtitle: "Installed applications".to_string(),
                keywords: vec![],
                kind: EntryKind::Submenu {
                    category: "Apps".to_string(),
                },
            },
            app("Ghostty"),
            SearchItem {
                title: "Clean Cache".to_string(),
                subtitle: "Clear pacman cache".to_string(),
                keywords: vec![],
                kind: EntryKind::Script {
                    path: "/tmp/clean.sh".to_string(),
                    category: "System".to_string(),
                    terminal: false,
                    output: false,
                },
            },
        ];
        let usage = UsageStore::default();

        let all_empty = browse_entries(FilterMode::All, "", &items, 8, &usage);
        assert_eq!(all_empty.len(), 1);
        assert!(matches!(all_empty[0].kind, EntryKind::Submenu { .. }));

        let apps_empty = browse_entries(FilterMode::Applications, "", &items, 8, &usage);
        assert_eq!(apps_empty.len(), 1);
        assert_eq!(apps_empty[0].title, "Ghostty");

        let scripts_empty = browse_entries(FilterMode::Scripts, "", &items, 8, &usage);
        assert_eq!(scripts_empty.len(), 1);
        assert_eq!(scripts_empty[0].title, "Clean Cache");

        let apps_calc = browse_entries(FilterMode::Applications, "18*24", &items, 8, &usage);
        assert_eq!(apps_calc.len(), 1);
        assert!(matches!(apps_calc[0].kind, EntryKind::Calc { .. }));
    }

    #[test]
    fn group_sections_preserves_first_seen_section_order() {
        let items = vec![
            app("Ghostty"),
            SearchItem {
                title: "Clean Cache".to_string(),
                subtitle: "Clear pacman cache".to_string(),
                keywords: vec![],
                kind: EntryKind::Script {
                    path: "/tmp/clean.sh".to_string(),
                    category: "System".to_string(),
                    terminal: false,
                    output: false,
                },
            },
            app("Files"),
        ];
        let groups = group_sections(&items);
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0].0, "Applications");
        assert_eq!(groups[0].1, vec![0, 2]);
        assert_eq!(groups[1].0, "Scripts");
        assert_eq!(groups[1].1, vec![1]);
    }
}
