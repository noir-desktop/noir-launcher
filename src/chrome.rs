use crate::search::FilterMode;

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
}
