# Quickstart

Create a dev plugin package with:

```text
plugin-manifest.yaml
wit/world.wit
```

Minimal manifest (canonical `paas.plugin-manifest.v1`, single source: paas-contracts `contracts/plugin/v1/`):

```yaml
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
```

Minimal WIT (canonical `paas:plugin@0.1.0` world; `import host;` refers to the host interface defined by the canonical package in paas-contracts):

```wit
package paas:plugin@0.1.0;

world plugin {
  import host;

  export run: func(input: list<u8>) -> result<list<u8>, string>;

  export describe: func() -> string;
}
```

Use `PluginPackageLayout::new(path).validate()` to check the manifest and WIT declarations before packaging. Use `CapabilityPolicy::deny_all()` in tests to verify that plugin code does not assume host grants.

Compile the sample path with:

```powershell
cargo test --locked --all-targets
```

Use generated contract clients from platform-contracts only. Do not hand-edit generated contract code.
