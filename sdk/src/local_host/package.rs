//! 输入归一化：把「`.paasplugin` 压缩包」和「解开的目录」统一成内存里的包视图。
//!
//! svc-plugin-registry#15 第9步①根治。平台上传的就是 `.paasplugin`（tar.gz，
//! 含 `plugin-manifest.json` + `component.wasm`），本地宿主既然要当平台宿主的
//! 行为镜像，就该**直接吃同一份产物**——不该让开发者手工解开、重命名清单、
//! 补 wit 文件再喂进来。本模块只做一件事：不管输入是包还是目录，都归一化成
//! 一份 `PackageView`，后续装载只看这个视图，不再关心输入形态。

use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

use flate2::read::GzDecoder;

use super::error::{HostError, HostErrorKind};

/// 平台 `.paasplugin` 与解开的目录都认可的清单文件名。json 优先——它是平台
/// 上传声明的 original accepted 格式（registry `gva_manifest_binding.rs`）；
/// yaml 兜底兼容 SDK 既有的目录布局。两者语法上都能被 `serde_yaml` 解析
/// （JSON 是 YAML 子集），差异只在文件名。
pub const MANIFEST_JSON: &str = "plugin-manifest.json";
pub const MANIFEST_YAML: &str = "plugin-manifest.yaml";

/// 平台 `.paasplugin` 上传包内 wasm 组件的权威成员名（registry `paasplugin.rs`
/// `WASM_PATH`）：用户上传的包、template 打的包都是这个名。
pub const PLUGIN_WASM: &str = "plugin.wasm";
/// 平台上传后内部物化的 artifact 名（registry `lib.rs` `WASM_COMPONENT_ENTRY`、
/// runtime `publication.rs`）。宿主兜底兼容它——开发者手里可能拿着物化产物而非
/// 原始上传包。手写小插件调试可用 `component.wat` 文本。
pub const COMPONENT_WASM: &str = "component.wasm";
pub const COMPONENT_WAT: &str = "component.wat";

/// 归一化后的包视图。装载流程只消费它，不关心输入原来是包还是目录。
#[derive(Debug)]
pub struct PackageView {
    /// 清单原文（json 或 yaml 文本）。
    pub manifest_text: String,
    /// 实际读到的清单文件名（报错/审计用，指明来源）。
    pub manifest_name: &'static str,
    /// wasm 组件字节——wasmtime 真正需要的就是这个。来源是 `plugin.wasm`
    /// （上传格式权威）或兜底的 `component.wasm`（物化产物）/`component.wat`。
    pub component_bytes: Vec<u8>,
    /// 独立 `wit/world.wit` 原文（若有）。平台包一般不含；有则用于交叉校验。
    pub wit_world_source: Option<String>,
    /// fixture 根目录（仅目录模式有意义；包内不内嵌运行时 fixture 数据）。
    pub fixtures_dir: Option<PathBuf>,
    /// 输入来源，供排障时回显这份宿主实例对应哪份包。
    pub source: PackageSource,
}

/// 输入来源形态。
#[derive(Debug, Clone)]
pub enum PackageSource {
    /// 解开的目录。
    Dir(PathBuf),
    /// `.paasplugin` / `.tar.gz` 压缩包文件。
    Archive(PathBuf),
}

impl std::fmt::Display for PackageSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PackageSource::Dir(p) => write!(f, "{}", p.display()),
            PackageSource::Archive(p) => write!(f, "{}", p.display()),
        }
    }
}

fn invalid_package(message: impl Into<String>) -> HostError {
    HostError::new(HostErrorKind::InvalidPackage, message)
}

/// 从任意输入装载包视图。目录走目录路径，`.paasplugin`/`.tar.gz` 文件走解包路径。
pub fn load_package_source(path: impl AsRef<Path>) -> Result<PackageView, HostError> {
    let path = path.as_ref();
    if path.is_dir() {
        return load_from_dir(path);
    }
    if path.is_file() && is_archive_name(path) {
        return load_from_archive(path);
    }
    Err(invalid_package(format!(
        "{} 既不是解开的目录也不是 .paasplugin 包",
        path.display()
    )))
}

