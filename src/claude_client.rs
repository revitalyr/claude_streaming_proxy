
#[cfg(test)]
mod tests {
    use crate::claude_provider::{StreamEvent, DeltaContent};
    use crate::traits::Message;

    #[test]
    fn deserializes_content_block_delta() {
        let raw = r#"{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"Hello"}}"#;
        let event: StreamEvent = serde_json::from_str(raw).unwrap();
        match event {
            StreamEvent::ContentBlockDelta { delta } => {
                assert_eq!(delta.text.unwrap(), "Hello");
            }
            other => panic!("Unexpected variant: {other:?}"),
        }
    }

    #[test]
    fn deserializes_message_stop() {
        let raw = r#"{"type":"message_stop"}"#;
        let event: StreamEvent = serde_json::from_str(raw).unwrap();
        assert!(matches!(event, StreamEvent::MessageStop));
    }

    #[test]
    fn unknown_event_type_does_not_panic() {
        let raw = r#"{"type":"ping"}"#;
        let event: StreamEvent = serde_json::from_str(raw).unwrap();
        assert!(matches!(event, StreamEvent::Unknown));
    }

    #[test]
    fn message_serializes_correctly() {
        let msg = Message {
            role: "user".to_string(),
            content: "Hello".to_string(),
        };
        let json = serde_json::to_string(&msg).unwrap();
        assert!(json.contains("\"role\":\"user\""));
    }
}
