use gpui_kit::SharedString;

/// The content or error change caused by a completed read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Landed {
    Unchanged,
    Changed,
    Failed,
}

impl Landed {
    /// Whether content or an error note needs redrawing.
    /// A separate busy indicator must still stop after an unchanged read.
    pub fn changed(self) -> bool {
        self != Self::Unchanged
    }
}

/// Keeps the last valid content mounted while a background read runs.
///
/// The owner manages request identity and must reject stale responses.
/// Call [`Self::reset`] when account, scope or access changes. This type
/// does not preserve data across those boundaries automatically.
#[derive(Debug, Clone, PartialEq)]
// qual:allow(srp, god_struct) reason: "Content, in-flight state and the last error form one refresh lifecycle and must reset together."
pub struct Refreshing<T> {
    shown: Option<T>,
    checking: bool,
    error: Option<SharedString>,
}

// qual:allow(dry, boilerplate) reason: "Derived Default would impose T: Default even though the content is optional."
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
    pub fn loaded(content: T) -> Self {
        Self {
            shown: Some(content),
            ..Self::default()
        }
    }

    pub fn shown(&self) -> Option<&T> {
        self.shown.as_ref()
    }

    // qual:api - Spaces report the read state through Dashboard::busy.
    pub fn is_checking(&self) -> bool {
        self.checking
    }

    /// Show a loading placeholder only when there is no usable content.
    // qual:api - Spaces choose their first-load placeholder with this reader.
    pub fn is_first_load(&self) -> bool {
        self.checking && self.shown.is_none()
    }

    pub fn error(&self) -> Option<&SharedString> {
        self.error.as_ref()
    }

    /// Starts a read without clearing content. False if already checking.
    pub fn begin(&mut self) -> bool {
        !std::mem::replace(&mut self.checking, true)
    }

    /// Retains valid data through a transient failure.
    pub fn fail(&mut self, error: impl Into<SharedString>) -> Landed {
        self.checking = false;
        self.error = Some(error.into());
        Landed::Failed
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

impl<T: PartialEq> Refreshing<T> {
    /// Keeps equal content in place. Clearing an old error is a change.
    // qual:api - Spaces land their own background read results.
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

/// Replaces a model only when it differs, and reports that change.
pub fn set_if_changed<T: PartialEq>(slot: &mut T, value: T) -> bool {
    if *slot == value {
        return false;
    }
    *slot = value;
    true
}

#[cfg(test)]
mod tests {
    use super::{Landed, Refreshing, set_if_changed};

    #[test]
    fn pending_unchanged_changed_and_failed_reads_keep_valid_content() {
        let mut state = Refreshing::<Vec<u32>>::default();
        assert!(state.begin());
        assert!(state.is_first_load());
        assert_eq!(state.land(vec![1, 2]), Landed::Changed);
        let allocation = state.shown().unwrap().as_ptr();
        assert!(state.begin());
        assert!(!state.begin());
        assert!(!state.is_first_load());
        assert_eq!(state.shown().unwrap().as_ptr(), allocation);
        assert_eq!(state.land(vec![1, 2]), Landed::Unchanged);
        assert_eq!(state.shown().unwrap().as_ptr(), allocation);
        assert!(!state.is_checking());
        assert!(!Landed::Unchanged.changed());
        state.begin();
        assert_eq!(state.land(vec![1, 3]), Landed::Changed);
        state.begin();
        assert_eq!(state.fail("Offline"), Landed::Failed);
        assert!(Landed::Failed.changed());
        assert_eq!(state.shown(), Some(&vec![1, 3]));
        assert_eq!(state.error().map(|error| error.as_ref()), Some("Offline"));
        state.begin();
        assert_eq!(state.land(vec![1, 3]), Landed::Changed);
        assert_eq!(state.error(), None);
        state.reset();
        assert_eq!(state.shown(), None);
        assert!(!state.is_checking());
        assert!(state.begin());
        assert!(state.is_first_load());
    }

    #[test]
    fn a_failed_initial_read_has_no_content_and_can_retry() {
        let mut state = Refreshing::<u32>::default();
        state.begin();
        state.fail("Offline");
        assert_eq!(state.shown(), None);
        assert!(!state.is_first_load());
        assert!(state.begin());
        assert!(state.is_first_load());
        assert_eq!(state.land(42), Landed::Changed);
        assert_eq!(state.shown(), Some(&42));
    }

    #[test]
    fn assignments_report_only_a_real_change() {
        let mut value = 1;
        assert!(!set_if_changed(&mut value, 1));
        assert!(set_if_changed(&mut value, 2));
        assert_eq!(value, 2);
    }
}
