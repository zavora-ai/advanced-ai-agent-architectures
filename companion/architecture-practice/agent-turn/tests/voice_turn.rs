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
    let show = |event: &str, decision: Option<Decision>| {
        match &decision {
            Some(decision) => println!("{event:<44} -> {decision:?}"),
            None => println!("{event:<44} -> nothing to do"),
        }
        decision
    };
    let lookup = show("Turn 1: stock lookup finishes", call.complete("lookup-1"));
    assert_eq!(lookup, Some(Decision::UseLookup));
    let speech = ServerEvent::SpeechStarted { event_id: "start-2".into(), audio_start_ms: 800 };
    let interrupted = show("Turn 2: customer starts talking", call.receive(speech));
    assert_eq!(interrupted, Some(Decision::StopPlayback));
    // The media adapter associates new input items with the active turn on arrival.
    call.input_items.insert("turn-2".into(), call.active_turn);
    let words = |item: &str, transcript: &str| ServerEvent::InputTranscriptCompleted {
        item_id: item.into(),
        content_index: 0,
        transcript: transcript.into(),
    };
    let late =
        show("Turn 1: \"Six kits.\" arrives late", call.receive(words("turn-1", "Six kits.")));
    assert_eq!(late, None);
    for blank in ["", "   "] {
        assert_eq!(call.receive(words("turn-2", blank)), None);
    }
    let corrected =
        show("Turn 2: \"Make that two.\"", call.receive(words("turn-2", "Make that two.")));
    assert_eq!(corrected, Some(Decision::SaveCorrection("Make that two.".into())));
    let old = show("Turn 1: another stock lookup finishes", call.complete("lookup-1"));
    let reservation = show("Turn 1: reservation request finishes", call.complete("reserve-1"));
    assert_eq!(old, Some(Decision::IgnoreOldLookup));
    assert_eq!(reservation, Some(Decision::CheckReceipt("hold-six".into())));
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
