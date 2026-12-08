//! `paas-plugin-host` —— 本地模拟宿主的开发者入口(svc-plugin-registry#15 第9步①)。
//!
//! 这个 bin 只做参数解析与打印;宿主逻辑全在库的 `local_host` 模块,保持库可被
//! 其他工具复用。开发者在插件工程目录里:
//!
//! ```text
//! paas-plugin-host check    --package ./dist/plugin.paasplugin
//! paas-plugin-host describe --package ./dist            # 解开的目录也行
//! paas-plugin-host run      --package ./dist --input "{\"op\":\"echo\"}"
//! ```
//!
//! 退出码即裁决:0 成功,非 0 失败并指明类别 —— 和库的错误分类一致,
//! 不让「跑挂了」糊成一个含糊的非零。

use std::path::PathBuf;
use std::process::ExitCode;

use sdk_rust_wasm_plugin::local_host::{
    HostError, HostErrorKind, HostOptions, LakeMode, LocalPluginHost,
};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(CliError::Usage(msg)) => {
            eprintln!("用法错误: {msg}\n\n{USAGE}");
            ExitCode::from(2)
        }
        Err(CliError::Host(e)) => {
            eprintln!("{e}");
            // 用退出码区分错误大类,便于脚本断言。映射与 reason_code 一致。
            ExitCode::from(match e.kind() {
                HostErrorKind::InvalidPackage | HostErrorKind::InvalidComponent => 3,
                HostErrorKind::InstantiateFailed | HostErrorKind::DependencyDenied => 4,
                HostErrorKind::Guest => 5,
                HostErrorKind::FuelExhausted | HostErrorKind::Timeout => 6,
                HostErrorKind::Trap | HostErrorKind::ResourceLimit | HostErrorKind::Internal => 7,
            })
        }
    }
}

const USAGE: &str = "\
paas-plugin-host <命令> --package <包或目录> [选项]

命令:
  check      只校验不跑:清单 schema、WIT 导出签名、wasm 校验、授权 import 形状
  describe   装载并打印组件自述(describe())与装载信息
  run        调一次 run(),打印插件输出与宿主日志

选项:
  --package <路径>     平台产物 .paasplugin 文件(tar.gz),或解开的目录。
                       清单 json/yaml 双认可(平台是 plugin-manifest.json);
                       目录模式下 component.wasm 也可为 component.wat 便于手写调试
  --input <JSON>       run 的输入(缺省从 stdin 读)
  --grant-keyvalue     模拟平台授予 wasi:keyvalue(缺省不授,plugin-keyvalue 组件将被拒)
  --lake-fixture <目录> 用该目录 fixtures 应答 lake-summary(缺省 fail-closed)
  --fixture-root <目录> fixture 根目录(缺省目录模式下的 <package>/fixtures;包模式需显式给)
";

enum CliError {
    Usage(String),
    Host(HostError),
}

impl From<HostError> for CliError {
    fn from(e: HostError) -> Self {
        CliError::Host(e)
    }
}

fn run(args: &[String]) -> Result<(), CliError> {
    let command = args.first().map(String::as_str).unwrap_or("");
    if !matches!(command, "check" | "describe" | "run") {
        return Err(CliError::Usage(format!(
            "未知命令 `{}`(期望 check/describe/run)",
            if command.is_empty() { "(空)" } else { command }
        )));
    }

    let mut package: Option<PathBuf> = None;
    let mut input: Option<String> = None;
    let mut grant_keyvalue = false;
    let mut lake_fixture: Option<PathBuf> = None;
    let mut fixture_root: Option<PathBuf> = None;

    let mut i = 1;
    while i < args.len() {
        let flag = args[i].as_str();
        let mut take = |name: &str| -> Result<String, CliError> {
            i += 1;
            args.get(i)
                .cloned()
                .ok_or_else(|| CliError::Usage(format!("{name} 缺值")))
        };
        match flag {
            "--package" => package = Some(PathBuf::from(take("--package")?)),
            "--input" => input = Some(take("--input")?),
            "--grant-keyvalue" => grant_keyvalue = true,
            "--lake-fixture" => lake_fixture = Some(PathBuf::from(take("--lake-fixture")?)),
            "--fixture-root" => fixture_root = Some(PathBuf::from(take("--fixture-root")?)),
            other => return Err(CliError::Usage(format!("未知选项 `{other}`"))),
        }
        i += 1;
    }

    let package = package.ok_or_else(|| CliError::Usage("缺 --package".into()))?;

    let options = HostOptions {
        grant_keyvalue,
        lake: match &lake_fixture {
            Some(dir) => LakeMode::Fixture(dir.clone()),
            None => LakeMode::DenyAll,
        },
        fixture_root,
        identity: None,
    };

    // check 与 describe/run 同一装载路径 —— 「校验」不是另一套宽松规则,
    // 而是同一条装载管线走到哪一步。check 只到装载成功为止,不调用。
    let host = LocalPluginHost::load(&package, options)?;

    match command {
        "check" => {
            let l = host.loaded();
            println!("校验通过:");
            println!("  sha256      {}", l.sha256);
            println!("  size_bytes  {}", l.size_bytes);
            println!(
                "  keyvalue    {}",
                if l.grant_keyvalue {
                    "granted"
                } else {
                    "denied"
                }
            );
            println!("  load_micros {}", l.load_micros);
            Ok(())
        }
        "describe" => {
            println!("{}", host.describe());
            Ok(())
        }
        "run" => {
            let input_bytes = match input {
                Some(text) => text.into_bytes(),
                None => {
                    use std::io::Read;
                    let mut buf = Vec::new();
                    std::io::stdin()
                        .read_to_end(&mut buf)
                        .map_err(|e| CliError::Usage(format!("从 stdin 读输入失败: {e}")))?;
                    buf
                }
            };

            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .map_err(|e| HostError::internal(format!("起 runtime 失败: {e}")))?;

            match rt.block_on(host.invoke(&input_bytes)) {
                Ok(outcome) => {
                    println!("{}", String::from_utf8_lossy(&outcome.output));
                    if !outcome.logs.is_empty() {
                        eprintln!("\n── 插件日志({} 行)──", outcome.logs.len());
                        for line in &outcome.logs {
                            eprintln!("{}", line);
                        }
                    }
                    eprintln!(
                        "\nfuel_used={} wall_micros={}",
                        outcome.fuel_used, outcome.wall_micros
                    );
                    Ok(())
                }
                Err(e) => Err(CliError::Host(e)),
            }
        }
        _ => unreachable!("命令已在开头校验"),
    }
}

// 输入 fixture 经 HostOptions 装配,库内 FixtureStore 负责读取;CLI 不直接操作它。
