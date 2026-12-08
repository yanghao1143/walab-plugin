use std::collections::BTreeSet;
use std::error::Error;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

mod lifecycle;
// 本地宿主只在宿主(非 wasm32)目标编译 —— 插件 guest(wasm32-wasip2)不需要、
// 也不该看到 wasmtime 链。与 Cargo.toml 的 target cfg 依赖对应。
#[cfg(not(target_arch = "wasm32"))]
pub mod local_host;
mod ui_schema;

pub use lifecycle::{
    empty_json_object, merge_data, parse_json_value, require_object, required_string,
    run_lifecycle_envelope, ui_array, ui_bool, ui_object, ui_string, HostCallEffect, HostCallProxy,
    PluginError, RenderParams, RunContext, RunInput, RunKind, RunOutput, SchemaDrivenPlugin,
    UiEvent, UiEventKind, UiUpdate,
};
pub use ui_schema::{
    ButtonComponent, ButtonVariant, DateComponent, FormComponent, InputComponent, InputType,
    SelectComponent, SelectOption, SwitchComponent, TableColumn, TableComponent, UiAction,
    UiComponent, UiSchema, HOST_PROXY_VIA, UI_SCHEMA_VERSION,
};

pub const SDK_VERSION: &str = env!("CARGO_PKG_VERSION");
/// Canonical WIT package, single source: paas-contracts
/// `contracts/plugin/v1/plugin.wit` (paas-contracts#60, LM-G1). Breaking migration
/// from the retired `industrial:plugin` names, no compatibility window.
pub const WIT_PACKAGE: &str = "paas:plugin@0.1.0";
/// Canonical base world inside [`WIT_PACKAGE`].
pub const WIT_WORLD: &str = "plugin";
/// Canonical opt-in keyvalue world inside [`WIT_PACKAGE`] (`paas-issues#308` Gap #3).
pub const WIT_WORLD_KEYVALUE: &str = "plugin-keyvalue";
/// Canonical WIT worlds admitted by `paas.plugin-manifest.v1`.
pub const ALLOWED_WIT_WORLDS: &[&str] = &[WIT_WORLD, WIT_WORLD_KEYVALUE];
/// Canonical wasm-component entrypoint pinned by the manifest schema
/// (`runtime.entry` must equal this value for wasm-component plugins).
pub const WASM_ENTRYPOINT: &str = "paas:plugin@0.1.0#plugin.run";
/// Canonical manifest schema version, single source: paas-contracts
/// `contracts/plugin/v1/plugin-manifest.v1.schema.json`.
pub const MANIFEST_SCHEMA_VERSION: &str = "paas.plugin-manifest.v1";
pub const PLUGIN_MANIFEST_FILE: &str = "plugin-manifest.yaml";
pub const WIT_DIR: &str = "wit";
pub const WIT_WORLD_FILE: &str = "world.wit";

