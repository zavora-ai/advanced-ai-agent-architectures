#![cfg(feature = "sdk-ui")]
use adk_surface::genui::{SurfaceDraft, Validator};

#[test]
fn procurement_drawing_passes_the_adk_validator_and_approval_impersonation_fails() {
    let mut drawing: SurfaceDraft =
        serde_json::from_str(include_str!("../fixtures/dock-form.json")).unwrap();
    let validator = Validator::forms();
    validator
        .validate(&drawing)
        .expect("valid purchasing input");
    drawing.components[2]["text"] = serde_json::json!("Allow once");
    assert!(validator.validate(&drawing).is_err());
}
