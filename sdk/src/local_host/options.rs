//! 本地宿主的可调项。默认严格镜像平台:lake fail-closed、keyvalue 未授即拒。
//! 开发者要跑数据相关插件时,显式提供 fixture / 打开授权 —— 是「我选择模拟
//! 平台在授权后会做的事」,不是「本地宿主偷偷放水」。

use std::path::PathBuf;

/// `host.lake-summary` 在本地怎么接。对齐 runtime:未接线时 fail-closed,
/// 永远拿不到数据,不静默降级。
#[derive(Debug, Clone, Default)]
pub enum LakeMode {
    /// 默认。组件 import lake-summary 也能实例化(host 接口恒接),
    /// 但一调就返回「unavailable」,与 runtime 未接 lake authority 时逐字一致。
    #[default]
    DenyAll,
    /// 用开发者提供的 fixture 应答。fixture 目录下按投影名存 JSON。
    Fixture(PathBuf),
}

/// 装载一个插件的可调项。
#[derive(Debug, Clone)]
pub struct HostOptions {
    /// lake-summary 模式。默认 DenyAll(fail-closed)。
    pub lake: LakeMode,
    /// 是否授 keyvalue。false 时 plugin-keyvalue 世界组件在链接期按名拒斥,
    /// 与 runtime `grants.keyvalue == false` 行为一致。
    pub grant_keyvalue: bool,
    /// 宿主身份 JSON(identity import 的返回)。默认是一个本地开发宿主身份。
    pub identity: Option<serde_json::Value>,
    /// fixture 根目录。开发者放的合成数据,按约定子路径读取。
    pub fixture_root: Option<PathBuf>,
}

impl Default for HostOptions {
    fn default() -> Self {
        Self {
            lake: LakeMode::DenyAll,
            grant_keyvalue: false,
            identity: None,
            fixture_root: None,
        }
    }
}
