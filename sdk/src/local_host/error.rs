//! 本地宿主的错误分类。镜像 `svc-plugin-runtime` 的 `InvokeError`:
//! 「插件跑挂了」必须能分清是它自己的错、还是撞上宿主的哪道闸门。
//! 全糊成一串文字的话,fuel/授权/链接期拒斥有没有生效根本无从验证。

use std::fmt;

/// 一次装载或调用失败落在哪一类。`kind()` 给机器判、`message()` 给人看,
/// 与 runtime 的 `reason_code()` / `message()` 分工一致。
#[derive(Debug)]
pub struct HostError {
    kind: HostErrorKind,
    message: String,
}

/// 错误类别。命名对齐 runtime 的 `reason_code`,本地宿主不发明新词。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostErrorKind {
    /// 包目录/清单/WIT 不合法 —— 进不了装载,是开发者的输入问题。
    InvalidPackage,
    /// wasm 校验失败或根本不是组件 —— 边界上挡住的坏字节。
    InvalidComponent,
    /// 实例化失败:世界对不上,或 import 了没被授予的接口。
    /// runtime 同一句:「它是核心模块而不是组件?或 import 了没授予的 wasi 接口?」
    InstantiateFailed,
    /// 链接期按名拒斥:组件是 plugin-keyvalue 世界但没授 keyvalue。
    DependencyDenied,
    /// 插件正常返回 `Err(string)` —— 业务错误,不是运行时故障。
    Guest,
    /// 指令预算(fuel)耗尽,死循环被打断。
    FuelExhausted,
    /// 墙钟(epoch)超时。
    Timeout,
    /// guest 侧 trap(panic/越界/unreachable)。
    Trap,
    /// 内存/表/实例数超限。
    ResourceLimit,
    /// 宿主自身的内部错误。
    Internal,
}

impl HostError {
    pub(crate) fn new(kind: HostErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }

    /// 宿主自身内部错误的公开构造(供 CLI 等外部调用方包装非宿主来源的故障,
    /// 如临时 runtime 起不来)。业务/授权/链接期错误仍只能由库内部产生。
    pub fn internal(message: impl Into<String>) -> Self {
        Self::new(HostErrorKind::Internal, message)
    }

    pub fn kind(&self) -> HostErrorKind {
        self.kind
    }

    pub fn message(&self) -> &str {
        &self.message
    }

    /// 与 runtime `reason_code()` 对齐的机器可读码。
    pub fn reason_code(&self) -> &'static str {
        match self.kind {
            HostErrorKind::InvalidPackage => "invalid_package",
            HostErrorKind::InvalidComponent => "invalid_component",
            HostErrorKind::InstantiateFailed => "instantiate_failed",
            HostErrorKind::DependencyDenied => "dependency_denied",
            HostErrorKind::Guest => "guest_error",
            HostErrorKind::FuelExhausted => "fuel_exhausted",
            HostErrorKind::Timeout => "epoch_deadline_exceeded",
            HostErrorKind::Trap => "guest_trap",
            HostErrorKind::ResourceLimit => "resource_limit_exceeded",
            HostErrorKind::Internal => "internal_error",
        }
    }
}

impl fmt::Display for HostError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ({})", self.message, self.reason_code())
    }
}

impl std::error::Error for HostError {}
