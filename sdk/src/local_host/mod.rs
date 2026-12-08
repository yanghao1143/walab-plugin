//! 本地模拟宿主（svc-plugin-registry#15 第9步①）。
//!
//! 这不是另一套宿主。它是 `svc-plugin-runtime` 的**行为镜像**:同一个 wasmtime 48、
//! 同一套装载管线（.wat 兼容 → wasmparser 全量校验 → 抽 WIT → 编译 → 装载期实例化
//! describe）、同一个「按授权选择 linker」的能力闸门。差别只在一件事:
//!
//!   平台宿主的能力背后是真实基座 —— `lake-summary` 走能力网关权威决策再代理
//!   Data Gateway、`keyvalue` 落 PG18。本地宿主没有平台,这些 import 的后端换成
//!   **开发者自己的合成 fixture**;但**什么时候能 import、什么时候被拒**这件事,
//!   和平台一模一样。
//!
//! 也就是说:一个插件在本地宿主跑通了,它的 import 形状、授权边界、run/describe
//! 进出、错误语义就和平台上跑通的**是同一个插件**。反过来,本地宿主也不会替平台
//! 打包票 —— 签名、上架、跨企业隔离、真实数据,本地都没有,那是第9步②沙箱的事。
//!
//! # 镜像纪律
//!
//! 本模块每一处行为都对应 `svc-plugin-runtime/src/runtime.rs` 的一处。改 runtime
//! 的链接/装载/错误语义时,这里必须跟着改;对不上就是本地宿主在撒谎。
//!
//! # 用法
//!
//! ```no_run
//! use sdk_rust_wasm_plugin::local_host::{LocalPluginHost, HostOptions};
//! # async fn demo() -> anyhow::Result<()> {
//! let host = LocalPluginHost::load("./dist", HostOptions::default())?;
//! let out = host.invoke(br#"{"op":"echo","payload":{}}"#).await?;
//! println!("{}", String::from_utf8_lossy(&out.output));
//! # Ok(())
//! # }
//! ```

mod capability;
mod error;
mod fixtures;
mod host;
mod options;
mod package;

pub use error::{HostError, HostErrorKind};
pub use fixtures::FixtureStore;
pub use host::{InvokeOutcome, LoadedPlugin, LocalPluginHost};
pub use options::{HostOptions, LakeMode};
pub use package::{PackageSource, PackageView};
