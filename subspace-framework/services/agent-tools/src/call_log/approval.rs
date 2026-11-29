//! Observe the existing decision without changing the preview or approval contract.

use crate::{Approval, Invocation};
use async_trait::async_trait;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

struct ObservedApproval {
    inner: Arc<dyn Approval>,
    refused: Arc<AtomicBool>,
}

pub(super) fn observe(mut invocation: Invocation) -> (Invocation, Arc<AtomicBool>) {
    let refused = Arc::new(AtomicBool::new(false));
    invocation.approval = Arc::new(ObservedApproval {
        inner: invocation.approval,
        refused: refused.clone(),
    });
    (invocation, refused)
}

impl ObservedApproval {
    fn observed(&self, result: Result<bool, String>) -> Result<bool, String> {
        if matches!(result, Ok(false)) {
            self.refused.store(true, Ordering::Relaxed);
        }
        result
    }
}

#[async_trait]
impl Approval for ObservedApproval {
    async fn approve(&self, summary: String) -> Result<bool, String> {
        self.observed(self.inner.approve(summary).await)
    }

    async fn approve_in_app(&self, summary: String) -> Result<bool, String> {
        self.observed(self.inner.approve_in_app(summary).await)
    }
}

pub(super) fn outcome(outcome: super::Outcome, refused: &AtomicBool) -> super::Outcome {
    if refused.load(Ordering::Relaxed) {
        super::Outcome::Refused
    } else {
        outcome
    }
}
