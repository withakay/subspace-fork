use crate::{ChatMode, EntryKind, TranscriptEntry, TurnFailure, Usage, canvas};
use std::collections::HashMap;
use std::sync::Arc;

/// What happened in one open chat.
#[derive(Clone, Debug)]
pub enum ChatEvent {
    CanvasOpened(Arc<canvas::Canvas>),
    CanvasRemembered(Arc<canvas::Canvas>),
    CanvasRestored(Arc<canvas::Canvas>),
    CanvasClosed(String),
    /// A durable user message observed in the live SDK stream.
    CanvasUserMessage(String),
    /// Turn positions for transcript rows and the next live event.
    CanvasHistory {
        turn: u64,
        rows: HashMap<String, u64>,
    },
    Ready {
        session_id: String,
    },
    History(Vec<TranscriptEntry>),
    Entry(TranscriptEntry),
    Delta {
        kind: EntryKind,
        text: String,
    },
    TurnDone,
    /// The SDK accepted these exact draft images for delivery.
    AttachmentsAccepted(Vec<u64>),
    /// A notice for the chat, which ends no turn. A message refused while
    /// the chat runs no turn is followed by [`ChatEvent::TurnDone`].
    Error(String),
    /// A Copilot turn failed, or the runtime stopped or stopped answering.
    /// A [`ChatEvent::TurnDone`] follows when a turn was running.
    Failure(Box<TurnFailure>),
    SelectedModel {
        model: String,
        effort: Option<String>,
    },
    /// A model selected by the user and confirmed by the runtime.
    ModelConfirmed {
        model: String,
    },
    SelectedAgent(String),
    SelectedMode(ChatMode),
    Approval {
        request_id: String,
        summary: String,
    },
    Question {
        request_id: String,
        question: String,
        choices: Vec<String>,
    },
    Usage(Usage),
    Mode(bool),
    /// The chat's display name, from the SDK session name or its summary.
    Title(String),
}
