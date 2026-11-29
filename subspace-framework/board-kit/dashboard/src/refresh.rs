//! Shared preferences and timing for automatic board reads, not manual
//! refresh, and the quiet refresh rule ([`Refreshing`], [`set_if_changed`]).

use std::time::Duration;

use gpui_kit::App;

pub const MIN_INTERVAL_SECS: u64 = 30;
pub const MAX_INTERVAL_SECS: u64 = 86_400;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Preferences {
    pub enabled: bool,
    /// None preserves each existing refresh path's default interval.
    pub interval_seconds: Option<u64>,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            enabled: true,
            interval_seconds: None,
        }
    }
}

impl Preferences {
    pub fn decode(enabled: Option<&str>, interval: Option<&str>) -> Self {
        Self {
            enabled: enabled != Some("0"),
            interval_seconds: interval
                .and_then(|value| value.parse().ok())
                .filter(|value| (MIN_INTERVAL_SECS..=MAX_INTERVAL_SECS).contains(value)),
        }
    }

    pub fn save(self, board: &str, cx: &mut App) {
        crate::prefs::set(
            cx,
            &format!("{board}.background-updates"),
            if self.enabled { "1" } else { "0" },
        );
        let key = format!("{board}.refresh-interval-seconds");
        match self
            .interval_seconds
            .filter(|value| (MIN_INTERVAL_SECS..=MAX_INTERVAL_SECS).contains(value))
        {
            Some(seconds) => crate::prefs::set(cx, &key, seconds.to_string()),
            None => crate::prefs::remove(cx, &key),
        }
    }
}

pub fn preferences(board: &str, cx: &App) -> Preferences {
    Preferences::decode(
        crate::prefs::get(cx, &format!("{board}.background-updates")).as_deref(),
        crate::prefs::get(cx, &format!("{board}.refresh-interval-seconds")).as_deref(),
    )
}

pub fn enabled(board: &str, cx: &App) -> bool {
    crate::services(cx).is_none_or(|services| services.config.auto_refresh)
        && preferences(board, cx).enabled
}

pub fn interval(board: &str, default: Duration, cx: &App) -> Duration {
    preferences(board, cx)
        .interval_seconds
        .map_or(default, Duration::from_secs)
}

pub struct Schedule {
    start_after: Duration,
    last_refresh: Option<Duration>,
}

impl Schedule {
    pub fn new(start_after: Duration) -> Self {
        Self {
            start_after,
            last_refresh: None,
        }
    }

    pub fn ready(&mut self, now: Duration, enabled: bool, interval: Duration) -> bool {
        let deadline = self
            .last_refresh
            .map_or(self.start_after, |last| last.saturating_add(interval));
        if !enabled || now < deadline {
            return false;
        }
        self.last_refresh = Some(now);
        true
    }
}

/// What a check did to the content on show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Landed {
    /// The answer equals what is shown: keep it, redraw nothing.
    Unchanged,
    /// New content: replace it and redraw once.
    Changed,
    /// The check failed. What was shown stays; say why quietly.
    Failed,
}

impl Landed {
    /// Whether the owner should redraw.
    pub fn changed(self) -> bool {
        self != Self::Unchanged
    }
}

/// Content that stays on show while it is checked again: the quiet refresh
/// rule. A refresh never clears the content or shows a skeleton; only the
/// first load does ([`Refreshing::is_first_load`]). An answer replaces the
/// content only when it differs, so an unchanged refresh redraws nothing. A
/// failed check keeps the content and keeps the error for a quiet note. The
/// owner reports [`Refreshing::is_checking`] from `Dashboard::busy`, so the
/// shell's Reload button spins while a check runs.
#[derive(Debug, Clone, PartialEq)]
// qual:allow(srp, god_struct) reason: "The content, the running check and the last error are one refresh state; every change sets them together."
pub struct Refreshing<T> {
    shown: Option<T>,
    checking: bool,
    error: Option<gpui_kit::SharedString>,
}

