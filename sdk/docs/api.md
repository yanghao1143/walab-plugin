# SDK Lifecycle Demo API (0.1.0)

This document describes the existing `plg_sdk_lifecycle_demo` guest in
`guest/src/lib.rs`. The Wasm package is `paas:plugin@0.1.0`, world `plugin`.
`run` takes UTF-8 JSON bytes and returns `result<list<u8>, string>`;
`describe` returns the guest's plugin ID, version and supported operation.
This is a plugin ABI, not an HTTP route or an authorization claim.

## Initialize and obtain the form

Pass this synthetic dev/test input to the existing `run` export:

```json
{
  "kind": "init",
  "params": {},
  "data": {},
  "context": {
    "tenant_id": "issue178-sdk-demo",
    "site_id": "issue178-sdk-demo-site",
    "trace_id": "issue178-sdk-demo-init"
  }
}
```

`context` is payload validated by the SDK. It does not select a tenant,
impersonate a human, replace the verified installation context or grant access.
The caller must separately use the platform's managed installed-plugin path.

The existing lifecycle first calls `init`, which returns an empty update,
then `render`, which builds a single message-input form. Successful JSON output
contains:

- `schema.schema_version`: `ui.schema.v1`.
- `schema.root.id`: `sdk-lifecycle-demo` and `schema.root.type`: `form`.
- One input child with ID and binding `message`, label `Message`.
- Empty `schema.data`, `schema.actions`, `effects` and `errors`.
- No top-level `data` value for this init response.

See [the UI-schema output description](data-products.md#sdk-lifecycle-ui-schema)
and the existing repository-local compatibility fixture in
[`contracts/ui/ui-schema.contract.json`](../contracts/ui/ui-schema.contract.json).
The compatibility fixture is not a new platform contract authority.
These are source-derived expectations, not a claim that this component has
already been published, installed or invoked in a live environment.

Malformed UTF-8, an invalid lifecycle envelope or an invalid SDK context returns
an error string. The existing `event` path requires an event and returns caller
input data through `handle`; it adds no business persistence or host effect.

## Metadata and authority

[`examples/registry/lifecycle-demo.metadata.json`](../examples/registry/lifecycle-demo.metadata.json)
is a synthetic dev/test author's Registry catalog declaration. Its read-only
capability describes obtaining the transient UI schema from `run/init`; it is
separate from the guest manifest's governed host capability requests.
The manifest's required and optional lists remain empty. Metadata is requested
catalog state, not an effective grant, a review decision, a signature, protected
build proof or permission to execute. Effective authorization remains with the
platform's existing capability and installation controls.

The guest does not author host calls, database/network access, durable writes,
model calls, wallet actions or changes to roles, licenses or quotas. No backend
API or storage resource is created by the described output.
