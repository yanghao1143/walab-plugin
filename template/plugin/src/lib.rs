//! WALAB 模板插件:一个最小、可直接发版的后端 wasm 插件。
//!
//! 它导出 `run` / `describe` 两个入口,实现三个操作:
//!
//! | op     | 行为 |
//! |--------|------|
//! | `echo` | 原样回显 `payload` 字段 |
//! | `add`  | 计算 `a + b`,参数 `a`/`b` |
//! | `host` | 调用全部三个宿主 import,验证宿主连通性 |
//!
//! 按这个骨架替换成你自己的业务逻辑即可。

wit_bindgen::generate!({
    path: "wit",
    world: "plugin",
});

use serde::{Deserialize, Serialize};

use crate::paas::plugin::host;

struct Plugin;

#[derive(Deserialize)]
struct Req {
    op: String,
    #[serde(default)]
    a: i64,
    #[serde(default)]
    b: i64,
    #[serde(default)]
    payload: serde_json::Value,
}

#[derive(Serialize)]
struct Res {
    op: String,
    plugin: &'static str,
    result: serde_json::Value,
    elapsed_nanos: u64,
}

const PLUGIN_NAME: &str = "hello-paas-plugin";
const PLUGIN_VERSION: &str = env!("CARGO_PKG_VERSION");

impl Guest for Plugin {
    fn run(input: Vec<u8>) -> Result<Vec<u8>, String> {
        let started = host::now_nanos();

        let req: Req = serde_json::from_slice(&input)
            .map_err(|e| format!("输入不是 JSON: {e}(期望 {{\"op\":\"...\"}})"))?;

        host::log("debug", &format!("收到 op={}", req.op));

        let result = match req.op.as_str() {
            "echo" => serde_json::json!({ "echoed": req.payload }),
            "add" => serde_json::json!({ "a": req.a, "b": req.b, "sum": req.a + req.b }),
            "host" => {
                let id = host::identity();
                let t0 = host::now_nanos();
                host::log("info", "插件正在调用宿主 host.log");
                let t1 = host::now_nanos();
                serde_json::json!({
                    "identity": serde_json::from_str::<serde_json::Value>(&id)
                        .unwrap_or(serde_json::Value::String(id)),
                    "log_call_nanos": t1.saturating_sub(t0),
                })
            }
            other => return Err(format!("未知 op: {other}(见 describe)")),
        };

        let res = Res {
            op: req.op,
            plugin: PLUGIN_NAME,
            result,
            elapsed_nanos: host::now_nanos().saturating_sub(started),
        };
        serde_json::to_vec(&res).map_err(|e| format!("序列化响应失败: {e}"))
    }

    fn describe() -> String {
        serde_json::json!({
            "name": PLUGIN_NAME,
            "version": PLUGIN_VERSION,
            "world": "paas:plugin/plugin@0.1.0",
            "ops": {
                "echo": "回显 payload 字段",
                "add":  "计算 a + b,参数 a/b",
                "host": "调用全部三个宿主 import",
            }
        })
        .to_string()
    }
}

export!(Plugin);
