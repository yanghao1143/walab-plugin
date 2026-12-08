//! `host` 接口的本地实现。每个 import 都对应 runtime `impl paas::plugin::host::Host for Ctx`
//! 的一处;语义逐字对齐,差别只在 `lake-summary` 的后端 —— 平台走能力网关代理数据网关,
//! 本地换成开发者的合成 fixture,且 fail-closed 的措辞都保持一致。

use std::sync::Arc;
use std::time::Instant;

use serde_json::json;

use super::fixtures::FixtureStore;
use super::options::LakeMode;

/// `analytics.lake.read.v1` —— 调 lake-summary 前要先过的能力决策。
/// 与 svc-plugin-runtime `capability.rs` 的 `lake_read()` 逐字一致。
pub const LAKE_READ_CAPABILITY: &str = "analytics.lake.read.v1";
/// 固定投影名。runtime `PLUGIN_LAKE_AI_USAGE_PROJECTION`。
/// fixture 目录按这个名放 `ai-usage.json` 即对应平台「AI 用量汇总」投影。
pub const AI_USAGE_PROJECTION: &str = "ai-usage";

/// 它当前只承载文档语义(fixture 命名约定),不被代码路径引用 —— 但删掉它
/// 开发者就得自己去翻 runtime 才知道投影名,所以保留并标记。
#[allow(dead_code)]
const _: &str = AI_USAGE_PROJECTION;

/// 一次调用期间挂在 store 上的上下文。字段对齐 runtime 的 `Ctx`,
/// 只留本地宿主真正接的那些。
pub struct LocalCtx {
    /// `host.identity` 直接返回它。本地是一个开发宿主身份,不是 nacos 注册件。
    pub identity: Arc<String>,
    /// `host.now-nanos` 的基准。用单调时钟,插件量到的耗时不受墙钟跳变影响。
    pub clock: Instant,
    /// 插件经 `host.log` 写进来的行,随调用结果一起返回 —— 与 runtime 一致:
    /// 插件日志不该只落在宿主 stdout,让调用方去捞。
    pub logs: Vec<serde_json::Value>,
    /// lake-summary 模式与 fixture。未接线即 fail-closed。
    pub lake: LakeMode,
    pub fixtures: FixtureStore,
    /// 本次调用是否授 lake。复制 runtime「授权决策在读湖之前」的语义:
    /// false 时一调就拒,且不读 fixture。
    pub lake_granted: bool,
}

impl LocalCtx {
    /// 镜像 runtime `host.log`:有上限,插件刷日志刷不爆宿主内存(上限 256 行)。
    pub fn log(&mut self, level: &str, message: &str) {
        // 级别归一与 runtime 相同:非标准级别按 info 进 tracing;这里本地只收行。
        if self.logs.len() < 256 {
            self.logs.push(json!({
                "level": level,
                "message": message,
                "at_nanos": self.clock.elapsed().as_nanos() as u64,
            }));
        }
    }

    pub fn identity(&self) -> String {
        self.identity.as_ref().clone()
    }

    pub fn now_nanos(&self) -> u64 {
        self.clock.elapsed().as_nanos() as u64
    }

    /// 镜像 runtime `lake_summary` 的决策顺序,只是把「POST 能力网关」换成
    /// 「读本地 fixture」。三步的顺序不能换 —— 拒绝必须发生在读之前。
    pub fn lake_summary(
        &self,
        projection: &str,
        date_from: &str,
        date_to: &str,
    ) -> Result<String, String> {
        // ① 授权决策在读之前。runtime 未接 lake authority 时报「unavailable」;
        //    本地未授 lake 时逐字对齐 fail-closed,不静默降级成空数据。
        if !self.lake_granted {
            return Err(format!(
                "capability `{LAKE_READ_CAPABILITY}` was not granted by host policy"
            ));
        }
        // ② 有界校验与 WIT 注释一致:projection 1..=128,不含 '/'、'%';
        //    日期 YYYY-MM-DD。越界输入是人可读错误,且发生在读之前。
        validate_projection(projection)?;
        validate_date("date-from", date_from)?;
        validate_date("date-to", date_to)?;
        // ③ 代理数据网关 → 本地换读 fixture。没有 fixture 如实报,不编造。
        match &self.lake {
            LakeMode::DenyAll => Err("lake summary unavailable: no lake authority wired".into()),
            LakeMode::Fixture(_) => self
                .fixtures
                .lake_summary(projection)
                .map(str::to_owned)
                .ok_or_else(|| {
                    format!("no local fixture for lake-summary projection `{projection}`")
                }),
        }
    }
}

fn validate_projection(projection: &str) -> Result<(), String> {
    let len = projection.len();
    if len == 0 || len > 128 || projection.contains('/') || projection.contains('%') {
        return Err(format!(
            "projection `{projection}` invalid: must be 1..=128 bytes, no '/' or '%'"
        ));
    }
    Ok(())
}

fn validate_date(field: &str, value: &str) -> Result<(), String> {
    // 形状校验即可(YYYY-MM-DD);本地不解释日期语义,与「宿主不解释」一致。
    let bytes = value.as_bytes();
    let shape = bytes.len() == 10
        && bytes[4] == b'-'
        && bytes[7] == b'-'
        && bytes
            .iter()
            .enumerate()
            .all(|(i, b)| i == 4 || i == 7 || b.is_ascii_digit());
    if !shape {
        return Err(format!("{field} `{value}` invalid: expected YYYY-MM-DD"));
    }
    Ok(())
}

/// 默认本地宿主身份。开发者要知道自己跑在「本地模拟」上,不是真平台 ——
/// service 名直接点明,避免把本地结果误当平台验收证据。
pub fn default_identity() -> serde_json::Value {
    json!({
        "service": "paas-plugin-host-local",
        "version": env!("CARGO_PKG_VERSION"),
        "instance": "local-dev",
        "namespace": "local",
        "group": "simulated",
    })
}
