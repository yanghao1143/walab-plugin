# LifecycleDemo data-product metadata

## sdk-lifecycle-ui-schema

- Author catalog product ID: `issue178_sdk_lifecycle_ui_schema`.
- Producer declaration: `issue178.sdk.lifecycle_demo.ui_schema.read.v1` in
  [`lifecycle-demo.metadata.json`](../examples/registry/lifecycle-demo.metadata.json).
- Actual producer: the existing `LifecycleDemo::render` called by the `init`
  lifecycle in `guest/src/lib.rs`; this document adds no guest implementation.
- Repository-local compatible structure fixture: [`ui-schema.contract.json`](../contracts/ui/ui-schema.contract.json).
- API and synthetic input: [`docs/api.md`](api.md).

The output is an in-memory `ui.schema.v1` form with root ID
`sdk-lifecycle-demo` and one input bound to `message`. Its initial data and
actions are empty. The enclosing run response has empty effects and errors.
It contains a UI description, not a persisted business dataset or a snapshot
of customer records. It has no new REST endpoint, storage identity, database
query or shared mutable state.

The author intends read-only consumption by the caller of the managed plugin
invocation, for inspection or rendering. It creates no publication, discovery,
installation or cross-tenant access right. Any reuse remains subject to the
existing invocation, installation and platform authorization boundaries; these
metadata words do not confer an effective grant. The synthetic catalog ID is
an author declaration, not a claim that this product is already registered.

The guest's manifest still declares no governed host capabilities. No host
call or persistence is needed to obtain this form. Source validation and
successful SDK builds do not replace Registry trust, source binding, review,
protected-build proof or the Runtime's actual byte/ABI verification.
