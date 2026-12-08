use sdk_rust_wasm_plugin::{
    parse_json_value, run_lifecycle_envelope, PluginContext, RenderParams, RunContext, RunInput,
    RunKind, SchemaDrivenPlugin, SelectOption, UiComponent, UiSchema, UiUpdate,
};
use serde_yaml::Value;

struct AssetFilterPlugin;

impl SchemaDrivenPlugin for AssetFilterPlugin {
    fn init(&mut self, _ctx: PluginContext) -> Result<UiUpdate, sdk_rust_wasm_plugin::SdkError> {
        Ok(UiUpdate::data(v(
            r#"{"query":"","status":"running","enabled":true}"#,
        )))
    }

    fn render(&self, _params: RenderParams) -> Result<UiSchema, sdk_rust_wasm_plugin::SdkError> {
        Ok(UiSchema::new(UiComponent::form(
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
                UiComponent::button("submit", "Submit", "submit-filter")?,
            ],
        )?)
        .title("Asset Filter")?
        .data(v(r#"{"query":"","status":"running","enabled":true}"#)))
    }

    fn handle(
        &mut self,
        _event: sdk_rust_wasm_plugin::UiEvent,
        data: Value,
    ) -> Result<UiUpdate, sdk_rust_wasm_plugin::SdkError> {
        Ok(UiUpdate::data(data))
    }
}

fn main() {
    let mut plugin = AssetFilterPlugin;
    let input = RunInput {
        kind: RunKind::Init,
        params: v("{}"),
        data: v("{}"),
        event: None,
        context: RunContext {
            tenant_id: "tenant-alpha".to_owned(),
            site_id: Some("site-01".to_owned()),
            trace_id: "trace-example".to_owned(),
        },
    };

    let input = write_json_value(&serde_yaml::to_value(input).unwrap());
    let output = run_lifecycle_envelope(&mut plugin, input.as_bytes()).unwrap();
    assert!(std::str::from_utf8(&output)
        .unwrap()
        .contains("\"schema_version\":\"ui.schema.v1\""));
}

fn v(input: &str) -> Value {
    parse_json_value(input).unwrap()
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
