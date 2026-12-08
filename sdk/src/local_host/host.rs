//! 本地宿主的 wasmtime 管线。函数级镜像 `svc-plugin-runtime/src/runtime.rs`:
//! 同一个 wasmtime 48、同一套「.wat → 校验 → 抽 WIT → 编译 → 装载期实例化 describe」、
//! 同一个「按授权选 linker」的能力闸门。每一处行为都能指回 runtime 对应行;
//! 对不上就是本地宿主在撒谎,而不是「本地简化」。

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use sha2::Digest;
use wasmtime::component::{Component, HasSelf, Linker, ResourceTable};
use wasmtime::{Config, Engine, Store};
use wasmtime_wasi::{WasiCtx, WasiCtxBuilder, WasiCtxView, WasiView};
use wasmtime_wasi_keyvalue::{WasiKeyValue, WasiKeyValueCtx, WasiKeyValueCtxBuilder};

// wasmtime 48 的 `wasmtime::Error` 不实现 `std::error::Error`,`anyhow::Context` 接不上;
// 这里错误都经 `format!("{e:#}")` 转述,与该 crate 的 Display::alternate 对齐。

use crate::PluginManifest;

use super::capability::{default_identity, LocalCtx};
use super::error::{HostError, HostErrorKind};
use super::fixtures::FixtureStore;
use super::options::{HostOptions, LakeMode};
use super::package::load_package_source;

// 与 runtime 同一个世界、同一组 bindgen 选项。path 指向本仓权威副本
// `wit/plugin.wit`(随 paas-contracts 真源同步),world 是 `plugin`。
wasmtime::component::bindgen!({
    path: "wit",
    world: "plugin",
    imports: { default: async },
    exports: { default: async },
});

/// runtime `MEMORY_LIMIT_BYTES`:单实例线性内存上限。本地宿主同限额 ——
/// 一个写错的 alloc 插件在本地就该被拦,而不是到平台才暴露。
const MEMORY_LIMIT_BYTES: u64 = 64 << 20;
/// 装载/调用的默认指令预算与墙钟。对齐 runtime 装载期的取值量级,
/// 让「fuel/epoch 真的会打断」在本地就能被验证。
const LOAD_FUEL: u64 = 200_000_000;
const LOAD_WALL: Duration = Duration::from_secs(10);
const INVOKE_FUEL: u64 = 200_000_000;
const INVOKE_WALL: Duration = Duration::from_secs(10);
/// epoch tick 与 runtime 一致。
const EPOCH_TICK: Duration = Duration::from_millis(50);

/// 一次成功调用的产出。字段对齐 runtime `Outcome`。
#[derive(Debug)]
pub struct InvokeOutcome {
    pub output: Vec<u8>,
    pub fuel_used: u64,
    pub wall_micros: u128,
    /// 插件经 host.log 写入的行(最多 256),随结果一起返回。
    pub logs: Vec<serde_json::Value>,
}

/// 装载后的组件信息。对齐 runtime `Loaded`,只是本地不缓存多实例。
#[derive(Debug)]
pub struct LoadedPlugin {
    pub name: String,
    pub sha256: String,
    pub size_bytes: usize,
    /// 组件自己 describe() 返回的,不是上传者说的。
    pub describe: String,
    /// 从组件二进制抽出的 WIT 世界。
    pub wit: String,
    pub load_micros: u128,
    /// 装载期定死的授权。调用期不能加 —— 否则同一组件不同调用能力不同,没法审计。
    pub grant_keyvalue: bool,
}

/// 本地模拟宿主。一个实例对应「一份包目录 + 一份授权/模拟配置」。
///
/// 与 runtime 的差异如实说明:runtime 一个进程缓存多组件、按安装权威取包、
/// 后台 epoch ticker 线程独立;本地宿主是开发回路,每次 invoke 重新实例化、
/// 不跨调用缓存实例、epoch 用 store deadline 而无独立 ticker —— 这些都是
/// 「本地简化」,但**能力闸门、校验、错误分类逐字对齐**,简化的只是规模不是语义。
pub struct LocalPluginHost {
    engine: Engine,
    component: Component,
    loaded: LoadedPlugin,
    lake_granted: bool,
    options: HostOptions,
    fixtures: FixtureStore,
    package_dir: PathBuf,
}