// qual:allow(dry, boilerplate) reason: "A derived Default would require T: Default, which content types need not have."
impl<T> Default for Refreshing<T> {
    fn default() -> Self {
        Self {
            shown: None,
            checking: false,
            error: None,
        }
    }
}

impl<T> Refreshing<T> {
    /// Content that is already loaded, such as from a cache.
    pub fn loaded(content: T) -> Self {
        Self {
            shown: Some(content),
            ..Self::default()
        }
    }

    /// The content on show, if any has loaded.
    pub fn shown(&self) -> Option<&T> {
        self.shown.as_ref()
    }

    /// A check is running: the Reload button spins.
    // qual:api - a Space reports it from Dashboard::busy.
    pub fn is_checking(&self) -> bool {
        self.checking
    }

    /// Nothing has loaded yet and a load runs: the one time to show a
    /// skeleton or loading state.
    // qual:api - a Space shows its first-load state from it.
    pub fn is_first_load(&self) -> bool {
        self.checking && self.shown.is_none()
    }

    /// Why the last check failed, until one succeeds. With content on show,
    /// say it quietly (the status bar or a small note), never in its place.
    pub fn error(&self) -> Option<&gpui_kit::SharedString> {
        self.error.as_ref()
    }

    /// A check starts. Whether that changed anything to redraw (the Reload
    /// button), false when one was already running.
    pub fn begin(&mut self) -> bool {
        !std::mem::replace(&mut self.checking, true)
    }

    /// The check failed: the content stays.
    pub fn fail(&mut self, error: impl Into<gpui_kit::SharedString>) -> Landed {
        self.checking = false;
        self.error = Some(error.into());
        Landed::Failed
    }

    /// Clears the content, as when its subject changes (another account or
    /// project); the next load is a first load again.
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

impl<T: PartialEq> Refreshing<T> {
    /// The check's answer: it replaces the content only when it differs.
    /// The owner redraws when the result [`Landed::changed`], or when the
    /// check's end must stop the Reload button.
    // qual:api - a Space lands each answer with it.
    pub fn land(&mut self, content: T) -> Landed {
        self.checking = false;
        let cleared = self.error.take().is_some();
        if set_if_changed(&mut self.shown, Some(content)) || cleared {
            Landed::Changed
        } else {
            Landed::Unchanged
        }
    }
}

/// Puts `value` in `slot` only when it differs; whether it did. Use it for
/// loaded models so an unchanged refresh neither replaces nor redraws.
pub fn set_if_changed<T: PartialEq>(slot: &mut T, value: T) -> bool {
    if *slot == value {
        return false;
    }
    *slot = value;
    true
}

#[cfg(test)]
mod tests {
    use super::{Landed, Preferences, Refreshing, Schedule, set_if_changed};
    use std::time::Duration;

    #[test]
    fn only_the_first_load_shows_a_loading_state() {
        let mut data = Refreshing::<u32>::default();
        assert!(!data.is_first_load());
        assert!(data.begin());
        assert!(data.is_first_load() && data.is_checking());
        assert_eq!(data.land(1), Landed::Changed);
        assert!(data.begin());
        assert!(!data.is_first_load(), "a refresh keeps the content");
        assert_eq!(data.shown(), Some(&1));
        assert!(!data.begin(), "already checking");
    }

    #[test]
    fn an_unchanged_answer_keeps_the_content_and_redraws_nothing() {
        let mut data = Refreshing::loaded(vec![1, 2]);
        data.begin();
        assert_eq!(data.land(vec![1, 2]), Landed::Unchanged);
        assert!(!Landed::Unchanged.changed());
        assert!(!data.is_checking());
        data.begin();
        assert_eq!(data.land(vec![1, 3]), Landed::Changed);
        assert_eq!(data.shown(), Some(&vec![1, 3]));
    }

