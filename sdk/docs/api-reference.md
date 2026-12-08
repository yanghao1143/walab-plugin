# API Reference

## Manifest

- `PluginManifest::parse(text)` parses the canonical `paas.plugin-manifest.v1` manifest (wasm-component profile); legacy manifest families are rejected without a compatibility window (paas-contracts#60).
- `PluginManifest::load(path)` reads and parses `plugin-manifest.yaml`.
- `PluginPackageLayout::new(root).validate()` checks `plugin-manifest.yaml`, `wit/`, and `wit/world.wit`.
- `validate_wit_source(manifest, source)` checks `package <wit_package>;` and `world <wit_world>`.
- Pinned contract constants: `WIT_PACKAGE` (`paas:plugin@0.1.0`), `WIT_WORLD` (`plugin`), `WASM_ENTRYPOINT` (`paas:plugin@0.1.0#plugin.run`), `MANIFEST_SCHEMA_VERSION` (`paas.plugin-manifest.v1`).

## Capabilities

- `CapabilityRequest::new(id, reason)` builds a host capability request.
- `CapabilityRequest::declared(id)` models a manifest declaration (canonical schema carries bare ids, no per-entry reason).
- `CapabilityPolicy::deny_all()` models the default host-deny boundary.
- `CapabilityPolicy::allow_exact(ids)` models a test-only allow list for explicitly granted capabilities.
- `CapabilityDecision` returns `Allow` or `Deny` with an audit reason.

Forbidden capability IDs for production deploy, plaintext secrets, customer data, OT, tax, License and settlement actions are rejected by the SDK baseline.

Contract API reference is generated from platform-contracts.
