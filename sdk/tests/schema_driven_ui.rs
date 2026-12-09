use sdk_rust_wasm_plugin::{
    merge_data, parse_json_value, require_object, required_string, run_lifecycle_envelope, ui_bool,
    CapabilityPolicy, HostCallProxy, PluginContext, PluginManifest, RenderParams, RunContext,
    RunInput, RunKind, SchemaDrivenPlugin, SelectOption, TableColumn, UiAction, UiComponent,
    UiEvent, UiEventKind, UiSchema, UiUpdate, HOST_PROXY_VIA,
};
use serde_yaml::Value;

const MANIFEST: &str = r#"
manifest_schema_version: paas.plugin-manifest.v1
plugin_id: plg_schema_form
plugin_type: backend-wasm-plugin
version: 0.1.0
display_name: Schema Form Plugin
runtime:
  kind: wasm-component
  entry: paas:plugin@0.1.0#plugin.run
wit_package: paas:plugin@0.1.0
wit_world: plugin
capabilities:
  required:
    - asset.asset.read.v1
    - audit.record.v1
  optional: []
"#;

#[test]
fn local_ui_schema_contract_stub_is_json_and_matches_sdk_version() {
    let contract = parse_json_value(include_str!("../contracts/ui/ui-schema.contract.json"))
        .expect("local contract stub must parse as json-compatible data");

    assert_eq!(
        get_str(field(&contract, "title"), ""),
        "Repository-local compatible UI Schema contract stub"
    );
    assert_eq!(
        get_str(
            field(
                field(field(&contract, "properties"), "schema_version"),
                "const"
            ),
            ""
        ),
        "ui.schema.v1"
    );
}

#[test]
fn builds_schema_with_components_data_and_host_proxy_actions() {
    let schema = asset_filter_schema().unwrap();

    schema.validate_contract().unwrap();
    assert_eq!(schema.schema_version, "ui.schema.v1");
    assert_eq!(schema.actions[0].via, HOST_PROXY_VIA);
    assert_eq!(schema.actions[0].capability, "asset.asset.read.v1");

    let encoded = serde_yaml::to_value(&schema).unwrap();
    assert_eq!(get_str(field(&encoded, "root"), "type"), "form");
    assert_eq!(
        get_str(index(field(&encoded, "actions"), 0), "via"),
        "host-proxy"
    );
}

