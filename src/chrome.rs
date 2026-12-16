use crate::search::{group_sections, EntryKind, FilterMode, SearchItem};

pub const BUTTON_SIZE: i64 = 54;
pub const BUTTON_GAP: i64 = 10;
pub const BUTTONS_EXTRA: i64 = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChromeButton {
    Apps,
    Files,
    Actions,
    Clipboard,
}

impl ChromeButton {
    pub const ALL: [Self; 4] = [Self::Apps, Self::Files, Self::Actions, Self::Clipboard];

    pub fn filter_mode(self) -> Option<FilterMode> {
        match self {
            Self::Apps => Some(FilterMode::Applications),
            Self::Actions => Some(FilterMode::Scripts),
            Self::Files | Self::Clipboard => None,
        }
    }

    pub fn is_available(self) -> bool {
        self.filter_mode().is_some()
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Apps => "Applications",
            Self::Files => "Files",
            Self::Actions => "Scripts",
            Self::Clipboard => "Clipboard",
        }
    }

    pub fn unavailable_hint(self) -> Option<&'static str> {
        match self {
            Self::Files => Some("Files search is not available"),
            Self::Clipboard => Some("Clipboard history is not available in this mode"),
            Self::Apps | Self::Actions => None,
        }
    }
}

pub fn button_for_mode(mode: FilterMode) -> Option<ChromeButton> {
    ChromeButton::ALL
        .into_iter()
        .find(|button| button.filter_mode() == Some(mode))
}

pub fn window_width(pill_width: i64, with_buttons: bool) -> i32 {
    if with_buttons {
        (pill_width + BUTTONS_EXTRA) as i32
    } else {
        pill_width as i32
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PanelSection {
    pub label: Option<&'static str>,
    pub indices: Vec<usize>,
}

fn panel_label(raw: &str) -> Option<&'static str> {
    match raw {
        "Applications" => Some("APPS"),
        "Scripts" => Some("SCRIPTS"),
        "Calculator" => None,
        "Categories" => Some("CATEGORIES"),
        "Emojis" => Some("EMOJIS"),
        "Settings" | "Actions" => Some("ACTIONS"),
        _ => None,
    }
}

pub fn panel_sections(items: &[SearchItem], top_hit: bool) -> Vec<PanelSection> {
    if items.is_empty() {
        return Vec::new();
    }
    let is_calc = matches!(items[0].kind, EntryKind::Calc { .. });
    let mut sections: Vec<PanelSection> = Vec::new();
    let (slice, offset) = if top_hit && !is_calc {
        sections.push(PanelSection {
            label: Some("TOP HIT"),
            indices: vec![0],
        });
        (&items[1..], 1usize)
    } else {
        (items, 0usize)
    };

    for (raw_label, indices) in group_sections(slice) {
        let label = panel_label(raw_label);
        let shifted = indices.into_iter().map(|i| i + offset);
        if let Some(existing) = sections.iter_mut().find(|s| s.label == label) {
            existing.indices.extend(shifted);
        } else {
            sections.push(PanelSection {
                label,
                indices: shifted.collect(),
            });
        }
    }
    sections
}

pub fn top_hit_applies(mode: FilterMode, query: &str, in_submenu: bool, in_inline: bool) -> bool {
    mode == FilterMode::All && !query.trim().is_empty() && !in_submenu && !in_inline
}

pub fn footer_hints(has_results: bool, grid: bool) -> &'static str {
    if !has_results {
        "esc close"
    } else if grid {
        "enter open  tab filter  arrows move  esc close"
    } else {
        "enter open  tab filter  esc close"
    }
}

