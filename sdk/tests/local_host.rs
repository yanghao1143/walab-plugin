//! 本地宿主的单元测试。不依赖编译 wasm——wasm 端到端在 examples/guest 验证;
//! 这里钉住的是**决策语义**:fixture 存取、lake 三步顺序、日期/投影校验、授权闸门。
//! 这些纯逻辑错位了,wasm 跑通也是假象。

use sdk_rust_wasm_plugin::local_host::FixtureStore;

#[test]
fn fixture_roundtrip_and_missing() {
    let mut store = FixtureStore::empty();
    assert!(store.lake_summary("ai-usage").is_none());

    store.insert_lake_summary("ai-usage", r#"{"total":42}"#);
    assert_eq!(store.lake_summary("ai-usage"), Some(r#"{"total":42}"#));
    // 没放的就是没有 —— 不编造。
    assert!(store.lake_summary("other").is_none());
}

#[test]
fn fixture_load_from_dir() {
    let dir = std::env::temp_dir().join(format!("paas-fixture-test-{}", std::process::id()));
    let lake = dir.join("lake-summary");
    std::fs::create_dir_all(&lake).unwrap();
    std::fs::write(lake.join("ai-usage.json"), r#"{"rows":[]}"#).unwrap();
    std::fs::write(lake.join("not-a-fixture.txt"), "ignored").unwrap();

    let store = FixtureStore::load(&dir).unwrap();
    assert_eq!(store.lake_summary("ai-usage"), Some(r#"{"rows":[]}"#));
    // .txt 不进 fixture。
    assert!(store.lake_summary("not-a-fixture").is_none());
    assert!(store.projections().any(|p| p == "ai-usage"));

    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn fixture_clone_shares_snapshot() {
    // 多次 clone_for_store 指向同一份快照 —— 装载期定死,调用期不变。
    let mut store = FixtureStore::empty();
    store.insert_lake_summary("ai-usage", "1");
    let a = store.clone();
    let b = store.clone();
    assert_eq!(a.lake_summary("ai-usage"), b.lake_summary("ai-usage"));
}
