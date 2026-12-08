# examples

`sample_plugin.rs` is a compile-time authoring example. It parses a manifest, builds a plugin context, requests an audit capability and evaluates it with an explicit test allow list.

`schema_driven_form.rs` demonstrates the schema-driven `run` envelope path for `init -> render`.

Run it through:

```powershell
cargo test --locked --all-targets
```

`guest/` is a buildable WASI Preview 2 component using the SDK lifecycle
envelope and the canonical `paas:plugin@0.1.0` WIT world. Its manifest uses an
explicit empty required capability list: the guest requests no governed host
capability. The `guest/required` CI job stores its `.wasm`, manifest, WIT,
SHA-256 digests and source commit as artifacts. The package layout is checked
by `tests/wasm_plugin_baseline.rs`. This build receipt does not establish that
plugin-runtime installed or consumed the component.

## LifecycleDemo Registry author metadata

`registry/lifecycle-demo.metadata.json` describes the existing guest for a
synthetic dev/test Registry registration. Read `../docs/api.md` and
`../docs/data-products.md#sdk-lifecycle-ui-schema` before using it. The catalog
capability describes only the transient `run/init` UI-schema output; it does
not add a host request or confer an effective grant. The guest manifest and
Wasm behavior stay unchanged. Registration, source proof, review, publication,
installation and execution require their existing managed paths.
