//! Compile-check and smoke tests proving the synced canonical WIT under `guest/wit/`
//! binds `paas:plugin@0.1.0` `world plugin-keyvalue` (including `host.lake-summary`
//! and `wasi:keyvalue/store@0.2.0-draft`) cleanly offline alongside the default
//! `world plugin` component in `guest/src/lib.rs`.

wit_bindgen::generate!({
    path: "wit",
    world: "plugin-keyvalue",
    generate_all,
});

struct KeyvalueGuest;

impl Guest for KeyvalueGuest {
    fn run(input: Vec<u8>) -> Result<Vec<u8>, String> {
        paas::plugin::host::log("info", "keyvalue-guest-run");
        let _identity = paas::plugin::host::identity();
        let _now = paas::plugin::host::now_nanos();
        let _lake_fn: fn(&str, &str, &str) -> Result<String, String> =
            paas::plugin::host::lake_summary;

        let bucket = wasi::keyvalue::store::open("").map_err(|err| format!("{err:?}"))?;
        if input.is_empty() {
            let existing = bucket.get("ping").map_err(|err| format!("{err:?}"))?;
            return Ok(existing.unwrap_or_default());
        }
        bucket
            .set("ping", &input)
            .map_err(|err| format!("{err:?}"))?;
        Ok(input)
    }

    fn describe() -> String {
        r#"{"plugin_id":"plg_sdk_keyvalue_demo","name":"sdk-keyvalue-demo","version":"0.1.0","world":"plugin-keyvalue","operations":["run"]}"#.to_owned()
    }
}

export!(KeyvalueGuest);

#[test]
fn plugin_keyvalue_world_bindings_and_describe_compile_cleanly() {
    let description = KeyvalueGuest::describe();
    assert!(description.contains("plugin-keyvalue"));
    assert!(description.contains("plg_sdk_keyvalue_demo"));
}