impl LocalPluginHost {
    /// 从 `.paasplugin` 包文件或解开的目录装载。输入经 `load_package_source`
    /// 归一化成内存视图:清单 json/yaml 双认可、组件字节、可选独立 wit。
    /// 平台上传的就是 `.paasplugin`(tar.gz),本地宿主直接吃同一份产物,
    /// 不让开发者手工解开重排 —— 这是与平台宿主行为一致的前提。
    pub fn load(package_dir: impl AsRef<Path>, options: HostOptions) -> Result<Self, HostError> {
        let input_path = package_dir.as_ref().to_path_buf();

        // ① 输入归一化:包/目录统一成 PackageView。坏包(缺清单/缺组件/穿越成员)
        //    在这一步被拒,与平台「坏清单在安装边界被拒」同一时机。
        let view = load_package_source(&input_path).map_err(|e| {
            HostError::new(
                HostErrorKind::InvalidPackage,
                format!("包输入校验失败 {}: {}", input_path.display(), e.message()),
            )
        })?;

        // ② 解析清单(json/yaml 同 parser)。manifest 驱动后续授权决策。
        let manifest = PluginManifest::parse(&view.manifest_text).map_err(|e| {
            HostError::new(
                HostErrorKind::InvalidPackage,
                format!(
                    "清单 {} 解析失败 {}: {}",
                    view.manifest_name,
                    input_path.display(),
                    e.message()
                ),
            )
        })?;

        // ③ 授权决策:keyvalue 是否授予,取决于 options.grant_keyvalue;
        //    lake 是否授予,取决于清单声明了 analytics.lake.read.v1 且 lake 非 DenyAll。
        //    这与平台「授权 = 清单声明 ∩ 平台担保」的两层结构对齐 —— 本地没有平台担保,
        //    就用 options 显式表达「我选择模拟平台担保了」。
        let lake_granted = !matches!(options.lake, LakeMode::DenyAll)
            && manifest
                .capabilities()
                .iter()
                .any(|c| c.capability_id == super::capability::LAKE_READ_CAPABILITY);

        // ④ 引擎配置镜像 runtime `WasmEngine::new`(不开 winch 切默认 cranelift)。
        let engine = build_engine()?;

        // ⑤ 编译 + 装载期实例化 describe(同 runtime compile)。WIT 导出签名校验
        //    (照抄 runtime check_wit)在 compile_and_describe 内、.wat→binary 之后做 ——
        //    校验的是二进制**实际导出**的 run/describe 形状,不是 wit 文本,与平台一致。
        //    坏字节/非组件/世界对不上/缺授权 import,都在这一步炸出来,而不是上线后才发现。
        let fixtures = load_fixtures(&input_path, &view, &options)?;
        let identity = Arc::new(
            options
                .identity
                .clone()
                .unwrap_or_else(default_identity)
                .to_string(),
        );

        let loaded = compile_and_describe(
            &engine,
            &view.component_bytes,
            &options,
            &fixtures,
            lake_granted,
            Arc::clone(&identity),
        )?;

        Ok(Self {
            engine,
            component: loaded.0,
            loaded: loaded.1,
            lake_granted,
            options,
            fixtures,
            package_dir: input_path,
        })
    }

    /// 装载期定死的 lake 授权。调用期从同一处取 —— 与「授权装载期定死」一致,
    /// 不存在「这次调用授了下次没授」的分叉。
    fn lake_granted(&self) -> bool {
        self.lake_granted
    }

    /// 装载期信息(describe/sha256/授权等)。
    pub fn loaded(&self) -> &LoadedPlugin {
        &self.loaded
    }

    /// 装载的包目录。开发者排障时要知道这份宿主实例对应哪份包。
    pub fn package_dir(&self) -> &Path {
        &self.package_dir
    }

    /// 组件自述。等价 runtime `describe` —— 宿主不必信任上传者填的元数据。
    pub fn describe(&self) -> &str {
        &self.loaded.describe
    }

