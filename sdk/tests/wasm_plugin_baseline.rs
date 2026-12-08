use std::fs;
use std::path::PathBuf;

use sdk_rust_wasm_plugin::{
    validate_wit_source, CapabilityDecision, CapabilityPolicy, CapabilityRequest, DenyReason,
    PluginManifest, PluginPackageLayout, SdkErrorCode, ALLOWED_WIT_WORLDS, WASM_ENTRYPOINT,
    WIT_PACKAGE, WIT_WORLD, WIT_WORLD_KEYVALUE,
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
    - config.read.v1
    - audit.write.v1
  optional: []
"#;

const ZERO_CAPABILITY_WASM_MANIFEST: &str = r#"
manifest_schema_version: paas.plugin-manifest.v1
plugin_id: plg_sdk_lifecycle_demo
plugin_type: backend-wasm-plugin
version: 0.1.0
display_name: SDK Lifecycle Demo
runtime:
  kind: wasm-component
  entry: paas:plugin@0.1.0#plugin.run
wit_package: paas:plugin@0.1.0
wit_world: plugin
capabilities:
  required: []
  optional: []
"#;

const WIT: &str = r#"
package paas:plugin@0.1.0;

world plugin {
  import host;

  export run: func(input: list<u8>) -> result<list<u8>, string>;

  export describe: func() -> string;
}
"#;

// Same shape as paas-contracts tests/fixtures/plugin/v1/manifest.sdk.fixture.json:
// the pinned manifest every wasm plugin must be able to produce/consume (LM-G7).
const CANONICAL_FIXTURE_MANIFEST: &str = r#"
manifest_schema_version: paas.plugin-manifest.v1
plugin_id: plg_base_data_dictionary
plugin_type: backend-wasm-plugin
version: 0.1.0
display_name: Data Dictionary
vendor_id: pub_platform
summary: Tenant-scoped base plugin for dictionary type, item, and active value lookup management.
supported_platform_versions: ">=0.1.0 <1.0.0"
offline_supported: false
runtime:
  kind: wasm-component
  entry: paas:plugin@0.1.0#plugin.run
  profile: small
  timeout_ms: 2000
  max_memory_mb: 128
wit_package: paas:plugin@0.1.0
wit_world: plugin
capabilities:
  required:
    - dictionary.type.read.v1
    - dictionary.type.write.v1
    - dictionary.item.read.v1
    - dictionary.item.write.v1
    - dictionary.value.read.v1
    - data-product.data-dictionary.write.v1
  optional: []
"#;

// Pre-LM-G1 manifest family: retired without a compatibility window.
const LEGACY_MANIFEST: &str = r#"
id: industrial.echo
name: Echo Plugin
version: 0.1.0
wit_package: industrial:plugin/echo
wit_world: platform
capabilities:
  - id: audit.write
    reason: emit plugin audit events
"#;

#[test]
fn parses_manifest_and_declared_capability_requests() {
    let manifest = PluginManifest::parse(MANIFEST).unwrap();

    assert_eq!(manifest.plugin_id(), "plg_echo");
    assert_eq!(manifest.plugin_type(), "backend-wasm-plugin");
    assert_eq!(manifest.display_name(), Some("Echo Plugin"));
    assert_eq!(manifest.version(), "0.1.0");
    assert_eq!(manifest.runtime_entry(), WASM_ENTRYPOINT);
    assert_eq!(manifest.wit_package(), WIT_PACKAGE);
    assert_eq!(manifest.wit_world(), WIT_WORLD);
    assert_eq!(manifest.capabilities().len(), 2);
    assert_eq!(manifest.capabilities()[0].capability_id, "config.read.v1");
    assert_eq!(manifest.capabilities()[0].reason, None);
}

#[test]
fn zero_capability_guest_stays_explicit_and_deny_by_default() {
    let manifest = PluginManifest::parse(ZERO_CAPABILITY_WASM_MANIFEST).unwrap();
    assert!(manifest.capabilities().is_empty());

    let request = CapabilityRequest::new("config.read.v1", "probe undeclared access").unwrap();
    let decision = CapabilityPolicy::allow_exact(["config.read.v1"]).evaluate(&manifest, &request);
    assert!(matches!(
        decision,
        CapabilityDecision::Deny(denial) if denial.reason == DenyReason::NotDeclared
    ));

    let missing_required = ZERO_CAPABILITY_WASM_MANIFEST.replace("  required: []\n", "");
    assert!(PluginManifest::parse(&missing_required).is_err());
    let missing_capabilities = ZERO_CAPABILITY_WASM_MANIFEST
        .replace("capabilities:\n  required: []\n  optional: []\n", "");
    assert!(PluginManifest::parse(&missing_capabilities).is_err());
}

#[test]
fn buildable_guest_has_a_publishable_package_layout() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("guest");
    let report = PluginPackageLayout::new(root).validate().unwrap();
    assert_eq!(report.manifest.plugin_id(), "plg_sdk_lifecycle_demo");
    assert!(report.manifest.capabilities().is_empty());
    assert_eq!(report.manifest.runtime_entry(), WASM_ENTRYPOINT);
}