const MAX_FIELD_LEN: usize = 256;
// Historical SDK baseline deny-list. Single source of truth is the canonical
// taxonomy in paas-contracts `contracts/plugin/v1/capability-taxonomy.v1.yaml`
// (27-entry union, LM-G1); the contracts test
// `test_legacy_rust_forbidden_is_subset_of_union` pins this list as a subset.
const FORBIDDEN_CAPABILITIES: &[&str] = &[
    "prod.deploy",
    "secret.read_plaintext",
    "customer_data.read",
    "ot.command",
    "tax.submit",
    "license.issue",
    "license.revoke",
    "license.restore",
    "marketplace.refund",
    "settlement.adjust",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginContext {
    pub tenant_id: String,
    pub site_id: Option<String>,
    pub trace_id: String,
}

impl PluginContext {
    pub fn new(
        tenant_id: impl Into<String>,
        site_id: Option<impl Into<String>>,
        trace_id: impl Into<String>,
    ) -> Result<Self, SdkError> {
        let tenant_id = validate_identifier("tenant_id", tenant_id.into())?;
        let site_id = site_id
            .map(|value| validate_identifier("site_id", value.into()))
            .transpose()?;
        let trace_id = validate_identifier("trace_id", trace_id.into())?;

        Ok(Self {
            tenant_id,
            site_id,
            trace_id,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginManifest {
    plugin_id: String,
    plugin_type: String,
    display_name: Option<String>,
    version: String,
    runtime_entry: String,
    wit_package: String,
    wit_world: String,
    capabilities: Vec<CapabilityRequest>,
}

impl PluginManifest {
    pub fn parse(input: &str) -> Result<Self, SdkError> {
        let raw: RawPluginManifest = serde_yaml::from_str(input).map_err(|error| {
            SdkError::new(
                SdkErrorCode::InvalidManifest,
                // 清单 json/yaml 双认可(JSON 是 YAML 子集,serde_yaml 都能读),报错不锁死 yaml。
                format!("invalid plugin manifest: {error}"),
            )
        })?;

        if raw.manifest_schema_version != MANIFEST_SCHEMA_VERSION {
            return Err(SdkError::new(
                SdkErrorCode::InvalidField,
                format!(
                    "manifest_schema_version must be `{MANIFEST_SCHEMA_VERSION}`; legacy manifest families were retired without a compatibility window (paas-contracts#60)"
                ),
            ));
        }
        if raw.runtime.kind != "wasm-component" {
            return Err(SdkError::new(
                SdkErrorCode::InvalidField,
                "this SDK builds wasm-component plugins; runtime.kind must be `wasm-component`",
            ));
        }

        let plugin_id = validate_plugin_id(raw.plugin_id)?;
        let plugin_type = validate_non_empty("plugin_type", raw.plugin_type)?;
        let display_name = raw
            .display_name
            .map(|value| validate_non_empty("display_name", value))
            .transpose()?;
        let version = validate_version(raw.version)?;
        let runtime_entry = validate_non_empty("runtime.entry", raw.runtime.entry)?;
        if runtime_entry != WASM_ENTRYPOINT {
            return Err(SdkError::new(
                SdkErrorCode::InvalidField,
                format!("runtime.entry must be `{WASM_ENTRYPOINT}`"),
            ));
        }
        let wit_package = validate_wit_package(raw.wit_package.ok_or_else(|| {
            SdkError::new(
                SdkErrorCode::MissingField,
                "wasm-component manifest must declare wit_package",
            )
        })?)?;
        if wit_package != WIT_PACKAGE {
            return Err(SdkError::new(
                SdkErrorCode::InvalidField,
                format!("wit_package must be `{WIT_PACKAGE}`"),
            ));
        }
        let wit_world = validate_identifier(
            "wit_world",
            raw.wit_world.ok_or_else(|| {
                SdkError::new(
                    SdkErrorCode::MissingField,
                    "wasm-component manifest must declare wit_world",
                )
            })?,
        )?;
        if !ALLOWED_WIT_WORLDS.contains(&wit_world.as_str()) {
            return Err(SdkError::new(
                SdkErrorCode::InvalidField,
                format!("wit_world must be one of `{WIT_WORLD}` or `{WIT_WORLD_KEYVALUE}`"),
            ));
        }

        let mut capabilities = Vec::new();
        let mut seen = BTreeSet::new();
        for capability_id in raw
            .capabilities
            .required
            .into_iter()
            .chain(raw.capabilities.optional)
        {
            let request = CapabilityRequest::declared(capability_id)?;
            if !seen.insert(request.capability_id.clone()) {
                return Err(SdkError::new(
                    SdkErrorCode::InvalidField,
                    format!(
                        "capability `{}` is declared more than once",
                        request.capability_id
                    ),
                ));
            }
            capabilities.push(request);
        }

        Ok(Self {
            plugin_id,
            plugin_type,
            display_name,
            version,
            runtime_entry,
            wit_package,
            wit_world,
            capabilities,
        })
    }

    pub fn load(path: impl AsRef<Path>) -> Result<Self, SdkError> {
        let path = path.as_ref();
        let text = fs::read_to_string(path).map_err(|error| {
            SdkError::new(
                SdkErrorCode::Io,
                format!("failed to read {}: {error}", path.display()),
            )
        })?;
        Self::parse(&text)
    }

    pub fn plugin_id(&self) -> &str {
        &self.plugin_id
    }

    pub fn plugin_type(&self) -> &str {
        &self.plugin_type
    }

    pub fn display_name(&self) -> Option<&str> {
        self.display_name.as_deref()
    }

    pub fn version(&self) -> &str {
        &self.version
    }

    pub fn runtime_entry(&self) -> &str {
        &self.runtime_entry
    }

    pub fn wit_package(&self) -> &str {
        &self.wit_package
    }

    pub fn wit_world(&self) -> &str {
        &self.wit_world
    }

    pub fn capabilities(&self) -> &[CapabilityRequest] {
        &self.capabilities
    }
}

#[derive(Debug, Deserialize)]
struct RawPluginManifest {
    manifest_schema_version: String,
    plugin_id: String,
    plugin_type: String,
    version: String,
    #[serde(default)]
    display_name: Option<String>,
    runtime: RawPluginRuntime,
    #[serde(default)]
    wit_package: Option<String>,
    #[serde(default)]
    wit_world: Option<String>,
    capabilities: RawCapabilities,
}

#[derive(Debug, Deserialize)]
struct RawPluginRuntime {
    kind: String,
    entry: String,
}

#[derive(Debug, Deserialize)]
struct RawCapabilities {
    required: Vec<String>,
    #[serde(default)]
    optional: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CapabilityRequest {
    pub capability_id: String,
    /// Human justification. Runtime-originated requests carry one; manifest
    /// declarations in the canonical schema have no reason field, so they
    /// parse with `None`.
    pub reason: Option<String>,
}

impl CapabilityRequest {
    pub fn new(
        capability_id: impl Into<String>,
        reason: impl Into<String>,
    ) -> Result<Self, SdkError> {
        let capability_id = validate_capability_id(capability_id.into())?;
        let reason = validate_non_empty("reason", reason.into())?;

        Ok(Self {
            capability_id,
            reason: Some(reason),
        })
    }

    /// Capability declaration parsed from a canonical manifest: the schema
    /// carries bare ids, no per-entry reason.
    pub fn declared(capability_id: impl Into<String>) -> Result<Self, SdkError> {
        let capability_id = validate_capability_id(capability_id.into())?;

        Ok(Self {
            capability_id,
            reason: None,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CapabilityDecision {
    Allow(CapabilityGrant),
    Deny(CapabilityDenial),
}

impl CapabilityDecision {
    pub fn is_allowed(&self) -> bool {
        matches!(self, Self::Allow(_))
    }

    pub fn is_denied(&self) -> bool {
        matches!(self, Self::Deny(_))
    }

    pub fn capability_id(&self) -> &str {
        match self {
            Self::Allow(grant) => &grant.capability_id,
            Self::Deny(denial) => &denial.capability_id,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CapabilityGrant {
    pub capability_id: String,
    pub audit_reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CapabilityDenial {
    pub capability_id: String,
    pub reason: DenyReason,
    pub audit_hint: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DenyReason {
    NotDeclared,
    ForbiddenCapability,
    MissingGrant,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CapabilityPolicy {
    allowed: BTreeSet<String>,
}

impl CapabilityPolicy {
    pub fn deny_all() -> Self {
        Self {
            allowed: BTreeSet::new(),
        }
    }

    pub fn allow_exact(capabilities: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self {
            allowed: capabilities.into_iter().map(Into::into).collect(),
        }
    }

    pub fn evaluate(
        &self,
        manifest: &PluginManifest,
        request: &CapabilityRequest,
    ) -> CapabilityDecision {
        if FORBIDDEN_CAPABILITIES.contains(&request.capability_id.as_str()) {
            return deny(request, DenyReason::ForbiddenCapability);
        }

        let declared = manifest
            .capabilities()
            .iter()
            .any(|declared| declared.capability_id == request.capability_id);
        if !declared {
            return deny(request, DenyReason::NotDeclared);
        }

        if !self.allowed.contains(&request.capability_id) {
            return deny(request, DenyReason::MissingGrant);
        }

        CapabilityDecision::Allow(CapabilityGrant {
            capability_id: request.capability_id.clone(),
            audit_reason: request.reason.clone().unwrap_or_default(),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginPackageLayout {
    root: PathBuf,
}

impl PluginPackageLayout {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn manifest_path(&self) -> PathBuf {
        self.root.join(PLUGIN_MANIFEST_FILE)
    }

    pub fn wit_dir(&self) -> PathBuf {
        self.root.join(WIT_DIR)
    }

    pub fn wit_world_path(&self) -> PathBuf {
        self.wit_dir().join(WIT_WORLD_FILE)
    }

    pub fn validate(&self) -> Result<PackageLayoutReport, SdkError> {
        let manifest_path = self.manifest_path();
        let wit_world_path = self.wit_world_path();

        if !manifest_path.is_file() {
            return Err(SdkError::new(
                SdkErrorCode::InvalidLayout,
                format!(
                    "missing {PLUGIN_MANIFEST_FILE} at {}",
                    manifest_path.display()
                ),
            ));
        }

        if !self.wit_dir().is_dir() {
            return Err(SdkError::new(
                SdkErrorCode::InvalidLayout,
                format!(
                    "missing {WIT_DIR}/ directory at {}",
                    self.wit_dir().display()
                ),
            ));
        }

        if !wit_world_path.is_file() {
            return Err(SdkError::new(
                SdkErrorCode::InvalidLayout,
                format!(
                    "missing {WIT_DIR}/{WIT_WORLD_FILE} at {}",
                    wit_world_path.display()
                ),
            ));
        }

        let manifest = PluginManifest::load(&manifest_path)?;
        let wit_source = fs::read_to_string(&wit_world_path).map_err(|error| {
            SdkError::new(
                SdkErrorCode::Io,
                format!("failed to read {}: {error}", wit_world_path.display()),
            )
        })?;
        validate_wit_source(&manifest, &wit_source)?;

        Ok(PackageLayoutReport {
            manifest,
            manifest_path,
            wit_world_path,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageLayoutReport {
    pub manifest: PluginManifest,
    pub manifest_path: PathBuf,
    pub wit_world_path: PathBuf,
}

pub fn validate_wit_source(manifest: &PluginManifest, wit_source: &str) -> Result<(), SdkError> {
    let expected_package = format!("package {};", manifest.wit_package());
    if !wit_source.contains(&expected_package) {
        return Err(SdkError::new(
            SdkErrorCode::InvalidWit,
            format!("WIT source must declare `{expected_package}`"),
        ));
    }

    let expected_world = format!("world {}", manifest.wit_world());
    if !wit_declares_world(wit_source, manifest.wit_world()) {
        return Err(SdkError::new(
            SdkErrorCode::InvalidWit,
            format!("WIT source must declare `{expected_world}`"),
        ));
    }

    Ok(())
}

fn wit_declares_world(wit_source: &str, world: &str) -> bool {
    let prefix = format!("world {world}");
    wit_source.lines().any(|line| {
        let trimmed = line.trim_start();
        if trimmed.starts_with("//") {
            return false;
        }
        trimmed
            .strip_prefix(&prefix)
            .and_then(|after| after.chars().next())
            .is_some_and(|ch| ch.is_ascii_whitespace() || ch == '{')
    })
}

pub trait AuditClient {
    fn record(&self, action: &str, resource: &str);
}

pub trait EventClient {
    fn publish(&self, subject: &str, payload: &[u8]);
}

pub fn plugin_entry(input: &[u8]) -> Result<Vec<u8>, String> {
    Ok(input.to_vec())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SdkError {
    code: SdkErrorCode,
    message: String,
}

impl SdkError {
    pub fn new(code: SdkErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }

    pub fn code(&self) -> SdkErrorCode {
        self.code
    }

    pub fn message(&self) -> &str {
        &self.message
    }
}

impl fmt::Display for SdkError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{:?}: {}", self.code, self.message)
    }
}

impl Error for SdkError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SdkErrorCode {
    MissingField,
    InvalidField,
    InvalidManifest,
    InvalidLayout,
    InvalidWit,
    InvalidEnvelope,
    ContractViolation,
    PermissionDenied,
    Io,
}

impl SdkError {
    pub fn invalid_envelope(message: impl Into<String>) -> Self {
        Self::new(SdkErrorCode::InvalidEnvelope, message)
    }

    pub fn contract_violation(message: impl Into<String>) -> Self {
        Self::new(SdkErrorCode::ContractViolation, message)
    }
}

pub(crate) fn validate_identifier(field: &str, value: String) -> Result<String, SdkError> {
    let value = validate_non_empty(field, value)?;
    if value.len() > MAX_FIELD_LEN
        || !value
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.' | ':'))
    {
        return Err(SdkError::new(
            SdkErrorCode::InvalidField,
            format!("{field} contains unsupported characters"),
        ));
    }
    Ok(value)
}

pub(crate) fn validate_capability_id(value: String) -> Result<String, SdkError> {
    let value = validate_identifier("capability_id", value)?;
    if FORBIDDEN_CAPABILITIES.contains(&value.as_str()) {
        return Err(SdkError::new(
            SdkErrorCode::InvalidField,
            format!("capability `{value}` is outside the SDK baseline boundary"),
        ));
    }
    Ok(value)
}

pub(crate) fn validate_non_empty(field: &str, value: String) -> Result<String, SdkError> {
    let value = value.trim().to_owned();
    if value.is_empty() || value.len() > MAX_FIELD_LEN {
        return Err(SdkError::new(
            SdkErrorCode::InvalidField,
            format!("{field} must be non-empty and shorter than {MAX_FIELD_LEN} bytes"),
        ));
    }
    Ok(value)
}

fn validate_version(value: String) -> Result<String, SdkError> {
    let value = validate_non_empty("version", value)?;
    let parts: Vec<_> = value.split('.').collect();
    if parts.len() != 3 || !parts.iter().all(|part| part.parse::<u64>().is_ok()) {
        return Err(SdkError::new(
            SdkErrorCode::InvalidField,
            "version must use major.minor.patch numeric form",
        ));
    }
    Ok(value)
}

fn validate_wit_package(value: String) -> Result<String, SdkError> {
    let value = validate_non_empty("wit_package", value)?;
    let Some((namespace, package)) = value.split_once(':') else {
        return Err(SdkError::new(
            SdkErrorCode::InvalidField,
            "wit_package must use namespace:package form",
        ));
    };
    validate_identifier("wit_package namespace", namespace.to_owned())?;
    // The package part may carry an `@version` suffix: the canonical package
    // is `paas:plugin@0.1.0`.
    if package.is_empty()
        || package.len() > MAX_FIELD_LEN
        || !package
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.' | '/' | '@'))
    {
        return Err(SdkError::new(
            SdkErrorCode::InvalidField,
            "wit_package package contains unsupported characters",
        ));
    }
    Ok(value)
}

/// Canonical `plugin_id` grammar: `^plg_[a-z0-9_]+$`, max 64 bytes
/// (plugin-manifest.v1.schema.json).
fn validate_plugin_id(value: String) -> Result<String, SdkError> {
    let value = validate_non_empty("plugin_id", value)?;
    let suffix = value.strip_prefix("plg_").unwrap_or("");
    if value.len() > 64
        || suffix.is_empty()
        || !suffix
            .chars()
            .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '_')
    {
        return Err(SdkError::new(
            SdkErrorCode::InvalidField,
            "plugin_id must match `plg_[a-z0-9_]+` and be at most 64 bytes",
        ));
    }
    Ok(value)
}

fn deny(request: &CapabilityRequest, reason: DenyReason) -> CapabilityDecision {
    CapabilityDecision::Deny(CapabilityDenial {
        capability_id: request.capability_id.clone(),
        reason,
        audit_hint: format!(
            "capability `{}` was not granted by host policy",
            request.capability_id
        ),
    })
}