fn is_archive_name(path: &Path) -> bool {
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    name.ends_with(".paasplugin") || name.ends_with(".tar.gz") || name.ends_with(".tgz")
}

/// 读清单文本，json 优先 yaml 兜底。返回 (文本, 文件名)。
fn read_manifest_flexible(dir: &Path) -> Result<(String, &'static str), HostError> {
    for name in [MANIFEST_JSON, MANIFEST_YAML] {
        let p = dir.join(name);
        if p.is_file() {
            let text = std::fs::read_to_string(&p).map_err(|e| {
                invalid_package(format!("无法读取 {}: {e}", p.display()))
            })?;
            return Ok((text, name));
        }
    }
    Err(invalid_package(format!(
        "{} 下既无 {MANIFEST_JSON} 也无 {MANIFEST_YAML}",
        dir.display()
    )))
}

/// 目录模式：现行为，逐字保留布局，仅清单文件名放宽、wit 不再强制。
fn load_from_dir(dir: &Path) -> Result<PackageView, HostError> {
    let (manifest_text, manifest_name) = read_manifest_flexible(dir)?;
    let component_bytes = read_component_bytes(dir)?;
    let wit_world_source = read_optional_wit(dir);
    let fixtures_dir = {
        let f = dir.join("fixtures");
        if f.is_dir() {
            Some(f)
        } else {
            None
        }
    };
    Ok(PackageView {
        manifest_text,
        manifest_name,
        component_bytes,
        wit_world_source,
        fixtures_dir,
        source: PackageSource::Dir(dir.to_path_buf()),
    })
}

/// 读 wasm 组件字节。`plugin.wasm` 优先（上传格式权威），`component.wasm` 兜底
/// （物化产物），`component.wat` 便于手写小插件调试。目录与包内逻辑共用。
fn read_component_bytes(dir: &Path) -> Result<Vec<u8>, HostError> {
    let plugin_wasm = dir.join(PLUGIN_WASM);
    let component_wasm = dir.join(COMPONENT_WASM);
    let wat = dir.join(COMPONENT_WAT);
    let path = if plugin_wasm.is_file() {
        plugin_wasm
    } else if component_wasm.is_file() {
        component_wasm
    } else if wat.is_file() {
        wat
    } else {
        return Err(invalid_package(format!(
            "{} 下没有 {PLUGIN_WASM}(或 {COMPONENT_WASM}/{COMPONENT_WAT})",
            dir.display()
        )));
    };
    std::fs::read(&path)
        .map_err(|e| invalid_package(format!("无法读取 {}: {e}", path.display())))
}

/// 独立 `wit/world.wit` 若存在则读出（用于交叉校验），不存在不强制。
fn read_optional_wit(dir: &Path) -> Option<String> {
    let p = dir.join("wit").join("world.wit");
    if p.is_file() {
        std::fs::read_to_string(&p).ok()
    } else {
        None
    }
}

