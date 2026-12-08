use serde::{Deserialize, Serialize};
use serde_yaml::{Mapping, Value};

use crate::{
    CapabilityDecision, CapabilityPolicy, CapabilityRequest, PluginContext, PluginManifest,
    SdkError, SdkErrorCode, UiSchema, HOST_PROXY_VIA,
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RunInput {
    pub kind: RunKind,
    #[serde(default = "empty_value_object")]
    pub params: Value,
    #[serde(default = "empty_value_object")]
    pub data: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub event: Option<UiEvent>,
    pub context: RunContext,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunKind {
    Init,
    Event,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunContext {
    pub tenant_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub site_id: Option<String>,
    pub trace_id: String,
}

impl TryFrom<RunContext> for PluginContext {
    type Error = SdkError;

    fn try_from(value: RunContext) -> Result<Self, Self::Error> {
        PluginContext::new(value.tenant_id, value.site_id, value.trace_id)
    }
}

impl From<&PluginContext> for RunContext {
    fn from(value: &PluginContext) -> Self {
        Self {
            tenant_id: value.tenant_id.clone(),
            site_id: value.site_id.clone(),
            trace_id: value.trace_id.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RenderParams {
    pub context: PluginContext,
    #[serde(default = "empty_value_object")]
    pub params: Value,
    #[serde(default = "empty_value_object")]
    pub data: Value,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UiEvent {
    pub id: String,
    pub kind: UiEventKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub action_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub component_id: Option<String>,
    #[serde(default = "empty_value_object")]
    pub payload: Value,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UiEventKind {
    Change,
    Click,
    Submit,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UiUpdate {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub new_schema: Option<UiSchema>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub new_data: Option<Value>,
    #[serde(default)]
    pub effects: Vec<HostCallEffect>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<PluginError>,
}

impl UiUpdate {
    pub fn empty() -> Self {
        Self {
            new_schema: None,
            new_data: None,
            effects: Vec::new(),
            error: None,
        }
    }

    pub fn schema(schema: UiSchema) -> Self {
        Self {
            new_schema: Some(schema),
            new_data: None,
            effects: Vec::new(),
            error: None,
        }
    }

    pub fn data(data: Value) -> Self {
        Self {
            new_schema: None,
            new_data: Some(data),
            effects: Vec::new(),
            error: None,
        }
    }

    pub fn effect(mut self, effect: HostCallEffect) -> Self {
        self.effects.push(effect);
        self
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RunOutput {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub schema: Option<UiSchema>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
    #[serde(default)]
    pub effects: Vec<HostCallEffect>,
    #[serde(default)]
    pub errors: Vec<PluginError>,
}

impl RunOutput {
    fn from_update(update: UiUpdate) -> Self {
        Self {
            schema: update.new_schema,
            data: update.new_data,
            effects: update.effects,
            errors: update.error.into_iter().collect(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PluginError {
    pub code: String,
    pub message: String,
}

impl From<SdkError> for PluginError {
    fn from(value: SdkError) -> Self {
        Self {
            code: format!("{:?}", value.code()),
            message: value.message().to_owned(),
        }
    }
}

pub trait SchemaDrivenPlugin {
    fn init(&mut self, ctx: PluginContext) -> Result<UiUpdate, SdkError>;

    fn render(&self, params: RenderParams) -> Result<UiSchema, SdkError>;

    fn handle(&mut self, event: UiEvent, data: Value) -> Result<UiUpdate, SdkError>;

    fn submit(&mut self, event: UiEvent, data: Value) -> Result<UiUpdate, SdkError> {
        self.handle(event, data)
    }
}

pub fn run_lifecycle_envelope<P: SchemaDrivenPlugin>(
    plugin: &mut P,
    input: &[u8],
) -> Result<Vec<u8>, String> {
    let input = std::str::from_utf8(input)
        .map_err(|error| format!("run envelope must be utf-8 json: {error}"))
        .and_then(|text| {
            serde_yaml::from_str::<RunInput>(text)
                .map_err(|error| format!("invalid run envelope json: {error}"))
        })?;
    let context =
        PluginContext::try_from(input.context.clone()).map_err(|error| error.to_string())?;

    let output = match input.kind {
        RunKind::Init => {
            let mut update = plugin
                .init(context.clone())
                .map_err(|error| error.to_string())?;
            if update.new_schema.is_none() {
                update.new_schema = Some(
                    plugin
                        .render(RenderParams {
                            context,
                            params: input.params,
                            data: input.data,
                        })
                        .map_err(|error| error.to_string())?,
                );
            }
            RunOutput::from_update(update)
        }
        RunKind::Event => {
            let event = input
                .event
                .ok_or_else(|| "event envelope requires event".to_owned())?;
            RunOutput::from_update(
                plugin
                    .handle(event, input.data)
                    .map_err(|error| error.to_string())?,
            )
        }
    };

    to_json_bytes(&output)
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HostCallEffect {
    pub capability: String,
    pub via: String,
    pub tenant_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub site_id: Option<String>,
    pub trace_id: String,
    #[serde(default = "empty_value_object")]
    pub payload: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub idempotency_key: Option<String>,
}

pub struct HostCallProxy<'a> {
    manifest: &'a PluginManifest,
    policy: CapabilityPolicy,
    context: PluginContext,
}

impl<'a> HostCallProxy<'a> {
    pub fn deny_all(manifest: &'a PluginManifest, context: PluginContext) -> Self {
        Self {
            manifest,
            policy: CapabilityPolicy::deny_all(),
            context,
        }
    }

    pub fn with_policy(
        manifest: &'a PluginManifest,
        policy: CapabilityPolicy,
        context: PluginContext,
    ) -> Self {
        Self {
            manifest,
            policy,
            context,
        }
    }

    pub fn prepare_call(
        &self,
        capability: impl Into<String>,
        payload: Value,
        reason: impl Into<String>,
    ) -> Result<HostCallEffect, SdkError> {
        self.prepare_call_with_idempotency_key(capability, payload, reason, None::<String>)
    }

    pub fn prepare_call_with_idempotency_key(
        &self,
        capability: impl Into<String>,
        payload: Value,
        reason: impl Into<String>,
        idempotency_key: Option<impl Into<String>>,
    ) -> Result<HostCallEffect, SdkError> {
        let request = CapabilityRequest::new(capability, reason)?;
        match self.policy.evaluate(self.manifest, &request) {
            CapabilityDecision::Allow(_) => Ok(HostCallEffect {
                capability: request.capability_id,
                via: HOST_PROXY_VIA.to_owned(),
                tenant_id: self.context.tenant_id.clone(),
                site_id: self.context.site_id.clone(),
                trace_id: self.context.trace_id.clone(),
                payload,
                idempotency_key: idempotency_key.map(Into::into),
            }),
            CapabilityDecision::Deny(denial) => Err(SdkError::new(
                SdkErrorCode::PermissionDenied,
                format!(
                    "host-call proxy denied capability `{}`: {:?}",
                    denial.capability_id, denial.reason
                ),
            )),
        }
    }
}

pub fn require_object(data: &Value) -> Result<&Mapping, SdkError> {
    data.as_mapping()
        .ok_or_else(|| SdkError::invalid_envelope("event data must be a JSON object"))
}

pub fn required_string<'a>(data: &'a Mapping, field: &str) -> Result<&'a str, SdkError> {
    data.get(Value::String(field.to_owned()))
        .and_then(Value::as_str)
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| SdkError::contract_violation(format!("{field} must be a non-empty string")))
}

pub fn merge_data(mut data: Value, field: &str, value: Value) -> Result<Value, SdkError> {
    let object = data
        .as_mapping_mut()
        .ok_or_else(|| SdkError::contract_violation("new_data must be a JSON object"))?;
    object.insert(Value::String(field.to_owned()), value);
    Ok(data)
}

pub fn empty_json_object() -> Value {
    empty_value_object()
}

pub fn ui_string(value: impl Into<String>) -> Value {
    Value::String(value.into())
}

pub fn ui_bool(value: bool) -> Value {
    Value::Bool(value)
}

pub fn ui_array(values: Vec<Value>) -> Value {
    Value::Sequence(values)
}

pub fn ui_object(fields: impl IntoIterator<Item = (impl Into<String>, Value)>) -> Value {
    let mut object = Mapping::new();
    for (key, value) in fields {
        object.insert(Value::String(key.into()), value);
    }
    Value::Mapping(object)
}

pub fn parse_json_value(input: &str) -> Result<Value, SdkError> {
    serde_yaml::from_str(input).map_err(|error| {
        SdkError::invalid_envelope(format!("invalid json-compatible value: {error}"))
    })
}

pub(crate) fn empty_value_object() -> Value {
    Value::Mapping(Mapping::new())
}

fn to_json_bytes<T: Serialize>(value: &T) -> Result<Vec<u8>, String> {
    let value = serde_yaml::to_value(value)
        .map_err(|error| format!("failed to encode run output value: {error}"))?;
    let mut output = String::new();
    write_json_value(&value, &mut output)?;
    Ok(output.into_bytes())
}

fn write_json_value(value: &Value, output: &mut String) -> Result<(), String> {
    match value {
        Value::Null => output.push_str("null"),
        Value::Bool(value) => output.push_str(if *value { "true" } else { "false" }),
        Value::Number(value) => output.push_str(&value.to_string()),
        Value::String(value) => write_json_string(value, output),
        Value::Sequence(values) => {
            output.push('[');
            for (index, value) in values.iter().enumerate() {
                if index > 0 {
                    output.push(',');
                }
                write_json_value(value, output)?;
            }
            output.push(']');
        }
        Value::Mapping(values) => {
            output.push('{');
            for (index, (key, value)) in values.iter().enumerate() {
                if index > 0 {
                    output.push(',');
                }
                let Some(key) = key.as_str() else {
                    return Err("json object key must be a string".to_owned());
                };
                write_json_string(key, output);
                output.push(':');
                write_json_value(value, output)?;
            }
            output.push('}');
        }
        Value::Tagged(tagged) => write_json_value(&tagged.value, output)?,
    }
    Ok(())
}

fn write_json_string(value: &str, output: &mut String) {
    output.push('"');
    for ch in value.chars() {
        match ch {
            '"' => output.push_str("\\\""),
            '\\' => output.push_str("\\\\"),
            '\n' => output.push_str("\\n"),
            '\r' => output.push_str("\\r"),
            '\t' => output.push_str("\\t"),
            ch if ch.is_control() => output.push_str(&format!("\\u{:04x}", ch as u32)),
            ch => output.push(ch),
        }
    }
    output.push('"');
}
