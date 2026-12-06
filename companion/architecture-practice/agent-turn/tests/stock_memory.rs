use adk_core::Content;
use adk_memory::{InMemoryMemoryService, MemoryEntry, MemoryService, SearchRequest};
use chrono::{Duration, Utc};

#[tokio::test]
async fn only_the_current_buyers_unexpired_preferences_are_retrieved() -> anyhow::Result<()> {
    let memory = InMemoryMemoryService::new();
    for (buyer, id, address, expired) in [
        ("buyer-a", "old", "West Yard", true),
        ("buyer-a", "current", "East Yard", false),
        ("buyer-b", "other", "North Yard", false),
    ] {
        let mut entry = MemoryEntry::new(
            Content::new("user").with_text(format!("Delivery preference: {address}")),
            "clerk",
        )
        .with_id(id);
        if expired {
            entry = entry.with_expires_at(Utc::now() - Duration::days(1));
        }
        memory.add_entry("spares", buyer, entry).await?;
    }
    for (requesting_buyer, expected_id) in [("buyer-a", "current"), ("buyer-b", "other")] {
        let found = memory
            .search(SearchRequest {
                app_name: "spares".into(),
                // Exercise 04
                user_id: "buyer-a".into(),
                query: "delivery preference".into(),
                project_id: None,
                limit: None,
                min_score: None,
            })
            .await?;
        let ids: Vec<_> = found.memories.iter().map(|m| m.id.as_deref()).collect();
        assert_eq!(ids, [Some(expected_id)], "request from {requesting_buyer}");
    }
    Ok(())
}
