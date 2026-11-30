//! A fictional app makes Copilot its default chat engine. The setting is
//! process-wide, so this is the only test in the binary.

use std::path::Path;

use subspace_core::config::{self, ChatEngine, configure_default_chat_engine};

fn engine_of(json: &str) -> ChatEngine {
    config::parse(json, Path::new("/c/config.json"))
        .0
        .chat
        .engine
}

#[test]
fn product_default_applies_only_when_the_file_names_no_engine() {
    assert!(configure_default_chat_engine(ChatEngine::Copilot));
    assert!(!configure_default_chat_engine(ChatEngine::Pi));

    assert_eq!(engine_of("{}"), ChatEngine::Copilot);
    assert_eq!(engine_of(r#"{"chat":{}}"#), ChatEngine::Copilot);
    assert_eq!(engine_of(r#"{"chat":{"engine":"off"}}"#), ChatEngine::Off);
    assert_eq!(engine_of(r#"{"chat":{"engine":"pi"}}"#), ChatEngine::Pi);
}