    /// 调一次插件。镜像 runtime `invoke_loaded`:用装载时定死的授权选 linker,
    /// 调用方传不进授权,也就改不了。
    pub async fn invoke(&self, input: &[u8]) -> Result<InvokeOutcome, HostError> {
        let started = Instant::now();

        let lake_granted = self.lake_granted();
        let mut store = self.new_store(INVOKE_FUEL, INVOKE_WALL, lake_granted);

        // 能力闸门:按授权选 linker。未授 keyvalue 的组件若 import 了它,
        // 实例化当场失败并指名缺哪个 import —— 早失败好过上线才发现。
        let linker = self.linker_for(self.options.grant_keyvalue);

        let result = async {
            let bindings = Plugin::instantiate_async(&mut store, &self.component, &linker)
                .await
                .map_err(|e| {
                    HostError::new(
                        HostErrorKind::InstantiateFailed,
                        format!("实例化失败(世界对不上,或 import 了未授权的 keyvalue?): {e:#}"),
                    )
                })?;
            bindings
                .call_run(&mut store, input)
                .await
                .map_err(classify_call_error)
        }
        .await;

        let fuel_used = INVOKE_FUEL.saturating_sub(store.get_fuel().unwrap_or(0));
        let logs = std::mem::take(&mut store.data_mut().inner.logs);

        match result {
            Ok(Ok(output)) => Ok(InvokeOutcome {
                output,
                fuel_used,
                wall_micros: started.elapsed().as_micros(),
                logs,
            }),
            // 插件正常返回 Err(string) —— 业务错误,不是运行时故障(同 runtime Guest)。
            Ok(Err(msg)) => Err(HostError::new(HostErrorKind::Guest, msg)),
            Err(e) => Err(e),
        }
    }

    /// 建一个 store。镜像 runtime `new_store`:什么都不给(无文件系统/网络/环境变量/
    /// stdio 继承),插件要什么走 WIT 显式 import,不走 WASI 后门。
    fn new_store(&self, fuel: u64, wall: Duration, lake_granted: bool) -> Store<LocalStoreCtx> {
        // keyvalue 后端:授了才是内存 store,没授是空后端 open() 拿不到 bucket ——
        // 与 runtime 同一双重防线。
        let kv = if self.options.grant_keyvalue {
            WasiKeyValueCtxBuilder::new()
                .in_memory_data::<_, String, String>([])
                .build()
        } else {
            WasiKeyValueCtxBuilder::new().build()
        };

        let ctx = LocalStoreCtx {
            wasi: WasiCtxBuilder::new().build(),
            table: ResourceTable::new(),
            kv,
            inner: LocalCtx {
                identity: Arc::new(
                    self.options
                        .identity
                        .clone()
                        .unwrap_or_else(default_identity)
                        .to_string(),
                ),
                clock: Instant::now(),
                logs: Vec::new(),
                lake: self.options.lake.clone(),
                fixtures: self.fixtures.clone_for_store(),
                lake_granted,
            },
        };

        let mut store = Store::new(&self.engine, ctx);
        store.set_fuel(fuel).expect("引擎已开 consume_fuel");
        // 向上取整再 +1,与 runtime 同:否则 wall < 一个 tick 算出 0 = 立刻超时。
        let ticks = (wall.as_nanos() / EPOCH_TICK.as_nanos().max(1)) as u64 + 1;
        store.set_epoch_deadline(ticks);
        store.epoch_deadline_trap();
        store
    }

    /// 按授权选/装配 linker。本地宿主授权维度少(只有 keyvalue 一项 WASI 扩展),
    /// 不像 runtime 有 32 个 mask 组合,所以现装配而不是预建表 —— 语义相同。
    fn linker_for(&self, grant_keyvalue: bool) -> Linker<LocalStoreCtx> {
        let mut linker = Linker::new(&self.engine);
        // WASI p2 全套基座(与 runtime 同):guest 是 wasm32-wasip2,std 启动就要用。
        wasmtime_wasi::p2::add_to_linker_async(&mut linker).expect("把 WASI p2 接进 linker");
        // 本仓 host 接口恒接(log/identity/now-nanos/lake-summary 都在)。
        paas::plugin::host::add_to_linker::<_, HasSelf<_>>(&mut linker, |s| s)
            .expect("把 paas:plugin/host 接进 linker");
        // keyvalue 是唯一按授权选择的扩展 —— 没授就不进 linker。
        if grant_keyvalue {
            wasmtime_wasi_keyvalue::add_to_linker(&mut linker, |c: &mut LocalStoreCtx| {
                WasiKeyValue::new(&c.kv, &mut c.table)
            })
            .expect("把 wasi:keyvalue 接进 linker");
        }
        linker
    }
}

