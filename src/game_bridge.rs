//! A WebView runs the old suspend policy or the memory hint policy, never
//! both. An already suspended idle view need not wake just to change policy.
pub(crate) trait View {
    fn suspended(&mut self) -> Option<bool>;
    fn resume(&mut self) -> bool;
    fn try_suspend(&mut self);
    fn quiet(&mut self) -> bool;
    fn hint(&mut self, low: bool) -> bool;
}
#[derive(Default)]
pub(crate) struct Policy {
    pub(crate) low: bool,
    legacy_requested: bool,
}
impl Policy {
    pub(crate) fn legacy(&mut self, sleep: bool, pending: bool, view: &mut impl View) {
        if self.low || self.legacy_requested == sleep || pending && sleep {
            return;
        }
        if sleep {
            self.legacy_requested = true;
            view.try_suspend();
        } else if view.resume() {
            // An active legacy WebView also resumes automatically on show.
            self.legacy_requested = false;
        }
    }
    pub(crate) fn game(
        &mut self,
        pending: bool,
        eligible: bool,
        protected: bool,
        view: &mut impl View,
    ) {
        if pending {
            return;
        }
        let mut wants_low = eligible && !protected;
        if self.low && wants_low {
            // A cached event is not enough to trust silent playback forever:
            // a failed or newly positive getter restores NORMAL this time.
            if view.quiet() {
                return;
            }
            wants_low = false;
        }
        if !self.low && !wants_low && !self.legacy_requested {
            return;
        }
        match view.suspended() {
            Some(false) => self.legacy_requested = false,
            Some(true) => {
                // Leaving a previously suspended idle view alone is cheaper
                // than resuming it to apply a different best-effort hint.
                if protected && !self.low && view.resume() {
                    self.legacy_requested = false;
                }
                return;
            }
            // Do not guess that a missing/failed runtime is ready for a hint.
            None => return,
        }
        if self.low != wants_low && (!wants_low || view.quiet()) && view.hint(wants_low) {
            self.low = wants_low;
        }
    }
    pub(crate) fn normalize(&mut self, pending: bool, view: &mut impl View) {
        if self.low && !pending && view.suspended() == Some(false) && view.hint(false) {
            self.low = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Op {
        CheckSuspended,
        CheckAudio,
        Resume,
        TrySuspend,
        HintLow,
        HintNormal,
    }
    struct Fake {
        ops: Vec<Op>,
        suspended: Option<bool>,
        quiet: bool,
        accept: bool,
    }
    impl Default for Fake {
        fn default() -> Self {
            Self {
                ops: vec![],
                suspended: Some(false),
                quiet: true,
                accept: true,
            }
        }
    }
    impl View for Fake {
        fn suspended(&mut self) -> Option<bool> {
            self.ops.push(Op::CheckSuspended);
            self.suspended
        }
        fn resume(&mut self) -> bool {
            self.ops.push(Op::Resume);
            if self.accept {
                self.suspended = Some(false)
            }
            self.accept
        }
        fn try_suspend(&mut self) {
            self.ops.push(Op::TrySuspend);
        }
        fn quiet(&mut self) -> bool {
            self.ops.push(Op::CheckAudio);
            self.quiet
        }
        fn hint(&mut self, low: bool) -> bool {
            self.ops
                .push(if low { Op::HintLow } else { Op::HintNormal });
            self.accept
        }
    }
    #[test]
    fn never_hints_an_inflight_or_legacy_idle_view() {
        let mut p = Policy::default();
        let mut f = Fake::default();
        p.legacy(true, false, &mut f);
        p.game(true, true, false, &mut f);
        assert_eq!(f.ops, [Op::TrySuspend]);
        f.suspended = Some(true);
        p.game(false, true, false, &mut f);
        assert_eq!(f.ops, [Op::TrySuspend, Op::CheckSuspended]);
        p.game(false, false, true, &mut f);
        assert_eq!(
            f.ops,
            [
                Op::TrySuspend,
                Op::CheckSuspended,
                Op::CheckSuspended,
                Op::Resume
            ]
        );
        assert!(!p.low);
        p.game(false, true, false, &mut f);
        assert!(p.low);
        assert_eq!(
            &f.ops[4..],
            [Op::CheckSuspended, Op::CheckAudio, Op::HintLow]
        );
    }
    #[test]
    fn loss_of_eligibility_normalizes_and_failures_block_legacy_suspend() {
        let mut p = Policy::default();
        let mut f = Fake::default();
        p.game(false, true, false, &mut f);
        assert!(p.low);
        f.accept = false;
        p.normalize(false, &mut f);
        p.legacy(true, false, &mut f);
        assert!(p.low);
        assert!(!f.ops.contains(&Op::TrySuspend));
        f.accept = true;
        p.normalize(false, &mut f);
        assert!(!p.low);
        p.legacy(true, false, &mut f);
        assert_eq!(&f.ops[f.ops.len() - 2..], [Op::HintNormal, Op::TrySuspend]);
    }
    #[test]
    fn changed_native_visibility_or_audio_restores_even_if_model_is_late() {
        let mut p = Policy::default();
        let mut f = Fake::default();
        p.game(false, true, false, &mut f);
        assert!(p.low);
        // The WebView no longer certifies quiet, invisible eligibility.
        f.quiet = false;
        p.game(false, true, false, &mut f);
        assert!(!p.low);
        assert_eq!(f.ops.last(), Some(&Op::HintNormal));
    }
    #[test]
    fn unknown_playback_or_controller_state_and_failed_hresult_do_not_commit_low() {
        let mut p = Policy::default();
        let mut f = Fake {
            suspended: None,
            ..Fake::default()
        };
        p.game(false, true, false, &mut f);
        assert_eq!(f.ops, [Op::CheckSuspended]);
        f.suspended = Some(false);
        f.quiet = false;
        p.game(false, true, false, &mut f);
        assert!(!f.ops.contains(&Op::HintLow));
        f.quiet = true;
        f.accept = false;
        p.game(false, true, false, &mut f);
        assert!(!p.low);
        f.accept = true;
        p.game(false, true, false, &mut f);
        assert!(p.low);
        p.game(false, false, true, &mut f);
        assert_eq!(f.ops.last(), Some(&Op::HintNormal));
        assert!(!p.low);
    }
}
