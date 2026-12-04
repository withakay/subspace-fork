//! Ordered SDK notifications and recovery from a lagged subscription.
use super::{Chat, ChatEvent, Env, Event, SessionEventResult, Transcript};
use crate::runtime::{bridge_event, canvas, startup::publish_history};
use github_copilot_sdk::subscription::RecvErrorKind;
use github_copilot_sdk::types::SessionEvent;
use std::time::Instant;

impl Chat {
    /// Handles one SDK event and shares the chat's state with the watchdog.
    pub(in crate::runtime) async fn receive(
        &mut self,
        env: &Env<'_>,
        event: SessionEventResult,
    ) -> Result<(), String> {
        self.reconcile(env);
        let result = self.receive_now(env, event).await;
        self.publish(env);
        result
    }

    async fn receive_now(
        &mut self,
        env: &Env<'_>,
        event: SessionEventResult,
    ) -> Result<(), String> {
        match event {
            Ok(event) => self.received_event(env, event).await,
            Err(error) if matches!(error.kind(), RecvErrorKind::Lagged(_)) => {
                self.recover_stream(env).await
            }
            Err(_) => {
                self.stream_closed(env).await;
                Ok(())
            }
        }
    }

    async fn received_event(&mut self, env: &Env<'_>, event: SessionEvent) -> Result<(), String> {
        let value =
            serde_json::to_value(event).map_err(|_| "Cannot decode Copilot event.".to_string())?;
        self.last_event = Instant::now();
        self.turn.observe(&value);
        if value["type"] == "user.message"
            && let Some(id) = value["id"].as_str()
        {
            env.events
                .push(Event::of(
                    self.id,
                    ChatEvent::CanvasUserMessage(id.to_owned()),
                ))
                .await;
        }
        canvas::publish_opened(self.id, &value, env.events).await;
        if !self.admit(env, value["type"].as_str().unwrap_or_default()) {
            return Ok(());
        }
        let failed = value["type"] == "session.error";
        let ended = failed || value["type"] == "session.idle";
        let failure = self.session_failed(env, failed, &value["data"]).await;
        self.busy &= !ended;
        bridge_event(self.id, &value, &mut self.transcript, env.events).await;
        self.recheck_policy(failed).await;
        if ended {
            self.end_turn(failure);
            self.apply_held(env).await;
        }
        Ok(())
    }

    async fn recover_stream(&mut self, env: &Env<'_>) -> Result<(), String> {
        self.abort(env).await?;
        env.events.canvases.clear(self.id);
        publish_history(&self.session, self.id, env.events).await?;
        canvas::restore(&self.session, self.id, env.events).await;
        self.transcript = Transcript::default();
        self.busy = false;
        env.events.push(Event::of(self.id, ChatEvent::Error("Copilot's event stream fell behind. The turn was stopped and SDK history was restored.".into()))).await;
        env.events
            .push(Event::of(self.id, ChatEvent::TurnDone))
            .await;
        self.apply_held(env).await;
        Ok(())
    }
}