    #[test]
    fn a_failed_check_keeps_the_content_until_one_succeeds() {
        let mut data = Refreshing::loaded("old");
        data.begin();
        assert_eq!(data.fail("Offline"), Landed::Failed);
        assert!(Landed::Failed.changed());
        assert_eq!(data.shown(), Some(&"old"));
        assert_eq!(data.error().map(|error| error.as_ref()), Some("Offline"));
        data.begin();
        assert_eq!(data.land("old"), Landed::Changed, "the note goes away");
        assert_eq!(data.error(), None);
        data.reset();
        assert_eq!(data.shown(), None);
    }

    #[test]
    fn set_if_changed_reports_a_change_once() {
        let mut slot = 1;
        assert!(!set_if_changed(&mut slot, 1));
        assert!(set_if_changed(&mut slot, 2));
        assert!(!set_if_changed(&mut slot, 2));
        assert_eq!(slot, 2);
    }

    #[test]
    fn disabled_updates_do_not_advance_the_deadline_and_reenable_without_restart() {
        let mut schedule = Schedule::new(Duration::from_secs(2));
        let interval = Duration::from_secs(60);
        assert!(!schedule.ready(Duration::from_secs(1), true, interval));
        assert!(!schedule.ready(Duration::from_secs(70), false, interval));
        assert!(schedule.ready(Duration::from_secs(70), true, interval));
        assert!(!schedule.ready(Duration::from_secs(71), true, interval));
        assert!(schedule.ready(Duration::from_secs(130), true, interval));
    }

    #[test]
    fn interval_changes_use_the_previous_refresh_time_instead_of_a_stale_sleep() {
        let mut schedule = Schedule::new(Duration::ZERO);
        assert!(schedule.ready(Duration::ZERO, true, Duration::from_secs(300)));
        assert!(!schedule.ready(Duration::from_secs(60), true, Duration::from_secs(300)));
        assert!(schedule.ready(Duration::from_secs(60), true, Duration::from_secs(30)));
        assert!(!schedule.ready(Duration::from_secs(90), true, Duration::from_secs(600)));
        assert!(schedule.ready(Duration::from_secs(660), true, Duration::from_secs(600)));
    }

    #[test]
    fn saved_preferences_are_validated_without_changing_existing_defaults() {
        assert_eq!(Preferences::decode(None, None), Preferences::default());
        assert_eq!(
            Preferences::decode(Some("0"), Some("600")),
            Preferences {
                enabled: false,
                interval_seconds: Some(600)
            }
        );
        for value in ["0", "29", "86401", "invalid", "-30"] {
            assert_eq!(
                Preferences::decode(None, Some(value)).interval_seconds,
                None
            );
        }
        assert_eq!(
            Preferences::decode(Some("1"), Some("30")).interval_seconds,
            Some(30)
        );
    }

    #[gpui_kit::test]
    fn saving_preferences_keeps_other_boards_and_respects_the_global_switch(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        cx.update(|cx| {
            crate::prefs::init_file(None, cx);
            Preferences {
                enabled: false,
                interval_seconds: Some(600),
            }
            .save("github", cx);
            assert!(!super::enabled("github", cx));
            assert!(super::enabled("actions", cx));
            assert_eq!(
                super::interval("github", Duration::from_secs(60), cx),
                Duration::from_secs(600)
            );
            assert_eq!(
                super::interval("actions", Duration::from_secs(30), cx),
                Duration::from_secs(30)
            );
            let config = subspace_core::config::Config {
                auto_refresh: false,
                ..Default::default()
            };
            cx.set_global(crate::Services {
                credentials: std::sync::Arc::new(
                    subspace_core::credentials::Credentials::from_system(&config),
                ),
                config: std::sync::Arc::new(config),
                tools: Default::default(),
                search: None,
                config_file: Default::default(),
            });
            assert!(!super::enabled("actions", cx));
            assert!(super::preferences("actions", cx).enabled);
        });
    }
}
