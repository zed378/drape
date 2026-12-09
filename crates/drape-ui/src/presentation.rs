//! Hand-written presentation code retains an unconditional unsafe prohibition.
#![forbid(unsafe_code)]

use drape_core::AccessibilityPreferences;
use slint::ComponentHandle;

use crate::generated::BaselineWindow;

/// Presentation colours in red, green, blue, alpha byte order, without effects.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Theme {
    pub background: [u8; 4],
    pub foreground: [u8; 4],
    pub border: [u8; 4],
}

impl Theme {
    pub fn for_preferences(preferences: AccessibilityPreferences) -> Self {
        if preferences.high_contrast {
            Self {
                background: [0, 0, 0, 255],
                foreground: [255, 255, 255, 255],
                border: [255, 255, 255, 255],
            }
        } else {
            Self {
                background: [24, 24, 24, 240],
                foreground: [255, 255, 255, 255],
                border: [128, 128, 128, 255],
            }
        }
    }
}

/// Accessibility input supplied by the application, without querying the OS.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct RunOptions {
    pub accessibility: AccessibilityPreferences,
}

/// Runs the normal top-level foundation window, without desktop integration.
///
/// # Errors
/// Returns renderer/event-loop initialization or execution failures.
pub fn run() -> Result<(), slint::PlatformError> {
    run_with(RunOptions::default())
}

/// Runs the foundation window with the supplied accessibility preferences.
///
/// # Errors
/// Returns renderer/event-loop initialization or execution failures.
pub fn run_with(options: RunOptions) -> Result<(), slint::PlatformError> {
    let theme = Theme::for_preferences(options.accessibility);
    let window = BaselineWindow::new()?;
    let colour =
        |[red, green, blue, alpha]: [u8; 4]| slint::Color::from_argb_u8(alpha, red, green, blue);
    window.set_panel_background(colour(theme.background));
    window.set_panel_foreground(colour(theme.foreground));
    window.set_panel_border(colour(theme.border));
    window.run()
}

#[cfg(test)]
mod tests {
    use super::*;
    use drape_core::AccessibilityPreferences;

    #[test]
    fn normal_theme_is_translucent_without_blur() {
        // The exhaustive pattern keeps the theme limited to colours, without effects.
        let Theme {
            background,
            foreground,
            border,
        } = Theme::for_preferences(AccessibilityPreferences::default());
        assert!(background[3] > 0 && background[3] < 255);
        assert_eq!(foreground[3], 255);
        assert_eq!(border[3], 255);
    }

    #[test]
    fn high_contrast_theme_is_opaque() {
        let theme = Theme::for_preferences(AccessibilityPreferences {
            high_contrast: true,
        });
        assert_eq!(theme.background, [0, 0, 0, 255]);
        assert_eq!(theme.foreground, [255, 255, 255, 255]);
        assert_eq!(theme.border, theme.foreground);
    }

    fn luminance(rgb: [f64; 3]) -> f64 {
        let linear = rgb.map(|channel| {
            let channel = channel / 255.0;
            if channel <= 0.04045 {
                channel / 12.92
            } else {
                ((channel + 0.055) / 1.055).powf(2.4)
            }
        });
        0.2126 * linear[0] + 0.7152 * linear[1] + 0.0722 * linear[2]
    }

    fn composite(rgba: [u8; 4], backing: [f64; 3]) -> [f64; 3] {
        let alpha = f64::from(rgba[3]) / 255.0;
        std::array::from_fn(|index| f64::from(rgba[index]) * alpha + backing[index] * (1.0 - alpha))
    }

    #[test]
    fn theme_contrast_ratios_meet_thresholds() {
        for (high_contrast, minimum) in [(false, 4.5), (true, 7.0)] {
            let theme = Theme::for_preferences(AccessibilityPreferences { high_contrast });
            // Black and white bound every RGB wallpaper channel after compositing.
            for wallpaper in [[0.0; 3], [255.0; 3]] {
                let background = composite(theme.background, wallpaper);
                let foreground = composite(theme.foreground, background);
                let background = luminance(background);
                let foreground = luminance(foreground);
                let ratio =
                    (foreground.max(background) + 0.05) / (foreground.min(background) + 0.05);
                assert!(ratio >= minimum, "contrast {ratio} is below {minimum}");
            }
        }
    }

    #[test]
    fn default_run_options_use_normal_theme() {
        let options = RunOptions::default();
        assert_eq!(options.accessibility, AccessibilityPreferences::default());
        assert_eq!(
            Theme::for_preferences(options.accessibility),
            Theme::for_preferences(AccessibilityPreferences {
                high_contrast: false,
            })
        );
    }
}
