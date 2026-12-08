use sdk_rust_wasm_plugin::{
    run_lifecycle_envelope, PluginContext, RenderParams, SchemaDrivenPlugin, SdkError, UiComponent,
    UiEvent, UiSchema, UiUpdate,
};
use serde_yaml::Value;

wit_bindgen::generate!({ path: "wit", world: "plugin" });

struct LifecycleDemo;

impl SchemaDrivenPlugin for LifecycleDemo {
    fn init(&mut self, _context: PluginContext) -> Result<UiUpdate, SdkError> {
        Ok(UiUpdate::empty())
    }

    fn render(&self, _params: RenderParams) -> Result<UiSchema, SdkError> {
        Ok(UiSchema::new(UiComponent::form(
            "sdk-lifecycle-demo",
            vec![UiComponent::input("message", "Message", "message")?],
        )?))
    }

    fn handle(&mut self, _event: UiEvent, data: Value) -> Result<UiUpdate, SdkError> {
        Ok(UiUpdate::data(data))
    }
}

struct GuestComponent;

impl Guest for GuestComponent {
    fn run(input: Vec<u8>) -> Result<Vec<u8>, String> {
        run_lifecycle_envelope(&mut LifecycleDemo, &input)
    }

    fn describe() -> String {
        r#"{"plugin_id":"plg_sdk_lifecycle_demo","name":"sdk-lifecycle-demo","version":"0.1.0","operations":["run"]}"#.to_owned()
    }
}

export!(GuestComponent);