/// store 数据。把 WASI/KV/资源表与 host 上下文收在一起 —— bindgen 的
/// `add_to_linker` 要 `|s| s` 取出 host 视图,所以 host 状态得是 store 数据本身
/// 可实现 `Host` 的那一份。
pub struct LocalStoreCtx {
    wasi: WasiCtx,
    table: ResourceTable,
    kv: WasiKeyValueCtx,
    inner: LocalCtx,
}

// wasmtime-wasi 48 的 p2 add_to_linker_async 需要 store 数据实现 WasiView,
// 返回同时带 ctx 与资源表的 WasiCtxView。
impl WasiView for LocalStoreCtx {
    fn ctx(&mut self) -> WasiCtxView<'_> {
        WasiCtxView {
            ctx: &mut self.wasi,
            table: &mut self.table,
        }
    }
}

// host 接口实现:逐项镜像 runtime `impl Host for Ctx`。
impl paas::plugin::host::Host for LocalStoreCtx {
    async fn log(&mut self, level: String, message: String) {
        self.inner.log(&level, &message);
    }
    async fn identity(&mut self) -> String {
        self.inner.identity()
    }
    async fn now_nanos(&mut self) -> u64 {
        self.inner.now_nanos()
    }
    async fn lake_summary(
        &mut self,
        projection: String,
        date_from: String,
        date_to: String,
    ) -> Result<String, String> {
        self.inner.lake_summary(&projection, &date_from, &date_to)
    }
}

/// 引擎配置镜像 runtime `WasmEngine::new`(cranelift 路):consume_fuel +
/// epoch_interruption + component model。本地不开池化分配器(单实例开发回路,
/// 池化是给并发生产用的),但保留内存上限 —— 这是「本地简化规模,不简化语义」。
fn build_engine() -> Result<Engine, HostError> {
    let mut config = Config::new();
    config
        .consume_fuel(true)
        .epoch_interruption(true)
        .wasm_component_model(true)
        .memory_reservation(MEMORY_LIMIT_BYTES);
    Engine::new(&config).map_err(|e| {
        HostError::new(
            HostErrorKind::Internal,
            format!("创建 wasmtime Engine 失败: {e:#}"),
        )
    })
}

fn load_fixtures(
    input_path: &Path,
    view: &super::package::PackageView,
    options: &HostOptions,
) -> Result<FixtureStore, HostError> {
    // fixture 根:显式给的优先,否则用 lake Fixture 模式自带根目录;都没有才落到
    // 包内 fixtures/。包模式(.paasplugin)不内嵌运行时 fixture 数据,view.fixtures_dir
    // 为 None,此时只能用显式 fixture 根或 default_root(目录模式才有意义)。
    let root = options
        .fixture_root
        .clone()
        .or_else(|| match &options.lake {
            LakeMode::Fixture(p) => Some(p.clone()),
            LakeMode::DenyAll => None,
        })
        .or_else(|| view.fixtures_dir.clone())
        .unwrap_or_else(|| FixtureStore::default_root(input_path));
    FixtureStore::load(&root)
}

