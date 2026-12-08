//! 合成数据存取。本地宿主没有平台的数据网关,开发者把「平台在授权后会返回什么」
//! 写成 JSON fixture 放在包目录旁的 `fixtures/` 下,宿主按约定路径读出来应答。
//!
//! 布局约定(都在 fixture 根目录下):
//!
//! ```text
//! fixtures/
//!   lake-summary/
//!     ai-usage.json          # projection = "ai-usage" 的有界汇总
//!     <projection>.json      # 其他注册投影名各一份
//! ```
//!
//! 这是模拟,不是实现:文件里是什么就返回什么,宿主不解释内容 —— 与平台
//! 「宿主不解释,同 run 的裸载荷哲学」一致。没有对应文件就是「该投影没有
/// 本地 fixture」,如实报错,不编造数据。
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::error::{HostError, HostErrorKind};

/// fixture 存取。读进内存缓存,避免每次调用都摸盘;本地宿主是开发回路,
/// fixture 改了想生效就重新 load(与「每次 invoke 前重读包」的热改语义一致)。
///
/// 内部用 Arc 共享不可变快照:`clone_for_store` 给每次调用一份廉价句柄,
/// 指向同一份 fixture 数据 —— fixture 在装载期定死,与授权「装载期定死,
/// 调用期不能加」同一纪律。
#[derive(Debug, Clone, Default)]
pub struct FixtureStore {
    /// projection 名 → 该投影的 JSON 文本(原样返回,不解析)。
    lake_summaries: Arc<BTreeMap<String, String>>,
}

impl FixtureStore {
    /// 从 fixture 根目录加载所有能认出的 fixture。根目录不存在不算错 ——
    /// 没提供 fixture 就等于什么都没模拟,调用时如实拒。
    pub fn load(root: &Path) -> Result<Self, HostError> {
        let mut map = BTreeMap::new();
        let lake_dir = root.join("lake-summary");
        if lake_dir.is_dir() {
            let entries = std::fs::read_dir(&lake_dir).map_err(|e| {
                HostError::new(
                    HostErrorKind::InvalidPackage,
                    format!(
                        "无法读取 lake-summary fixture 目录 {}: {e}",
                        lake_dir.display()
                    ),
                )
            })?;
            for entry in entries {
                let entry = entry.map_err(|e| {
                    HostError::new(
                        HostErrorKind::InvalidPackage,
                        format!("遍历 fixture 目录失败: {e}"),
                    )
                })?;
                let path = entry.path();
                if path.extension().and_then(|s| s.to_str()) != Some("json") {
                    continue;
                }
                let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                    continue;
                };
                let text = std::fs::read_to_string(&path).map_err(|e| {
                    HostError::new(
                        HostErrorKind::InvalidPackage,
                        format!("无法读取 fixture {}: {e}", path.display()),
                    )
                })?;
                map.insert(stem.to_string(), text);
            }
        }
        Ok(FixtureStore {
            lake_summaries: Arc::new(map),
        })
    }

    /// 空 fixture 集(什么都不模拟)。
    pub fn empty() -> Self {
        FixtureStore::default()
    }

    /// 查一个投影的本地汇总。没有就是没有 —— 不编造。
    pub fn lake_summary(&self, projection: &str) -> Option<&str> {
        self.lake_summaries.get(projection).map(String::as_str)
    }

    /// 测试/程序化注入用:直接放一份投影 fixture。对 Arc 内容做 copy-on-write。
    pub fn insert_lake_summary(&mut self, projection: impl Into<String>, json: impl Into<String>) {
        Arc::make_mut(&mut self.lake_summaries).insert(projection.into(), json.into());
    }

    /// 给一次调用的 store 一份廉价共享句柄(指向同一份 fixture 快照)。
    pub(crate) fn clone_for_store(&self) -> Self {
        self.clone()
    }

    /// 已加载的投影清单,供 CLI 展示「本地模拟了哪些」。
    pub fn projections(&self) -> impl Iterator<Item = &str> {
        self.lake_summaries.keys().map(String::as_str)
    }

    /// fixture 根目录的常规位置:包目录下的 `fixtures/`。
    pub fn default_root(package_dir: &Path) -> PathBuf {
        package_dir.join("fixtures")
    }
}
