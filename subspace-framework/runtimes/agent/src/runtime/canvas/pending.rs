//! Compiled provider results waiting for the ordered SDK notification.
use crate::ChatId;
use crate::canvas::{Canvas, MAX_CANVAS_HISTORY};
use crate::runtime::lock;
use serde_json::Value;
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};

type Opens = HashMap<(ChatId, String), VecDeque<(Value, Arc<Canvas>)>>;

#[derive(Default)]
pub(in crate::runtime) struct PendingOpens {
    items: Mutex<Opens>,
}

impl PendingOpens {
    pub(in crate::runtime) fn push(&self, chat: ChatId, input: Value, canvas: Arc<Canvas>) -> bool {
        let mut pending = lock(&self.items);
        if pending
            .iter()
            .filter(|((id, _), _)| *id == chat)
            .map(|(_, queue)| queue.len())
            .sum::<usize>()
            >= MAX_CANVAS_HISTORY
        {
            return false;
        }
        pending
            .entry((chat, canvas.id.clone()))
            .or_default()
            .push_back((input, canvas));
        true
    }

    pub(in crate::runtime) fn take(
        &self,
        chat: ChatId,
        id: &str,
        input: Option<&Value>,
    ) -> Option<Arc<Canvas>> {
        let mut pending = lock(&self.items);
        let key = (chat, id.to_owned());
        let queue = pending.get_mut(&key)?;
        let index = match input.filter(|input| !input.is_null()) {
            Some(input) => queue.iter().position(|(candidate, _)| candidate == input)?,
            None => 0,
        };
        let (_, canvas) = queue.remove(index)?;
        if queue.is_empty() {
            pending.remove(&key);
        }
        Some(canvas)
    }

    pub(in crate::runtime) fn clear(&self, chat: ChatId) {
        lock(&self.items).retain(|(id, _), _| *id != chat);
    }

    pub(in crate::runtime) fn discard(&self, chat: ChatId, id: &str) {
        lock(&self.items).remove(&(chat, id.to_owned()));
    }
}

#[cfg(test)]
mod tests {
    use super::PendingOpens;
    use crate::canvas::{Canvas, CanvasContent, CanvasKind, MAX_CANVAS_HISTORY};
    use serde_json::json;
    use std::sync::Arc;

    fn canvas(source: &str) -> Arc<Canvas> {
        Arc::new(Canvas {
            id: "shared".into(),
            turn: 0,
            kind: CanvasKind::Chart,
            title: "Chart".into(),
            caption: String::new(),
            opened_at: String::new(),
            source: source.into(),
            content: CanvasContent::Error(source.into()),
        })
    }

    #[test]
    fn provider_callbacks_wait_for_the_matching_ordered_notification() {
        let pending = PendingOpens::default();
        assert!(pending.push(1, json!({"source":"first"}), canvas("first")));
        assert!(pending.push(1, json!({"source":"second"}), canvas("second")));
        assert!(
            pending
                .take(1, "shared", Some(&json!({"source":"other"})))
                .is_none(),
            "an unrelated notification must not take a pending canvas"
        );
        assert_eq!(
            pending
                .take(1, "shared", Some(&json!({"source":"second"})))
                .unwrap()
                .source,
            "second"
        );
        assert_eq!(
            pending
                .take(1, "shared", Some(&json!({"source":"first"})))
                .unwrap()
                .source,
            "first"
        );
        assert!(pending.take(1, "shared", None).is_none());
    }

    #[test]
    fn pending_canvas_limit_and_cleanup_are_scoped_to_the_chat() {
        let pending = PendingOpens::default();
        for _ in 0..MAX_CANVAS_HISTORY {
            assert!(pending.push(1, json!(null), canvas("one")));
        }
        assert!(!pending.push(1, json!(null), canvas("over limit")));
        assert!(pending.push(2, json!(null), canvas("two")));
        pending.discard(1, "shared");
        assert!(pending.take(1, "shared", None).is_none());
        assert_eq!(pending.take(2, "shared", None).unwrap().source, "two");
        assert!(pending.push(1, json!(null), canvas("reopened")));
        assert!(pending.push(2, json!(null), canvas("kept")));
        pending.clear(1);
        assert!(pending.take(1, "shared", None).is_none());
        assert_eq!(pending.take(2, "shared", None).unwrap().source, "kept");
    }
}
