use serde_json::{Map, json};
use yckr_core::behavior_unit::Unit;

struct CsharpPropertyEntries;

impl CsharpPropertyEntries {
    fn unit() -> Unit {
        Unit {
            name: "Proof".to_owned(),
            configuration: "ProofSettings".to_owned(),
            partition: "test".to_owned(),
            profiles: json!([]),
            properties: json!({ "tac.proof.mode": "strict", "yon.catalog.page.size": 20 }),
            cases: Vec::new(),
            inputs: Map::new(),
            mocks: Vec::new(),
        }
    }
}

#[test]
fn a_setting_key_loses_its_environment_and_stays_dotted() {
    let entries = yckr_core::csharp::property_entries(&CsharpPropertyEntries::unit());
    assert_eq!(
        entries,
        "[\"proof.mode\"] = \"strict\", [\"catalog.page.size\"] = \"20\", "
    );
}

#[test]
fn the_test_context_passes_the_key_the_runtime_reads() {
    let context = yckr_core::csharp::test_context(&CsharpPropertyEntries::unit());
    assert!(context.contains("[\"proof.mode\"] = \"strict\""));
}
