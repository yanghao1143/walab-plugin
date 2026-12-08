use sdk_rust_wasm_plugin::{
    CapabilityPolicy, CapabilityRequest, PluginContext, PluginManifest, WASM_ENTRYPOINT,
    WIT_PACKAGE, WIT_WORLD,
};

const MANIFEST: &str = r#"
manifest_schema_version: paas.plugin-manifest.v1
plugin_id: plg_echo
plugin_type: backend-wasm-plugin
version: 0.1.0
display_name: Echo Plugin
runtime:
  kind: wasm-component
  entry: paas:plugin@0.1.0#plugin.run
wit_package: paas:plugin@0.1.0
wit_world: plugin
capabilities:
  required:
    - audit.write.v1
  optional: []
"#;

fn main() {
    let manifest = PluginManifest::parse(MANIFEST).expect("sample manifest parses");
    let context = PluginContext::new("tenant-alpha", Some("site-01"), "trace-sample-0001")
        .expect("sample context is valid");
    let request =
        CapabilityRequest::new("audit.write.v1", "sample plugin asks host to audit output")
            .expect("sample capability request is valid");
    let decision = CapabilityPolicy::allow_exact(["audit.write.v1"]).evaluate(&manifest, &request);

    assert!(decision.is_allowed());
    assert_eq!(context.tenant_id, "tenant-alpha");
    assert_eq!(WIT_PACKAGE, "paas:plugin@0.1.0");
    assert_eq!(WIT_WORLD, "plugin");
    assert_eq!(manifest.runtime_entry(), WASM_ENTRYPOINT);
}