/// 编译 + 装载期实例化 describe。逐步对齐 runtime `compile`。
fn compile_and_describe(
    engine: &Engine,
    bytes: &[u8],
    options: &HostOptions,
    fixtures: &FixtureStore,
    lake_granted: bool,
    identity: Arc<String>,
) -> Result<(Component, LoadedPlugin), HostError> {
    let started = Instant::now();

    // ① .wat 文本 → 二进制。二进制以 \0asm 开头,以此区分。
    let binary = if bytes.starts_with(b"\0asm") {
        bytes.to_vec()
    } else {
        wat::parse_bytes(bytes)
            .map_err(|e| {
                HostError::new(
                    HostErrorKind::InvalidComponent,
                    format!("既不是 wasm 二进制,当 .wat 文本解析也失败: {e}"),
                )
            })?
            .into_owned()
    };

    // ② 全量校验,放在编译前 —— 校验器报错带偏移量,编译器不带。
    wasmparser::Validator::new()
        .validate_all(&binary)
        .map_err(|e| {
            HostError::new(
                HostErrorKind::InvalidComponent,
                format!("wasm 校验失败: {e}"),
            )
        })?;

    // ②.5 校验组件**实际导出**的 run/describe 签名 —— 逐字照抄 runtime
    //     publication.rs `check_wit`。这比「wit 文本里有 world 声明」强得多:
    //     平台装载期判的就是二进制导出形状,本地宿主判同一件事才算镜像。
    check_wit_export_signatures(&binary)?;

    // ③ 抽 WIT,顺带确认是组件不是核心模块。
    let wit = decode_wit(&binary).unwrap_or_else(|e| format!("(无法从组件中解析 WIT: {e:#})"));

    // ④ 编译。
    let component = Component::new(engine, &binary).map_err(|e| {
        HostError::new(
            HostErrorKind::InvalidComponent,
            format!("编译组件失败(核心模块而非组件?组件模型二进制以 0x0d 版本字节开头): {e:#}"),
        )
    })?;

    // ⑤ keyvalue 链接期拒斥:组件若要 keyvalue 而没授,实例化当场失败 ——
    //    与 runtime「未授 keyvalue 链接期按名拒斥 plugin-keyvalue 组件」一致。
    //    这一步同时也是 describe 的装载期验证。
    let mut store = {
        let kv = if options.grant_keyvalue {
            WasiKeyValueCtxBuilder::new()
                .in_memory_data::<_, String, String>([])
                .build()
        } else {
            WasiKeyValueCtxBuilder::new().build()
        };
        let ctx = LocalStoreCtx {
            wasi: WasiCtxBuilder::new().build(),
            table: ResourceTable::new(),
            kv,
            inner: LocalCtx {
                identity: Arc::clone(&identity),
                clock: Instant::now(),
                logs: Vec::new(),
                lake: options.lake.clone(),
                fixtures: fixtures.clone_for_store(),
                lake_granted,
            },
        };
        let mut store = Store::new(engine, ctx);
        store.set_fuel(LOAD_FUEL).expect("consume_fuel 已开");
        let ticks = (LOAD_WALL.as_nanos() / EPOCH_TICK.as_nanos().max(1)) as u64 + 1;
        store.set_epoch_deadline(ticks);
        store.epoch_deadline_trap();
        store
    };

    // 装配与 invoke 相同的 linker。
    let mut linker = Linker::new(engine);
    wasmtime_wasi::p2::add_to_linker_async(&mut linker).expect("WASI p2");
    paas::plugin::host::add_to_linker::<_, HasSelf<_>>(&mut linker, |s| s).expect("host");
    if options.grant_keyvalue {
        wasmtime_wasi_keyvalue::add_to_linker(&mut linker, |c: &mut LocalStoreCtx| {
            WasiKeyValue::new(&c.kv, &mut c.table)
        })
        .expect("keyvalue");
    }

    // 装载期实例化 + describe 必须在 async 上下文。本地宿主 load 是同步入口,
    // 这里起一个临时 runtime 跑这一段 —— 与「开发者 cargo run 即得」的体验一致,
    // 调用方不必自己拉 tokio。
    let describe = run_async_describe(&mut store, &component, &linker)?;

    let loaded = LoadedPlugin {
        name: "local".to_string(),
        sha256: hex::encode(sha2::Sha256::digest(&binary)),
        size_bytes: binary.len(),
        describe,
        wit,
        load_micros: started.elapsed().as_micros(),
        grant_keyvalue: options.grant_keyvalue,
    };
    Ok((component, loaded))
}

fn run_async_describe(
    store: &mut Store<LocalStoreCtx>,
    component: &Component,
    linker: &Linker<LocalStoreCtx>,
) -> Result<String, HostError> {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| {
            HostError::new(HostErrorKind::Internal, format!("起临时 runtime 失败: {e}"))
        })?;
    rt.block_on(async {
        let bindings = Plugin::instantiate_async(&mut *store, component, linker)
            .await
            .map_err(instantiate_error)?;
        bindings.call_describe(&mut *store).await.map_err(|e| {
            HostError::new(
                HostErrorKind::InstantiateFailed,
                format!("调用 describe() 失败: {e:#}"),
            )
        })
    })
}

fn instantiate_error(e: wasmtime::Error) -> HostError {
    let text = format!("{e:#}");
    // 缺 keyvalue import 是链接期拒斥,单独归类 —— 与 runtime 区分
    // 「没授权」和「授权了但坏了」的纪律一致,排障时才分得清。
    if text.contains("keyvalue") || text.contains("wasi:keyvalue") {
        HostError::new(
            HostErrorKind::DependencyDenied,
            format!("组件 import 了未授权的 wasi:keyvalue(grants.keyvalue = false): {text}"),
        )
    } else {
        HostError::new(
            HostErrorKind::InstantiateFailed,
            format!("实例化组件失败(世界对不上,或 import 了未授权接口): {text}"),
        )
    }
}