pub fn horizontal_margin(offset_x: i64, window_width: i32, monitor_width: i32) -> Option<i32> {
    if offset_x == 0 {
        return None;
    }
    Some(((i64::from(monitor_width) - i64::from(window_width)) / 2 + offset_x).max(0) as i32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chrome_buttons_order_and_constants() {
        assert_eq!(
            ChromeButton::ALL,
            [
                ChromeButton::Apps,
                ChromeButton::Files,
                ChromeButton::Actions,
                ChromeButton::Clipboard
            ]
        );
        assert_eq!(BUTTONS_EXTRA, 4 * BUTTON_SIZE + 4 * BUTTON_GAP);
    }

    #[test]
    fn chrome_button_modes_and_labels() {
        assert_eq!(
            ChromeButton::Apps.filter_mode(),
            Some(FilterMode::Applications)
        );
        assert_eq!(
            ChromeButton::Actions.filter_mode(),
            Some(FilterMode::Scripts)
        );
        assert_eq!(ChromeButton::Files.filter_mode(), None);
        assert_eq!(ChromeButton::Clipboard.filter_mode(), None);

        assert!(ChromeButton::Apps.is_available());
        assert!(ChromeButton::Actions.is_available());
        assert!(!ChromeButton::Files.is_available());
        assert!(!ChromeButton::Clipboard.is_available());

        assert_eq!(ChromeButton::Apps.label(), "Applications");
        assert_eq!(ChromeButton::Files.label(), "Files");
        assert_eq!(ChromeButton::Actions.label(), "Scripts");
        assert_eq!(ChromeButton::Clipboard.label(), "Clipboard");

        assert_eq!(ChromeButton::Apps.unavailable_hint(), None);
        assert_eq!(ChromeButton::Actions.unavailable_hint(), None);
        assert_eq!(
            ChromeButton::Files.unavailable_hint(),
            Some("Files search is not available")
        );
        assert_eq!(
            ChromeButton::Clipboard.unavailable_hint(),
            Some("Clipboard history is not available in this mode")
        );
    }

    #[test]
    fn chrome_button_round_trip() {
        assert_eq!(button_for_mode(FilterMode::All), None);
        for button in ChromeButton::ALL {
            if let Some(mode) = button.filter_mode() {
                assert_eq!(button_for_mode(mode), Some(button));
            }
        }
    }

    #[test]
    fn chrome_window_width_calculation() {
        assert_eq!(window_width(640, true), 896);
        assert_eq!(window_width(640, false), 640);
        assert_eq!(window_width(700, true), 956);
    }

    fn item(title: &str, kind: EntryKind) -> SearchItem {
        SearchItem {
            title: title.to_string(),
            subtitle: String::new(),
            keywords: Vec::new(),
            kind,
        }
    }

    fn app(title: &str) -> SearchItem {
        item(
            title,
            EntryKind::App {
                exec: title.to_string(),
                terminal: false,
                icon: None,
            },
        )
    }

    fn script(title: &str) -> SearchItem {
        item(
            title,
            EntryKind::Script {
                path: "/bin/true".to_string(),
                category: "Scripts".to_string(),
                terminal: false,
                output: false,
            },
        )
    }

    #[test]
    fn chrome_panel_sections_top_hit_and_merging() {
        assert!(panel_sections(&[], true).is_empty());

        let single = vec![app("Firefox")];
        assert_eq!(
            panel_sections(&single, true),
            vec![PanelSection {
                label: Some("TOP HIT"),
                indices: vec![0],
            }]
        );

        let mixed = vec![
            app("Firefox"),
            script("Find"),
            item("Theme", EntryKind::Settings),
            app("Files"),
            item(
                "Copy",
                EntryKind::Copy {
                    text: "ok".to_string(),
                },
            ),
        ];
        assert_eq!(
            panel_sections(&mixed, true),
            vec![
                PanelSection {
                    label: Some("TOP HIT"),
                    indices: vec![0],
                },
                PanelSection {
                    label: Some("SCRIPTS"),
                    indices: vec![1],
                },
                PanelSection {
                    label: Some("ACTIONS"),
                    indices: vec![2, 4],
                },
                PanelSection {
                    label: Some("APPS"),
                    indices: vec![3],
                },
            ]
        );

        assert_eq!(
            panel_sections(&mixed, false),
            vec![
                PanelSection {
                    label: Some("APPS"),
                    indices: vec![0, 3],
                },
                PanelSection {
                    label: Some("SCRIPTS"),
                    indices: vec![1],
                },
                PanelSection {
                    label: Some("ACTIONS"),
                    indices: vec![2, 4],
                },
            ]
        );

        let calc = vec![item(
            "81",
            EntryKind::Calc {
                expression: "18 * 4.5".to_string(),
                result: "81".to_string(),
            },
        )];
        assert_eq!(
            panel_sections(&calc, true),
            vec![PanelSection {
                label: None,
                indices: vec![0],
            }]
        );
    }

    #[test]
    fn chrome_top_hit_applies_table() {
        for (mode, query, sub, inline, expected) in [
            (FilterMode::All, "fi", false, false, true),
            (FilterMode::All, "   ", false, false, false),
            (FilterMode::Applications, "fi", false, false, false),
            (FilterMode::Scripts, "fi", false, false, false),
            (FilterMode::All, "fi", true, false, false),
            (FilterMode::All, "fi", false, true, false),
        ] {
            assert_eq!(top_hit_applies(mode, query, sub, inline), expected);
        }
    }

    #[test]
    fn chrome_footer_hints_cases() {
        assert_eq!(
            footer_hints(true, false),
            "enter open  tab filter  esc close"
        );
        assert_eq!(
            footer_hints(true, true),
            "enter open  tab filter  arrows move  esc close"
        );
        assert_eq!(footer_hints(false, false), "esc close");
    }

    #[test]
    fn offset_margin_table() {
        assert_eq!(horizontal_margin(0, 896, 2560), None);
        assert_eq!(horizontal_margin(120, 896, 2560), Some(952));
        assert_eq!(horizontal_margin(-1000, 896, 2560), Some(0));
        assert_eq!(horizontal_margin(50, 1200, 1000), Some(0));
    }
}
