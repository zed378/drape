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
    run_with_started(options, |_| {})
}

/// Event-loop access handed to the application after the window exists.
/// It exposes no Slint types, so App and Shell stay free of toolkit objects.
#[derive(Clone, Debug)]
pub struct UiHandle {
    _private: (),
}

impl UiHandle {
    /// Schedules `task` on the UI event loop. Call only from the UI thread,
    /// for example from a native window procedure that runs inside that loop.
    pub fn defer(&self, task: impl FnOnce() + 'static) {
        // A zero delay (`Duration::default()`) runs on the next loop iteration.
        slint::Timer::single_shot(Default::default(), task);
    }

    /// Posts `task` from any thread; returns false once the loop has ended.
    pub fn post(&self, task: impl FnOnce() + Send + 'static) -> bool {
        slint::invoke_from_event_loop(task).is_ok()
    }

    /// Ends the UI event loop, which makes the `run_*` call return.
    pub fn quit(&self) {
        let _ = slint::quit_event_loop();
    }
}

/// Like [`run_with`], calling `on_started` on the UI thread before the loop runs.
///
/// # Errors
/// Returns renderer/event-loop initialization or execution failures.
pub fn run_with_started(
    options: RunOptions,
    on_started: impl FnOnce(UiHandle),
) -> Result<(), slint::PlatformError> {
    let theme = Theme::for_preferences(options.accessibility);
    let window = BaselineWindow::new()?;
    let colour =
        |[red, green, blue, alpha]: [u8; 4]| slint::Color::from_argb_u8(alpha, red, green, blue);
    window.set_panel_background(colour(theme.background));
    window.set_panel_foreground(colour(theme.foreground));
    window.set_panel_border(colour(theme.border));
    on_started(UiHandle { _private: () });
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
