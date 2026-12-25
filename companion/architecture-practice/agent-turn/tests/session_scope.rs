use adk_session::{CreateRequest, GetRequest, InMemorySessionService, SessionService};
use serde_json::json;
use std::collections::HashMap;

#[tokio::test]
async fn a_previous_address_does_not_set_the_new_destination() -> anyhow::Result<()> {
    let sessions = InMemorySessionService::new();
    for (buyer, destination) in [("buyer-a", "West Yard"), ("buyer-b", "North Yard")] {
        sessions
            .create(CreateRequest {
                app_name: "spares".into(),
                user_id: buyer.into(),
                session_id: Some("last-order".into()),
                state: HashMap::from([("previous_destination".into(), json!(destination))]),
            })
            .await?;
    }
    let read = |buyer: &str| GetRequest {
        app_name: "spares".into(),
        user_id: buyer.into(),
        session_id: "last-order".into(),
        num_recent_events: None,
        after: None,
    };
    for (buyer, expected) in [("buyer-a", "West Yard"), ("buyer-b", "North Yard")] {
        let record = sessions.get(read(buyer)).await?;
        let place = |key: &str| match record.state().get(key) {
            Some(value) => value.as_str().unwrap_or("unreadable").to_string(),
            None => "not confirmed yet".to_string(),
        };
        println!("{buyer}: last order went to {}", place("previous_destination"));
        println!("{buyer}: this order goes to {}", place("confirmed_destination"));
        assert_eq!(record.state().get("previous_destination"), Some(json!(expected)));
        assert_eq!(record.state().get("confirmed_destination"), None);
    }
    assert!(sessions.get(read("buyer-c")).await.is_err());
    Ok(())
}