#[test]
fn consumes_canonical_sdk_fixture_shape() {
    let manifest = PluginManifest::parse(CANONICAL_FIXTURE_MANIFEST).unwrap();

    assert_eq!(manifest.plugin_id(), "plg_base_data_dictionary");
    assert_eq!(manifest.capabilities().len(), 6);
    validate_wit_source(&manifest, WIT).unwrap();
}

#[test]
fn rejects_legacy_manifest_family_and_dead_wit_names() {
    let error = PluginManifest::parse(LEGACY_MANIFEST)
        .expect_err("legacy {id, name, capabilities:[{id,reason}]} family must be rejected");
    assert_eq!(error.code(), SdkErrorCode::InvalidManifest);

    let wrong_schema_version = MANIFEST.replace(
        "manifest_schema_version: paas.plugin-manifest.v1",
        "manifest_schema_version: paas.plugin-manifest.v0",
    );
    let error = PluginManifest::parse(&wrong_schema_version)
        .expect_err("unknown schema version must be rejected");
    assert_eq!(error.code(), SdkErrorCode::InvalidField);

    let dead_package = MANIFEST.replace("paas:plugin@0.1.0", "industrial:plugin/echo");
    let error =
        PluginManifest::parse(&dead_package).expect_err("dead WIT package name must be rejected");
    assert_eq!(error.code(), SdkErrorCode::InvalidField);
}

#[test]
fn capability_policy_denies_by_default_and_allows_exact_grants() {
    let manifest = PluginManifest::parse(MANIFEST).unwrap();
    let request = CapabilityRequest::new("config.read.v1", "load plugin config").unwrap();

    let denied = CapabilityPolicy::deny_all().evaluate(&manifest, &request);
    assert!(denied.is_denied());
    assert_eq!(denied.capability_id(), "config.read.v1");

    let allowed = CapabilityPolicy::allow_exact(["config.read.v1"]).evaluate(&manifest, &request);
    assert!(matches!(allowed, CapabilityDecision::Allow(_)));
}

#[test]
fn fixture_package_declared_capabilities_are_denied_without_host_grants() {
    let fixture_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("deny-default-plugin");
    let report = PluginPackageLayout::new(&fixture_root).validate().unwrap();
    let policy = CapabilityPolicy::deny_all();

    for declared in report.manifest.capabilities() {
        let decision = policy.evaluate(&report.manifest, declared);

        assert!(
            decision.is_denied(),
            "{} must require an explicit host grant",
            declared.capability_id
        );
        assert_eq!(decision.capability_id(), declared.capability_id);
    }
}

#[test]
fn rejects_forbidden_capability_requests() {
    let error = CapabilityRequest::new("secret.read_plaintext", "read cleartext secrets")
        .expect_err("forbidden capability must be rejected");

    assert_eq!(error.code(), SdkErrorCode::InvalidField);
}

