//! AY9: a Message to an Engine with no inbox is typed once the receiver is idle, never held for an
//! inbox, and waits for idle while the receiver works.

use contracts::Kind;
use serde_json::json;

use super::*;
use super::{agent, agent_node};

struct Fixed(Kind, bool);

#[async_trait::async_trait]
impl Module for Fixed {
    fn namespaces(&self) -> &'static [&'static str] {
        &["agent", "rail"]
    }

    async fn call(&self, _ctx: &Ctx, method: &str, _params: Value) -> Result<Value, RpcError> {
        if method != "rail.tree" {
            return Err(RpcError::method_not_found(method));
        }
        let mut node = agent_node("b", self.0);
        let door = node.door_mut().unwrap();
        door.status_revision = contracts::agent::Ordinal::parse("1");
        door.terminal_id = self.1.then(|| "t".to_owned());
        Ok(serde_json::to_value(vec![node]).unwrap())
    }
}

#[derive(Default)]
struct Typed(StdMutex<Vec<String>>);

#[async_trait::async_trait]
impl NoteInbox for Typed {
    async fn check(&self, _agent: &str) -> contracts::agent::Inbox {
        contracts::agent::Inbox::Missing
    }

    fn types_notes(&self, _agent: &str) -> bool {
        true
    }

    async fn type_note(&self, _agent: &str, text: &str) -> Result<(), String> {
        self.0.lock().unwrap().push(text.to_owned());
        Ok(())
    }

    fn write(
        &self,
        _agent: &str,
        _notes: &[agents::claude_code::inbox::Entry],
    ) -> Result<(), contracts::agent::Inbox> {
        panic!("an Engine with no inbox is never written an inbox entry");
    }
}

async fn send(kind: Kind) -> (Messages, Arc<Typed>, Message) {
    send_to(kind, true).await.unwrap()
}

async fn send_to(kind: Kind, terminal: bool) -> Result<(Messages, Arc<Typed>, Message), RpcError> {
    let dir = tempfile::tempdir().unwrap();
    let bus = Bus::new();
    let messages = Messages::open(
        dir.keep().as_path(),
        bus.clone(),
        Arc::new(Fixed(kind, terminal)),
    )
    .unwrap();
    let inbox = Arc::new(Typed::default());
    messages.set_inbox(inbox.clone());
    let ctx = Ctx {
        actor: agent("a"),
        bus,
        touches: Arc::new(Touches::in_memory().unwrap()),
    };
    let sent = json!({"to": "b", "kind": "note", "body": "hello"});
    let message = messages.call(&ctx, "message.send", sent).await?;
    let message: Message = serde_json::from_value(message).unwrap();
    for _ in 0..100 {
        if !inbox.0.lock().unwrap().is_empty() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    Ok((messages, inbox, message))
}

#[tokio::test]
async fn ay9_a_message_to_an_idle_agy_agent_is_typed_and_delivered() {
    let (messages, inbox, sent) = send(Kind::Idle).await;
    let typed = inbox.0.lock().unwrap().clone();
    assert_eq!(typed.len(), 1);
    assert!(typed[0].contains("hello"), "{typed:?}");
    let stored = messages.get_or_not_found(sent.id).unwrap();
    assert_eq!(stored.status, contracts::message::MessageStatus::Delivered);
}

#[tokio::test]
async fn ay9_a_message_to_a_working_agy_agent_waits_for_idle_not_for_an_inbox() {
    let (messages, inbox, sent) = send(Kind::Working).await;
    assert!(inbox.0.lock().unwrap().is_empty());
    let stored =
        crate::failure::with_waiting(&messages.inner, messages.get_or_not_found(sent.id).unwrap());
    assert_eq!(stored.status, contracts::message::MessageStatus::Pending);
    assert_eq!(
        stored.waiting.as_deref(),
        Some("the receiver is busy; written when it is idle")
    );
}

#[tokio::test]
async fn ay9_a_message_to_an_agy_agent_with_no_terminal_is_refused_with_its_cause() {
    let refused = send_to(Kind::Idle, false).await.err().unwrap();
    assert!(refused.message.contains("no Terminal"), "{refused:?}");
}
