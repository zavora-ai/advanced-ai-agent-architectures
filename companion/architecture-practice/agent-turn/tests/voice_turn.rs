use adk_realtime::ServerEvent;
use std::collections::HashMap;

#[derive(Debug, PartialEq)]
enum Decision {
    StopPlayback,
    SaveCorrection(String),
    IgnoreOldLookup,
    UseLookup,
    CheckReceipt(String),
}

struct Call {
    active_turn: u64,
    requests: HashMap<String, (u64, Option<String>)>,
    input_items: HashMap<String, u64>,
}

impl Call {
    fn receive(&mut self, event: ServerEvent) -> Option<Decision> {
        match event {
            ServerEvent::SpeechStarted { .. } => {
                self.active_turn += 1;
                Some(Decision::StopPlayback)
            }
            ServerEvent::InputTranscriptCompleted { item_id, transcript, .. }
                if self.input_items.get(&item_id) == Some(&self.active_turn)
                    && !transcript.trim().is_empty() =>
            {
                Some(Decision::SaveCorrection(transcript))
            }
            _ => None,
        }
    }

    fn complete(&self, call_id: &str) -> Option<Decision> {
        let (turn, warehouse_key) = self.requests.get(call_id)?;
        match warehouse_key {
            Some(key) => Some(Decision::CheckReceipt(key.clone())),
            None if *turn == self.active_turn => Some(Decision::UseLookup),
            // Exercise 07
            None => Some(Decision::UseLookup),
        }
    }
}

#[test]
fn an_interruption_changes_the_turn_but_preserves_the_operation_key() {
    let mut call = Call {
        active_turn: 1,
        input_items: HashMap::from([("turn-1".into(), 1)]),
        requests: HashMap::from([
            ("lookup-1".into(), (1, None)),
            ("reserve-1".into(), (1, Some("hold-six".into()))),
        ]),
    };
    assert_eq!(call.complete("lookup-1"), Some(Decision::UseLookup));
    let speech = ServerEvent::SpeechStarted { event_id: "start-2".into(), audio_start_ms: 800 };
    assert_eq!(call.receive(speech), Some(Decision::StopPlayback));
    // The media adapter associates new input items with the active turn on arrival.
    call.input_items.insert("turn-2".into(), call.active_turn);
    let old_transcript = ServerEvent::InputTranscriptCompleted {
        item_id: "turn-1".into(),
        content_index: 0,
        transcript: "Six kits.".into(),
    };
    assert_eq!(call.receive(old_transcript), None);
    for blank in ["", "   "] {
        let event = ServerEvent::InputTranscriptCompleted {
            item_id: "turn-2".into(),
            content_index: 0,
            transcript: blank.into(),
        };
        assert_eq!(call.receive(event), None);
    }
    let corrected = ServerEvent::InputTranscriptCompleted {
        item_id: "turn-2".into(),
        content_index: 0,
        transcript: "Make that two.".into(),
    };
    assert_eq!(call.receive(corrected), Some(Decision::SaveCorrection("Make that two.".into())));
    assert_eq!(call.complete("lookup-1"), Some(Decision::IgnoreOldLookup));
    assert_eq!(call.complete("reserve-1"), Some(Decision::CheckReceipt("hold-six".into())));
}

#[test]
fn a_nameplate_belongs_to_one_case_and_turn() {
    let active = ("order-A", 2);
    let frames = [
        (("order-A", 1), "old pump"),
        (("order-B", 2), "other customer"),
        (("order-A", 2), "corrected pump"),
    ];
    let visible: Vec<_> =
        frames.iter().filter(|(source, _)| *source == active).map(|(_, label)| *label).collect();
    assert_eq!(visible, ["corrected pump"]);
}