/// 把 call_run 的 wasmtime 错误归类到 fuel/epoch/trap/资源上限 —— 与 runtime
/// `invoke_loaded` 末尾的分类一一对应。
fn classify_call_error(e: wasmtime::Error) -> HostError {
    let text = format!("{e:#}");
    if text.contains("all fuel consumed") {
        HostError::new(
            HostErrorKind::FuelExhausted,
            "插件耗尽了指令预算(fuel),已被打断".to_string(),
        )
    } else if text.contains("epoch deadline") {
        HostError::new(
            HostErrorKind::Timeout,
            "插件超过了墙钟预算(epoch),已被打断".to_string(),
        )
    } else if text.contains("memory") || text.contains("out of memory") {
        HostError::new(
            HostErrorKind::ResourceLimit,
            format!("插件超出资源上限: {text}"),
        )
    } else {
        HostError::new(HostErrorKind::Trap, format!("插件 trap: {text}"))
    }
}

/// 校验组件二进制**实际导出**的 run/describe 签名。逐字照抄 runtime
/// `publication.rs::check_wit`（同为 wit-parser 0.258）——平台装载期判的就是
/// 这个，本地宿主判同一件事才算行为镜像。`run` 必须是
/// `func(list<u8>) -> result<list<u8>, string>`，`describe` 必须是 `func() -> string`。
fn check_wit_export_signatures(binary: &[u8]) -> Result<(), HostError> {
    use wit_parser::{Type, TypeDefKind, WorldItem, WorldKey};

    let decoded = wit_component::decode(binary).map_err(|e| {
        HostError::new(
            HostErrorKind::InvalidComponent,
            format!("非 wasm 组件或 component-type 缺失(无法解码 WIT): {e:#}"),
        )
    })?;
    let wit_component::DecodedWasm::Component(resolve, world) = decoded else {
        return Err(HostError::new(
            HostErrorKind::InvalidComponent,
            "不是 wasm 组件(解出的不是 Component 世界)".to_string(),
        ));
    };
    let exports = &resolve.worlds[world].exports;
    let list_u8 = |ty: Type| matches!(ty, Type::Id(id) if matches!(resolve.types[id].kind, TypeDefKind::List(Type::U8)));
    let run = exports.get(&WorldKey::Name("run".into()));
    let describe = exports.get(&WorldKey::Name("describe".into()));
    let valid_run = if let Some(WorldItem::Function(f)) = run {
        f.params.len() == 1
            && list_u8(f.params[0].ty)
            && matches!(f.result, Some(Type::Id(id)) if matches!(&resolve.types[id].kind,
                TypeDefKind::Result(r) if r.ok.is_some_and(list_u8) && r.err == Some(Type::String)))
    } else {
        false
    };
    let valid_describe = matches!(describe, Some(WorldItem::Function(f)) if f.params.is_empty() && f.result == Some(Type::String));
    if valid_run && valid_describe {
        Ok(())
    } else {
        Err(HostError::new(
            HostErrorKind::InvalidComponent,
            "组件导出的 run/describe 签名不符:run 须为 func(list<u8>) -> result<list<u8>, string>,describe 须为 func() -> string".to_string(),
        ))
    }
}

/// 镜像 runtime `decode_wit`。
fn decode_wit(binary: &[u8]) -> anyhow::Result<String> {
    let decoded = wit_component::decode(binary)
        .map_err(|e| anyhow::anyhow!("wit-component 解码失败: {e:#}"))?;
    let resolve = decoded.resolve();
    let package = match &decoded {
        wit_component::DecodedWasm::Component(resolve, world) => resolve.worlds[*world]
            .package
            .ok_or_else(|| anyhow::anyhow!("组件的世界没有归属包"))?,
        wit_component::DecodedWasm::WitPackage(_, pkg) => *pkg,
    };
    let mut printer = wit_component::WitPrinter::default();
    printer
        .print(resolve, package, &[])
        .map_err(|e| anyhow::anyhow!("打印 WIT 失败: {e:#}"))?;
    Ok(printer.output.to_string())
}
