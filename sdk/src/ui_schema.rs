use serde::{Deserialize, Serialize};
use serde_yaml::{Mapping, Value};

use crate::{validate_capability_id, validate_identifier, validate_non_empty, SdkError};

pub const UI_SCHEMA_VERSION: &str = "ui.schema.v1";
pub const HOST_PROXY_VIA: &str = "host-proxy";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UiSchema {
    pub schema_version: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub root: UiComponent,
    #[serde(default = "empty_value_object")]
    pub data: Value,
    #[serde(default)]
    pub actions: Vec<UiAction>,
}

impl UiSchema {
    pub fn new(root: UiComponent) -> Self {
        Self {
            schema_version: UI_SCHEMA_VERSION.to_owned(),
            title: None,
            root,
            data: empty_value_object(),
            actions: Vec::new(),
        }
    }

    pub fn title(mut self, title: impl Into<String>) -> Result<Self, SdkError> {
        self.title = Some(validate_non_empty("title", title.into())?);
        Ok(self)
    }

    pub fn data(mut self, data: Value) -> Self {
        self.data = data;
        self
    }

    pub fn action(mut self, action: UiAction) -> Self {
        self.actions.push(action);
        self
    }

    pub fn validate_contract(&self) -> Result<(), SdkError> {
        if self.schema_version != UI_SCHEMA_VERSION {
            return Err(SdkError::contract_violation(format!(
                "ui schema version must be {UI_SCHEMA_VERSION}"
            )));
        }
        self.root.validate()?;
        for action in &self.actions {
            action.validate()?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum UiComponent {
    Input(InputComponent),
    Select(SelectComponent),
    Switch(SwitchComponent),
    Date(DateComponent),
    Button(ButtonComponent),
    Table(TableComponent),
    Form(FormComponent),
}

impl UiComponent {
    pub fn input(
        id: impl Into<String>,
        label: impl Into<String>,
        binding: impl Into<String>,
    ) -> Result<Self, SdkError> {
        Ok(Self::Input(InputComponent {
            id: validate_identifier("component id", id.into())?,
            label: validate_non_empty("component label", label.into())?,
            binding: validate_binding(binding.into())?,
            input_type: InputType::Text,
            required: false,
            placeholder: None,
        }))
    }

    pub fn select(
        id: impl Into<String>,
        label: impl Into<String>,
        binding: impl Into<String>,
        options: Vec<SelectOption>,
    ) -> Result<Self, SdkError> {
        if options.is_empty() {
            return Err(SdkError::contract_violation(
                "select component must declare at least one option",
            ));
        }
        Ok(Self::Select(SelectComponent {
            id: validate_identifier("component id", id.into())?,
            label: validate_non_empty("component label", label.into())?,
            binding: validate_binding(binding.into())?,
            options,
            required: false,
        }))
    }

    pub fn switch(
        id: impl Into<String>,
        label: impl Into<String>,
        binding: impl Into<String>,
    ) -> Result<Self, SdkError> {
        Ok(Self::Switch(SwitchComponent {
            id: validate_identifier("component id", id.into())?,
            label: validate_non_empty("component label", label.into())?,
            binding: validate_binding(binding.into())?,
        }))
    }

    pub fn date(
        id: impl Into<String>,
        label: impl Into<String>,
        binding: impl Into<String>,
    ) -> Result<Self, SdkError> {
        Ok(Self::Date(DateComponent {
            id: validate_identifier("component id", id.into())?,
            label: validate_non_empty("component label", label.into())?,
            binding: validate_binding(binding.into())?,
            required: false,
        }))
    }

    pub fn button(
        id: impl Into<String>,
        label: impl Into<String>,
        action_id: impl Into<String>,
    ) -> Result<Self, SdkError> {
        Ok(Self::Button(ButtonComponent {
            id: validate_identifier("component id", id.into())?,
            label: validate_non_empty("component label", label.into())?,
            action_id: validate_identifier("action id", action_id.into())?,
            variant: ButtonVariant::Primary,
        }))
    }

    pub fn table(
        id: impl Into<String>,
        label: impl Into<String>,
        binding: impl Into<String>,
        columns: Vec<TableColumn>,
    ) -> Result<Self, SdkError> {
        if columns.is_empty() {
            return Err(SdkError::contract_violation(
                "table component must declare at least one column",
            ));
        }
        Ok(Self::Table(TableComponent {
            id: validate_identifier("component id", id.into())?,
            label: validate_non_empty("component label", label.into())?,
            binding: validate_binding(binding.into())?,
            columns,
        }))
    }

    pub fn form(id: impl Into<String>, children: Vec<UiComponent>) -> Result<Self, SdkError> {
        if children.is_empty() {
            return Err(SdkError::contract_violation(
                "form component must contain at least one child component",
            ));
        }
        Ok(Self::Form(FormComponent {
            id: validate_identifier("component id", id.into())?,
            children,
        }))
    }

    pub fn validate(&self) -> Result<(), SdkError> {
        match self {
            Self::Input(component) => {
                validate_identifier("component id", component.id.clone())?;
                validate_binding(component.binding.clone())?;
            }
            Self::Select(component) => {
                validate_identifier("component id", component.id.clone())?;
                validate_binding(component.binding.clone())?;
                if component.options.is_empty() {
                    return Err(SdkError::contract_violation(
                        "select component must declare at least one option",
                    ));
                }
            }
            Self::Switch(component) => {
                validate_identifier("component id", component.id.clone())?;
                validate_binding(component.binding.clone())?;
            }
            Self::Date(component) => {
                validate_identifier("component id", component.id.clone())?;
                validate_binding(component.binding.clone())?;
            }
            Self::Button(component) => {
                validate_identifier("component id", component.id.clone())?;
                validate_identifier("action id", component.action_id.clone())?;
            }
            Self::Table(component) => {
                validate_identifier("component id", component.id.clone())?;
                validate_binding(component.binding.clone())?;
                if component.columns.is_empty() {
                    return Err(SdkError::contract_violation(
                        "table component must declare at least one column",
                    ));
                }
            }
            Self::Form(component) => {
                validate_identifier("component id", component.id.clone())?;
                if component.children.is_empty() {
                    return Err(SdkError::contract_violation(
                        "form component must contain at least one child component",
                    ));
                }
                for child in &component.children {
                    child.validate()?;
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InputComponent {
    pub id: String,
    pub label: String,
    pub binding: String,
    pub input_type: InputType,
    pub required: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub placeholder: Option<String>,
}

impl InputComponent {
    pub fn input_type(mut self, input_type: InputType) -> Self {
        self.input_type = input_type;
        self
    }

    pub fn required(mut self) -> Self {
        self.required = true;
        self
    }

    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Result<Self, SdkError> {
        self.placeholder = Some(validate_non_empty("placeholder", placeholder.into())?);
        Ok(self)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InputType {
    Text,
    Number,
    TextArea,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelectComponent {
    pub id: String,
    pub label: String,
    pub binding: String,
    pub options: Vec<SelectOption>,
    pub required: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelectOption {
    pub value: String,
    pub label: String,
}

impl SelectOption {
    pub fn new(value: impl Into<String>, label: impl Into<String>) -> Result<Self, SdkError> {
        Ok(Self {
            value: validate_non_empty("option value", value.into())?,
            label: validate_non_empty("option label", label.into())?,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SwitchComponent {
    pub id: String,
    pub label: String,
    pub binding: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DateComponent {
    pub id: String,
    pub label: String,
    pub binding: String,
    pub required: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ButtonComponent {
    pub id: String,
    pub label: String,
    pub action_id: String,
    pub variant: ButtonVariant,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ButtonVariant {
    Primary,
    Secondary,
    Danger,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TableComponent {
    pub id: String,
    pub label: String,
    pub binding: String,
    pub columns: Vec<TableColumn>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TableColumn {
    pub id: String,
    pub label: String,
    pub binding: String,
}

impl TableColumn {
    pub fn new(
        id: impl Into<String>,
        label: impl Into<String>,
        binding: impl Into<String>,
    ) -> Result<Self, SdkError> {
        Ok(Self {
            id: validate_identifier("column id", id.into())?,
            label: validate_non_empty("column label", label.into())?,
            binding: validate_binding(binding.into())?,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FormComponent {
    pub id: String,
    pub children: Vec<UiComponent>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UiAction {
    pub id: String,
    pub capability: String,
    pub via: String,
    #[serde(default = "empty_value_object")]
    pub payload: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub idempotency_key: Option<String>,
}

impl UiAction {
    pub fn host_proxy(
        id: impl Into<String>,
        capability: impl Into<String>,
    ) -> Result<Self, SdkError> {
        Ok(Self {
            id: validate_identifier("action id", id.into())?,
            capability: validate_capability_id(capability.into())?,
            via: HOST_PROXY_VIA.to_owned(),
            payload: empty_value_object(),
            idempotency_key: None,
        })
    }

    pub fn payload(mut self, payload: Value) -> Self {
        self.payload = payload;
        self
    }

    pub fn idempotency_key(mut self, idempotency_key: impl Into<String>) -> Result<Self, SdkError> {
        self.idempotency_key = Some(validate_identifier(
            "idempotency key",
            idempotency_key.into(),
        )?);
        Ok(self)
    }

    pub fn validate(&self) -> Result<(), SdkError> {
        validate_identifier("action id", self.id.clone())?;
        validate_capability_id(self.capability.clone())?;
        if self.via != HOST_PROXY_VIA {
            return Err(SdkError::contract_violation(
                "ui action must use host-proxy transport",
            ));
        }
        Ok(())
    }
}

fn validate_binding(value: String) -> Result<String, SdkError> {
    let value = validate_non_empty("binding", value)?;
    if !value
        .chars()
        .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-' | '.'))
    {
        return Err(SdkError::contract_violation(
            "binding contains unsupported characters",
        ));
    }
    Ok(value)
}

pub fn empty_value_object() -> Value {
    Value::Mapping(Mapping::new())
}