#[test]
fn host_call_proxy_denies_by_default_and_scopes_allowed_effects() {
    let manifest = PluginManifest::parse(MANIFEST).unwrap();
    let context = PluginContext::new("tenant-alpha", Some("site-01"), "trace-0001").unwrap();

    let denied = HostCallProxy::deny_all(&manifest, context.clone())
        .prepare_call("asset.asset.read.v1", v(r#"{"q":"pump"}"#), "load assets")
        .expect_err("default host proxy policy must deny");
    assert!(denied.message().contains("denied capability"));

    let proxy = HostCallProxy::with_policy(
        &manifest,
        CapabilityPolicy::allow_exact(["asset.asset.read.v1"]),
        context,
    );
    let effect = proxy
        .prepare_call("asset.asset.read.v1", v(r#"{"q":"pump"}"#), "load assets")
        .unwrap();

    assert_eq!(effect.via, "host-proxy");
    assert_eq!(effect.tenant_id, "tenant-alpha");
    assert_eq!(effect.site_id.as_deref(), Some("site-01"));
}

#[test]
fn run_envelope_maps_init_to_schema_and_event_to_validated_update() {
    let mut plugin = ExampleSchemaPlugin;
    let init = RunInput {
        kind: RunKind::Init,
        params: v("{}"),
        data: v(r#"{"query":"pump","enabled":true}"#),
        event: None,
        context: RunContext {
            tenant_id: "tenant-alpha".to_owned(),
            site_id: Some("site-01".to_owned()),
            trace_id: "trace-0001".to_owned(),
        },
    };

    let init_json = to_json(&init);
    let init_output =
        from_output(run_lifecycle_envelope(&mut plugin, init_json.as_bytes()).unwrap());

    assert_eq!(
        get_str(field(field(&init_output, "schema"), "schema_version"), ""),
        "ui.schema.v1"
    );
    assert!(get_bool(field(field(&init_output, "data"), "initialized")));

    let event = RunInput {
        kind: RunKind::Event,
        params: v("{}"),
        data: v(r#"{"query":"pump"}"#),
        event: Some(UiEvent {
            id: "evt-submit".to_owned(),
            kind: UiEventKind::Submit,
            action_id: Some("submit-filter".to_owned()),
            component_id: Some("asset-filter-form".to_owned()),
            payload: v("{}"),
        }),
        context: RunContext {
            tenant_id: "tenant-alpha".to_owned(),
            site_id: Some("site-01".to_owned()),
            trace_id: "trace-0001".to_owned(),
        },
    };

    let event_json = to_json(&event);
    let event_output =
        from_output(run_lifecycle_envelope(&mut plugin, event_json.as_bytes()).unwrap());

    assert_eq!(
        get_str(field(field(&event_output, "data"), "query"), ""),
        "pump"
    );
    assert_eq!(
        get_str(index(field(&event_output, "effects"), 0), "capability"),
        "audit.record.v1"
    );
    assert_eq!(
        get_str(index(field(&event_output, "effects"), 0), "via"),
        "host-proxy"
    );
}

#[test]
fn event_validation_rejects_invalid_data_before_effects() {
    let mut plugin = ExampleSchemaPlugin;
    let event = RunInput {
        kind: RunKind::Event,
        params: v("{}"),
        data: v(r#"{"query":""}"#),
        event: Some(UiEvent {
            id: "evt-submit".to_owned(),
            kind: UiEventKind::Submit,
            action_id: Some("submit-filter".to_owned()),
            component_id: Some("asset-filter-form".to_owned()),
            payload: v("{}"),
        }),
        context: RunContext {
            tenant_id: "tenant-alpha".to_owned(),
            site_id: Some("site-01".to_owned()),
            trace_id: "trace-0001".to_owned(),
        },
    };

    let event_json = to_json(&event);
    let error = run_lifecycle_envelope(&mut plugin, event_json.as_bytes())
        .expect_err("empty query must fail validation");

    assert!(error.contains("query must be a non-empty string"));
}

struct ExampleSchemaPlugin;

impl SchemaDrivenPlugin for ExampleSchemaPlugin {
    fn init(&mut self, _ctx: PluginContext) -> Result<UiUpdate, sdk_rust_wasm_plugin::SdkError> {
        Ok(UiUpdate::data(v(r#"{"initialized":true}"#)))
    }

    fn render(&self, _params: RenderParams) -> Result<UiSchema, sdk_rust_wasm_plugin::SdkError> {
        asset_filter_schema()
    }

    fn handle(
        &mut self,
        _event: UiEvent,
        data: Value,
    ) -> Result<UiUpdate, sdk_rust_wasm_plugin::SdkError> {
        let object = require_object(&data)?;
        let query = required_string(object, "query")?;
        let manifest = PluginManifest::parse(MANIFEST).unwrap();
        let context = PluginContext::new("tenant-alpha", Some("site-01"), "trace-0001").unwrap();
        let proxy = HostCallProxy::with_policy(
            &manifest,
            CapabilityPolicy::allow_exact(["audit.record.v1"]),
            context,
        );
        let effect = proxy.prepare_call(
            "audit.record.v1",
            v(&format!(
                r#"{{"action":"submit-filter","query":"{}"}}"#,
                query
            )),
            "audit schema-driven form submit",
        )?;

        Ok(UiUpdate::data(merge_data(data, "submitted", ui_bool(true))?).effect(effect))
    }
}

fn asset_filter_schema() -> Result<UiSchema, sdk_rust_wasm_plugin::SdkError> {
    UiSchema::new(UiComponent::form(
        "asset-filter-form",
        vec![
            UiComponent::input("query", "Search", "query")?,
            UiComponent::select(
                "status",
                "Status",
                "status",
                vec![
                    SelectOption::new("running", "Running")?,
                    SelectOption::new("stopped", "Stopped")?,
                ],
            )?,
            UiComponent::switch("enabled", "Enabled", "enabled")?,
            UiComponent::date("from", "From", "from")?,
            UiComponent::button("submit", "Submit", "submit-filter")?,
            UiComponent::table(
                "assets",
                "Assets",
                "assets",
                vec![
                    TableColumn::new("name", "Name", "name")?,
                    TableColumn::new("status", "Status", "status")?,
                ],
            )?,
        ],
    )?)
    .title("Asset Filter")?
    .data(v(
        r#"{"query":"","status":"running","enabled":true,"from":"2026-06-10","assets":[]}"#,
    ))
    .action(UiAction::host_proxy(
        "submit-filter",
        "asset.asset.read.v1",
    )?)
    .tap_validate()
}

trait ValidateSchema {
    fn tap_validate(self) -> Result<Self, sdk_rust_wasm_plugin::SdkError>
    where
        Self: Sized;
}

impl ValidateSchema for UiSchema {
    fn tap_validate(self) -> Result<Self, sdk_rust_wasm_plugin::SdkError> {
        self.validate_contract()?;
        Ok(self)
    }
}

fn v(input: &str) -> Value {
    parse_json_value(input).unwrap()
}

fn to_json<T: serde::Serialize>(value: &T) -> String {
    write_json_value(&serde_yaml::to_value(value).unwrap())
}

fn from_output(output: Vec<u8>) -> Value {
    parse_json_value(std::str::from_utf8(&output).unwrap()).unwrap()
}

fn field<'a>(value: &'a Value, field: &str) -> &'a Value {
    if field.is_empty() {
        return value;
    }
    value
        .as_mapping()
        .unwrap()
        .get(Value::String(field.to_owned()))
        .unwrap()
}

fn index(value: &Value, index: usize) -> &Value {
    &value.as_sequence().unwrap()[index]
}

fn get_str<'a>(value: &'a Value, field_name: &str) -> &'a str {
    let value = if field_name.is_empty() {
        value
    } else {
        field(value, field_name)
    };
    value.as_str().unwrap()
}

fn get_bool(value: &Value) -> bool {
    value.as_bool().unwrap()
}

fn write_json_value(value: &Value) -> String {
    match value {
        Value::Null => "null".to_owned(),
        Value::Bool(value) => value.to_string(),
        Value::Number(value) => value.to_string(),
        Value::String(value) => format!("\"{}\"", value.replace('"', "\\\"")),
        Value::Sequence(values) => {
            let values = values.iter().map(write_json_value).collect::<Vec<_>>();
            format!("[{}]", values.join(","))
        }
        Value::Mapping(values) => {
            let fields = values
                .iter()
                .map(|(key, value)| {
                    format!("\"{}\":{}", key.as_str().unwrap(), write_json_value(value))
                })
                .collect::<Vec<_>>();
            format!("{{{}}}", fields.join(","))
        }
        Value::Tagged(tagged) => write_json_value(&tagged.value),
    }
}