#[test]
fn validates_wit_package_and_world_against_manifest() {
    let manifest = PluginManifest::parse(MANIFEST).unwrap();

    validate_wit_source(&manifest, WIT).unwrap();

    let error = validate_wit_source(&manifest, "package wrong:plugin;\nworld plugin {}")
        .expect_err("wrong package should fail");
    assert_eq!(error.code(), SdkErrorCode::InvalidWit);

    let error = validate_wit_source(&manifest, "package paas:plugin@0.1.0;\nworld platform {}")
        .expect_err("wrong world should fail");
    assert_eq!(error.code(), SdkErrorCode::InvalidWit);

    let error = validate_wit_source(
        &manifest,
        "package paas:plugin@0.1.0;\nworld plugin-keyvalue {}",
    )
    .expect_err("world plugin must not match world plugin-keyvalue prefix");
    assert_eq!(error.code(), SdkErrorCode::InvalidWit);

    let error = validate_wit_source(
        &manifest,
        "package paas:plugin@0.1.0;\n// world plugin {}\nworld plugin-keyvalue {}",
    )
    .expect_err("commented world plugin must not satisfy manifest");
    assert_eq!(error.code(), SdkErrorCode::InvalidWit);
}

#[test]
fn accepts_plugin_keyvalue_world_and_rejects_unknown_wit_world() {
    assert_eq!(ALLOWED_WIT_WORLDS, &[WIT_WORLD, WIT_WORLD_KEYVALUE]);

    let kv_manifest = MANIFEST.replace("wit_world: plugin", "wit_world: plugin-keyvalue");
    let manifest = PluginManifest::parse(&kv_manifest).expect("plugin-keyvalue must be accepted");
    assert_eq!(manifest.wit_world(), WIT_WORLD_KEYVALUE);
    assert_eq!(manifest.runtime_entry(), WASM_ENTRYPOINT);

    let unknown_world = MANIFEST.replace("wit_world: plugin", "wit_world: plugin-unknown");
    let error = PluginManifest::parse(&unknown_world).expect_err("unknown wit_world must fail");
    assert_eq!(error.code(), SdkErrorCode::InvalidField);
}

#[test]
fn guest_wit_is_synced_with_canonical_dual_world_and_keyvalue_deps() {
    let guest_root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("guest");
    let report = PluginPackageLayout::new(&guest_root).validate().unwrap();
    assert_eq!(report.manifest.wit_world(), WIT_WORLD);

    let wit_text = fs::read_to_string(&report.wit_world_path).unwrap();
    assert!(wit_text.contains("package paas:plugin@0.1.0;"));
    assert!(wit_text.contains("lake-summary:"));
    assert!(wit_text.contains("world plugin {"));
    assert!(wit_text.contains("world plugin-keyvalue {"));
    assert!(wit_text.contains("import wasi:keyvalue/store@0.2.0-draft;"));

    let kv_manifest =
        PluginManifest::parse(&MANIFEST.replace("wit_world: plugin", "wit_world: plugin-keyvalue"))
            .unwrap();
    validate_wit_source(&kv_manifest, &wit_text).unwrap();

    let deps_dir = guest_root.join("wit").join("deps").join("keyvalue");
    let store_wit = fs::read_to_string(deps_dir.join("store.wit")).unwrap();
    let world_wit = fs::read_to_string(deps_dir.join("world.wit")).unwrap();
    assert!(store_wit.contains("interface store {"));
    assert!(store_wit.contains("resource bucket {"));
    assert!(world_wit.contains("package wasi:keyvalue@0.2.0-draft;"));
    assert!(world_wit.contains("import store;"));
}

#[test]
fn validates_plugin_package_layout_from_files() {
    let root = temp_package_dir("valid");
    fs::create_dir_all(root.join("wit")).unwrap();
    fs::write(root.join("plugin-manifest.yaml"), MANIFEST).unwrap();
    fs::write(root.join("wit").join("world.wit"), WIT).unwrap();

    let report = PluginPackageLayout::new(&root).validate().unwrap();

    assert_eq!(report.manifest.plugin_id(), "plg_echo");
    assert_eq!(report.manifest_path, root.join("plugin-manifest.yaml"));
    assert_eq!(report.wit_world_path, root.join("wit").join("world.wit"));

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn rejects_layout_without_world_wit() {
    let root = temp_package_dir("missing-world");
    fs::create_dir_all(root.join("wit")).unwrap();
    fs::write(root.join("plugin-manifest.yaml"), MANIFEST).unwrap();

    let error = PluginPackageLayout::new(&root)
        .validate()
        .expect_err("missing world.wit should fail");

    assert_eq!(error.code(), SdkErrorCode::InvalidLayout);

    fs::remove_dir_all(root).unwrap();
}

fn temp_package_dir(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "sdk-rust-wasm-plugin-{name}-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&path);
    path
}