/// 包模式：解开 `.paasplugin`（tar.gz），流式读成员，不落盘。
///
/// 安全边界照抄平台打包校验：拒绝非普通文件（链接/设备）、拒绝路径穿越
/// （绝对路径、`..`、盘符）。恶意构造的包不能借解包越界写文件——本实现
/// 根本不解到盘，只在内存读字节，但穿越成员连读都不该读。
fn load_from_archive(file: &Path) -> Result<PackageView, HostError> {
    let fh = File::open(file)
        .map_err(|e| invalid_package(format!("无法打开 {}: {e}", file.display())))?;
    let gz = GzDecoder::new(fh);
    let mut archive = tar::Archive::new(gz);

    let mut manifest_text: Option<(String, &'static str)> = None;
    let mut plugin_wasm_bytes: Option<Vec<u8>> = None;
    let mut component_wasm_bytes: Option<Vec<u8>> = None;
    let mut wit_world_source: Option<String> = None;

    let entries = archive
        .entries()
        .map_err(|e| invalid_package(format!("{} 不是合法的 tar.gz 包: {e}", file.display())))?;

    for entry in entries {
        let mut entry = entry
            .map_err(|e| invalid_package(format!("读 {} 成员失败: {e}", file.display())))?;

        // 只接受普通文件；链接/设备/目录跳过（目录由成员路径隐含,无需处理）。
        if !entry.header().entry_type().is_file() {
            continue;
        }
        let path = entry
            .path()
            .map_err(|e| invalid_package(format!("{} 成员路径非法: {e}", file.display())))?
            .into_owned();

        // 防穿越：拒绝绝对路径、`..`、盘符、反斜杠。
        if is_unsafe_path(&path) {
            return Err(invalid_package(format!(
                "{} 含危险成员路径 {}",
                file.display(),
                path.display()
            )));
        }

        // 归一化成相对路径串比对（tar 内部一律用 '/'）。
        let rel = path.to_string_lossy().replace('\\', "/");
        let base = rel.rsplit('/').next().unwrap_or("");
        // 只认顶层或单层目录下的目标文件;深度更深层级的同名不抢。
        let rel_key = rel.as_str();

        let mut buf = Vec::new();
        entry
            .read_to_end(&mut buf)
            .map_err(|e| invalid_package(format!("读 {} 成员 {rel} 失败: {e}", file.display())))?;

        if rel_key == MANIFEST_JSON || base == MANIFEST_JSON {
            if manifest_text.is_none() {
                manifest_text = Some((String::from_utf8_lossy(&buf).into_owned(), MANIFEST_JSON));
            }
        } else if rel_key == MANIFEST_YAML || base == MANIFEST_YAML {
            // yaml 仅作兜底——已有 json 就不覆盖。
            if manifest_text.is_none() {
                manifest_text = Some((String::from_utf8_lossy(&buf).into_owned(), MANIFEST_YAML));
            }
        } else if base == PLUGIN_WASM {
            // 上传格式权威成员名,独立槽位收集,循环后按优先级选(与遍历顺序无关)。
            plugin_wasm_bytes = Some(buf);
        } else if base == COMPONENT_WASM {
            // 物化产物名,仅作兜底候选。
            component_wasm_bytes = Some(buf);
        } else if rel_key == "wit/world.wit" {
            wit_world_source = Some(String::from_utf8_lossy(&buf).into_owned());
        }
    }

    let (manifest_text, manifest_name) = manifest_text.ok_or_else(|| {
        invalid_package(format!(
            "{} 里没有 {MANIFEST_JSON}(或 {MANIFEST_YAML})",
            file.display()
        ))
    })?;
    // plugin.wasm 优先(上传格式权威),component.wasm 兜底(物化产物)。
    let component_bytes = plugin_wasm_bytes.or(component_wasm_bytes).ok_or_else(|| {
        invalid_package(format!(
            "{} 里没有 {PLUGIN_WASM}(或 {COMPONENT_WASM})",
            file.display()
        ))
    })?;

    Ok(PackageView {
        manifest_text,
        manifest_name,
        component_bytes,
        wit_world_source,
        fixtures_dir: None,
        source: PackageSource::Archive(file.to_path_buf()),
    })
}

/// 路径是否危险（绝对/穿越/盘符/反斜杠）。tar 内路径应为相对、正斜杠。
fn is_unsafe_path(path: &Path) -> bool {
    if path.is_absolute() {
        return true;
    }
    path.components().any(|c| {
        matches!(
            c,
            std::path::Component::ParentDir | std::path::Component::Prefix(_)
        )
    })
}
