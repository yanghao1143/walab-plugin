//! WALAB 键值便签示例插件:覆盖「数据读写 + 配置项 + 权限声明」的完整示例。
//!
//! 它实现 `plugin-keyvalue` 世界(基础宿主 import + wasi:keyvalue/store),导出
//! `run` / `describe` 两个入口,提供四个操作演示键值存储的增删查列:
//!
//! | op       | 行为 | 输入字段 |
//! |----------|------|----------|
//! | `add`    | 写一条便签(键自动生成) | `text` |
//! | `get`    | 读一条便签 | `key` |
//! | `list`   | 列出全部键 | — |
//! | `delete` | 删一条便签 | `key` |
//!
//! 数据读写走 `wasi:keyvalue/store`,这是插件在平台上持久化私有数据的当前途径。
//! 清单里用 `config_schema` 声明了两个非秘密配置项(桶标识、单条最大长度),
//! 演示配置声明的写法;运行时配置的实际读取是独立能力,本示例用默认值兜底。

wit_bindgen::generate!({
    path: "wit",
    world: "plugin-keyvalue",
    // wasi:keyvalue 是外部 WASI 接口,显式让 wit-bindgen 生成它的绑定,
    // 否则宏报错 "missing with mapping"(它默认只生成 paas:plugin 内的部分)。
    with: {
        "wasi:keyvalue/store@0.2.0-draft": generate,
    },
});

use serde::{Deserialize, Serialize};

use crate::paas::plugin::host;
use crate::wasi::keyvalue::store;

struct Plugin;

/// 键值桶标识。真实场景由配置项 `store_bucket` 覆盖;这里给一个稳定默认值。
/// 注:桶隔离由平台按「企业+插件」上下文保证,插件只操心逻辑键空间。
const DEFAULT_BUCKET: &str = "kv-notes";
/// 单条便签最大长度(字符),对应配置项 `max_note_len` 的默认兜底。
const DEFAULT_MAX_NOTE_LEN: usize = 280;

#[derive(Deserialize)]
struct Req {
    op: String,
    #[serde(default)]
    key: String,
    #[serde(default)]
    text: String,
}

#[derive(Serialize)]
struct Res {
    op: String,
    plugin: &'static str,
    ok: bool,
    result: serde_json::Value,
    elapsed_nanos: u64,
}

const PLUGIN_NAME: &str = "kv-notes-plugin";
const PLUGIN_VERSION: &str = env!("CARGO_PKG_VERSION");

/// 打开便签桶,把 keyvalue 错误翻成人可读字符串。
fn open_bucket() -> Result<store::Bucket, String> {
    store::open(DEFAULT_BUCKET).map_err(|e| format!("打开键值桶失败: {}", err_text(&e)))
}

fn err_text(e: &store::Error) -> String {
    match e {
        store::Error::NoSuchStore => "no-such-store(桶标识不被宿主识别)".to_string(),
        store::Error::AccessDenied => "access-denied(无权访问该桶/未授权 keyvalue)".to_string(),
        store::Error::Other(m) => format!("other({m})"),
    }
}

fn op_add(text: &str) -> Result<serde_json::Value, String> {
    let text = text.trim();
    if text.is_empty() {
        return Err("add 需要非空 text 字段".to_string());
    }
    if text.chars().count() > DEFAULT_MAX_NOTE_LEN {
        return Err(format!(
            "便签超长: {} 字符,上限 {DEFAULT_MAX_NOTE_LEN}(配置项 max_note_len)",
            text.chars().count()
        ));
    }
    // 用宿主单调时钟生成一个简单唯一键。生产可换成更稳的 id 方案。
    let key = format!("note-{}", host::now_nanos());
    let bucket = open_bucket()?;
    bucket
        .set(&key, text.as_bytes())
        .map_err(|e| format!("写入便签失败: {}", err_text(&e)))?;
    host::log("info", &format!("已写入便签 {key}"));
    Ok(serde_json::json!({ "key": key, "stored_len": text.len() }))
}

fn op_get(key: &str) -> Result<serde_json::Value, String> {
    if key.is_empty() {
        return Err("get 需要 key 字段".to_string());
    }
    let bucket = open_bucket()?;
    match bucket.get(key).map_err(|e| format!("读取便签失败: {}", err_text(&e)))? {
        Some(bytes) => Ok(serde_json::json!({
            "key": key,
            "found": true,
            "text": String::from_utf8_lossy(&bytes),
        })),
        None => Ok(serde_json::json!({ "key": key, "found": false })),
    }
}

fn op_list() -> Result<serde_json::Value, String> {
    let bucket = open_bucket()?;
    let page = bucket
        .list_keys(None)
        .map_err(|e| format!("列键失败: {}", err_text(&e)))?;
    Ok(serde_json::json!({
        "keys": page.keys,
        "count": page.keys.len(),
        "has_more": page.cursor.is_some(),
    }))
}

fn op_delete(key: &str) -> Result<serde_json::Value, String> {
    if key.is_empty() {
        return Err("delete 需要 key 字段".to_string());
    }
    let bucket = open_bucket()?;
    bucket
        .delete(key)
        .map_err(|e| format!("删除便签失败: {}", err_text(&e)))?;
    host::log("info", &format!("已删除便签 {key}"));
    Ok(serde_json::json!({ "key": key, "deleted": true }))
}

impl Guest for Plugin {
    fn run(input: Vec<u8>) -> Result<Vec<u8>, String> {
        let started = host::now_nanos();

        let req: Req = serde_json::from_slice(&input)
            .map_err(|e| format!("输入不是 JSON: {e}(期望 {{\"op\":\"add|get|list|delete\"}})"))?;

        host::log("debug", &format!("收到 op={}", req.op));

        let result = match req.op.as_str() {
            "add" => op_add(&req.text),
            "get" => op_get(&req.key),
            "list" => op_list(),
            "delete" => op_delete(&req.key),
            other => return Err(format!("未知 op: {other}(支持 add/get/list/delete)")),
        };

        match result {
            Ok(value) => {
                let res = Res {
                    op: req.op,
                    plugin: PLUGIN_NAME,
                    ok: true,
                    result: value,
                    elapsed_nanos: host::now_nanos().saturating_sub(started),
                };
                serde_json::to_vec(&res).map_err(|e| format!("序列化响应失败: {e}"))
            }
            Err(msg) => Err(msg),
        }
    }

    fn describe() -> String {
        serde_json::json!({
            "name": PLUGIN_NAME,
            "version": PLUGIN_VERSION,
            "world": "paas:plugin/plugin-keyvalue@0.1.0",
            "ops": {
                "add":    "写一条便签,参数 text(长度受 max_note_len 配置约束)",
                "get":    "读一条便签,参数 key",
                "list":   "列出全部键",
                "delete": "删一条便签,参数 key",
            },
            "capabilities": ["plugin.runtime.keyvalue.v1"],
            "config": ["store_bucket", "max_note_len"],
        })
        .to_string()
    }
}

export!(Plugin);
