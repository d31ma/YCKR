//! yckr — the bootstrap dispatcher.
//!
//! `yckr --kw|--k|--b|--h [--<flag>-version <v>] [--quiet] [--start-limit <seconds>] <args…>` picks a product engine
//! version (from the flag or the project's yckr.lock; for `--h` ~/.yckr/yckr.lock), downloads and
//! SHA-256-verifies it from its GitHub release when it is not cached, then runs it
//! with the remaining arguments. The launcher reads no argument after the first `--`: those
//! belong to the engine. `--<flag>-path <file>` runs a local build instead: no
//! version, no pin, no download; the file must exist and be executable. Without a version, a
//! pin or that flag, `engines.<engine>` in ~/.yckr/config.json names the local build. Long-running commands (`--kw serve|dev|preview|start`,
//! `--k serve`) stay supervised by yckr through api/launcher-protocol/v1; every other
//! command, also `--kw preview --static`, replaces yckr with the engine. `--start-limit` is the time a
//! supervised engine has to say hello (60 seconds without it). `yckr --kw --k start|serve|dev|preview <root>`
//! starts kyckr, waits for it, then starts kwyckr and supervises both; `test` and `doctor`
//! run kyckr, then kwyckr. A bare `yckr doctor` (no product flag) is the same as
//! `yckr --kw --k doctor`. It owns no product code.

mod combined_form;
mod combined_supervisor;
mod computer_pin;
mod control_connection;
mod control_message;
mod control_token;
mod engine_checksum;
mod engine_download;
mod engine_lock;
mod engine_name;
mod engine_start;
mod engine_version;
mod launch_arguments;
mod local_build;
mod machine_engine;
mod pin_file;
mod product_exit;
mod product_process;
mod restart_policy;
mod run_end;
mod sequential_run;
mod start_deadline;
mod start_limit;
mod started;
mod static_preview;
mod status_lines;
mod status_poll;
mod stop_end;
mod stop_signal;
mod supervised_product;
mod supervision;
mod supervision_end;
mod supervisor;
mod supervisor_hooks;
mod terminal_line;
mod version_line;

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use yckr_contracts::LauncherRefusals;
use yckr_core::machine_config::MachineConfig;

use combined_form::CombinedForm;
use combined_supervisor::CombinedSupervisor;
use computer_pin::ComputerPin;
use engine_checksum::EngineChecksum;
use engine_download::EngineDownload;
use engine_lock::EngineLock;
use engine_name::EngineName;
use engine_start::EngineStart;
use engine_version::EngineVersion;
use launch_arguments::LaunchArguments;
use local_build::LocalBuild;
use machine_engine::MachineEngine;
use pin_file::{PinFile, PinSearch};
use sequential_run::SequentialRun;
use start_limit::StartLimit;
use supervised_product::SupervisedProduct;
use supervision::Supervision;
use supervisor::Supervisor;
use version_line::VersionLine;

struct Product {
    flag: &'static str,
    repo: &'static str,
    engine: &'static str,
}

struct Choice {
    version: String,
    pinned_checksum: Option<String>,
}

enum Selection {
    Released(Choice),
    Local(PathBuf),
}

const FRONTEND: &Product = &PRODUCTS[0];
const BACKEND: &Product = &PRODUCTS[1];

const PRODUCTS: [Product; 4] = [
    Product {
        flag: "kw",
        repo: "KWYCKR",
        engine: "kwyckr",
    },
    Product {
        flag: "k",
        repo: "KYCKR",
        engine: "kyckr",
    },
    Product {
        flag: "b",
        repo: "BYCKR",
        engine: "byckr",
    },
    Product {
        flag: ComputerPin::FLAG,
        repo: "HYCKR",
        engine: "hyckr",
    },
];

struct Prepared {
    flag_version: Option<String>,
    flag_path: Option<String>,
    arguments: Vec<String>,
    quiet: bool,
    restarts: bool,
    start_limit: StartLimit,
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    if CombinedForm::requested(&args) || CombinedForm::bare_doctor(&args, &product_flags()) {
        return combined(&args);
    }
    let for_launcher = LaunchArguments::for_launcher(&args);
    let Some(product) = PRODUCTS
        .iter()
        .find(|p| for_launcher.iter().any(|a| a == &format!("--{}", p.flag)))
    else {
        return launcher_only(&args);
    };

    let arguments = match LaunchArguments::parse(&args, product.flag) {
        Ok(parsed) => parsed,
        Err(e) => {
            eprintln!("yckr: {e}");
            return ExitCode::from(2);
        }
    };
    let start_limit = match StartLimit::from_flag(arguments.start_limit.as_deref()) {
        Ok(limit) => limit,
        Err(e) => {
            eprintln!("yckr: {e}");
            return ExitCode::from(2);
        }
    };
    let supervised = Supervision::applies(product.flag, &arguments.rest);
    let prepared = Prepared {
        flag_version: arguments.version,
        flag_path: arguments.path,
        arguments: arguments.rest,
        quiet: arguments.quiet,
        restarts: true,
        start_limit,
    };
    let engine = match prepare(product, prepared) {
        Ok(engine) => engine,
        Err((code, e)) => {
            eprintln!("yckr: {e}");
            return ExitCode::from(code);
        }
    };

    if supervised {
        return Supervisor::run(engine);
    }
    if !engine.quiet {
        eprintln!(
            "{}",
            VersionLine::text(
                engine.name,
                &engine.version,
                &engine.checksum,
                &engine.binary
            )
        );
    }
    EngineStart::run(&engine.binary, engine.arguments)
}

fn combined(args: &[String]) -> ExitCode {
    let parsed = LaunchArguments::parse(args, FRONTEND.flag).and_then(|frontend| {
        Ok((
            LaunchArguments::parse(&frontend.rest, BACKEND.flag)?,
            StartLimit::from_flag(frontend.start_limit.as_deref())?,
            frontend,
        ))
    });
    let (backend_arguments, start_limit, frontend_arguments) = match parsed {
        Ok(parsed) => parsed,
        Err(e) => {
            eprintln!("yckr: {e}");
            return ExitCode::from(2);
        }
    };
    let rest = backend_arguments.rest;
    if let Some(refusal) = CombinedForm::refusal(&rest) {
        eprintln!("yckr: {refusal}");
        return ExitCode::from(LauncherRefusals::EXIT_CODE.try_into().unwrap_or(2));
    }
    let quiet = frontend_arguments.quiet || backend_arguments.quiet;
    let sequential = CombinedForm::runs_in_sequence(&rest);
    let backend_rest = if sequential {
        rest.clone()
    } else {
        CombinedForm::backend_arguments(&rest)
    };
    let engines = prepare(
        BACKEND,
        Prepared {
            flag_version: backend_arguments.version,
            flag_path: backend_arguments.path,
            arguments: backend_rest,
            quiet,
            restarts: true,
            start_limit,
        },
    )
    .and_then(|backend| {
        let frontend = prepare(
            FRONTEND,
            Prepared {
                flag_version: frontend_arguments.version,
                flag_path: frontend_arguments.path,
                arguments: rest,
                quiet,
                restarts: false,
                start_limit,
            },
        )?;
        Ok((backend, frontend))
    });
    let (backend, frontend) = match engines {
        Ok(engines) => engines,
        Err((code, e)) => {
            eprintln!("yckr: {e}");
            return ExitCode::from(code);
        }
    };
    if sequential {
        return SequentialRun::run([&backend, &frontend]);
    }
    CombinedSupervisor::run(backend, frontend)
}

fn product_flags() -> Vec<&'static str> {
    PRODUCTS.iter().map(|product| product.flag).collect()
}

fn pin_flags(product: &Product) -> Vec<&'static str> {
    let of_the_computer = ComputerPin::owns(product.flag);
    product_flags()
        .into_iter()
        .filter(|flag| ComputerPin::owns(flag) == of_the_computer)
        .collect()
}

fn pin_search(product: &Product) -> Result<PinSearch, String> {
    if ComputerPin::owns(product.flag) {
        return Ok(ComputerPin::search());
    }
    let start = env::current_dir().map_err(|e| format!("cannot read the current folder: {e}"))?;
    Ok(PinFile::search(&start))
}

fn pin_name(product: &Product) -> &'static str {
    if ComputerPin::owns(product.flag) {
        return ComputerPin::SHOWN_PATH;
    }
    PinFile::FILE_NAME
}

fn prepare(product: &Product, prepared: Prepared) -> Result<SupervisedProduct, (u8, String)> {
    LocalBuild::refuse_both(
        product.flag,
        prepared.flag_path.as_deref(),
        prepared.flag_version.as_deref(),
    )
    .map_err(|e| (2, e))?;
    if let Some(path) = prepared.flag_path.clone() {
        let source = format!("--{}-path", product.flag);
        return prepare_local(product, prepared, &source, &path);
    }
    let machine =
        MachineConfig::load().map_err(|failure| (2, failure.to_string().trim_end().to_owned()))?;
    let selection =
        select(product, prepared.flag_version.as_deref(), &machine).map_err(|e| (2, e))?;
    match selection {
        Selection::Released(choice) => prepare_released(product, prepared, choice, &machine),
        Selection::Local(path) => prepare_local(
            product,
            prepared,
            &MachineEngine::setting(product.engine),
            &path.to_string_lossy(),
        ),
    }
}

fn prepare_released(
    product: &Product,
    prepared: Prepared,
    choice: Choice,
    machine: &MachineConfig,
) -> Result<SupervisedProduct, (u8, String)> {
    let pinned = choice.pinned_checksum.as_deref();
    let release_base = machine.launcher_release_base();
    EngineDownload::require_pin_for_other_host(product.flag, product.engine, pinned, release_base)
        .map_err(|e| (2, e))?;
    let binary = checked_engine(product, &choice, machine).map_err(|e| (1, e))?;
    let checksum = recorded_checksum(&binary);
    Ok(SupervisedProduct {
        name: product.engine,
        binary,
        arguments: prepared.arguments,
        version: choice.version,
        checksum,
        quiet: prepared.quiet,
        restarts: prepared.restarts,
        start_limit: prepared.start_limit,
    })
}

fn prepare_local(
    product: &Product,
    prepared: Prepared,
    source: &str,
    path: &str,
) -> Result<SupervisedProduct, (u8, String)> {
    let binary = LocalBuild::checked(source, path).map_err(|e| (2, e))?;
    let checksum = LocalBuild::checksum(&binary).map_err(|e| (1, e))?;
    Ok(SupervisedProduct {
        name: product.engine,
        binary,
        arguments: prepared.arguments,
        version: LocalBuild::VERSION.to_owned(),
        checksum,
        quiet: prepared.quiet,
        restarts: prepared.restarts,
        start_limit: prepared.start_limit,
    })
}

fn launcher_only(args: &[String]) -> ExitCode {
    let asks_version = matches!(args, [only] if only == "--version" || only == "-v");
    if asks_version {
        println!("yckr {}", yckr_contracts::PRODUCT_VERSION);
        return ExitCode::SUCCESS;
    }
    eprintln!(
        "usage: yckr --kw|--k|--b|--h [--<flag>-version <version>] [--quiet] [--start-limit <seconds>] <args…>"
    );
    eprintln!(
        "       yckr --kw|--k|--b|--h --<flag>-path <file> [--quiet] [--start-limit <seconds>] <args…>   (a local build; never downloads)"
    );
    eprintln!(
        "       yckr --kw|--k|--b <args…>   (no version and no pin: runs the local build that engines.kwyckr, engines.kyckr or engines.byckr names in {})",
        MachineConfig::SHOWN_PATH
    );
    eprintln!("       yckr doctor [root] [flags]");
    eprintln!("       yckr --version");
    ExitCode::from(2)
}

fn select(
    product: &Product,
    from_flag: Option<&str>,
    machine: &MachineConfig,
) -> Result<Selection, String> {
    if let Some(flagged) = from_flag {
        return Ok(Selection::Released(Choice {
            version: EngineVersion::normalize(flagged)?,
            pinned_checksum: None,
        }));
    }
    let search = pin_search(product)?;
    let Some(path) = search.file else {
        return local_selection(product, machine)
            .ok_or_else(|| missing_version(product, None, &search.looked_in));
    };
    let pin = PinFile::read(&path, &pin_flags(product))?;
    let Some(version) = pin.version_for(product.flag) else {
        return local_selection(product, machine)
            .ok_or_else(|| missing_version(product, Some(&pin.path), &search.looked_in));
    };
    let platform = EngineName::platform(env::consts::OS, env::consts::ARCH);
    Ok(Selection::Released(Choice {
        version: version.to_owned(),
        pinned_checksum: pin.checksum_for(product.flag, &platform).map(str::to_owned),
    }))
}

fn local_selection(product: &Product, machine: &MachineConfig) -> Option<Selection> {
    MachineEngine::path(product.engine, machine).map(|path| Selection::Local(path.to_path_buf()))
}

fn local_build_help(product: &Product) -> String {
    if ComputerPin::owns(product.flag) {
        return format!("--{}-path <file>", product.flag);
    }
    format!(
        "--{}-path <file> or {}",
        product.flag,
        MachineEngine::setting(product.engine)
    )
}

fn missing_version(product: &Product, pin: Option<&Path>, looked_in: &[PathBuf]) -> String {
    let folders: Vec<String> = looked_in.iter().map(|f| f.display().to_string()).collect();
    let found = pin.map_or_else(
        || {
            format!(
                "yckr looked for {} in: {}",
                PinFile::FILE_NAME,
                folders.join(", ")
            )
        },
        |path| {
            format!(
                "{} has no {} line in [engines]",
                path.display(),
                product.flag
            )
        },
    );
    format!(
        "no {} engine version for this start. Give one with --{}-version <version>, or pin it in {} ([engines] {} = \"<version>\"). A local build needs no version: name it with {}. {found}",
        product.repo,
        product.flag,
        pin_name(product),
        product.flag,
        local_build_help(product)
    )
}

fn checked_engine(
    product: &Product,
    choice: &Choice,
    machine: &MachineConfig,
) -> Result<PathBuf, String> {
    let dir = cache_dir(
        product,
        &choice.version,
        machine.launcher_engine_cache_dir(),
    );
    fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let _lock = EngineLock::take(&dir)?;
    let bin = engine_binary(product, choice, &dir, machine.launcher_release_base())?;
    EngineChecksum::verify(&bin)?;
    if let Some(pinned) = &choice.pinned_checksum {
        EngineChecksum::verify_pinned(&bin, pinned)?;
    }
    Ok(bin)
}

fn recorded_checksum(bin: &Path) -> String {
    fs::read_to_string(EngineChecksum::record_path(bin))
        .map(|text| text.trim().to_owned())
        .unwrap_or_default()
}

fn engine_binary(
    product: &Product,
    choice: &Choice,
    dir: &Path,
    release_base: Option<&str>,
) -> Result<PathBuf, String> {
    let cached = EngineName::this_cached(product.engine);
    let bin = dir.join(&cached);
    if EngineChecksum::is_recorded(&bin) {
        return Ok(bin);
    }
    let asset = EngineName::this_asset(product.engine);
    let download = EngineDownload {
        repo: product.repo,
        flag: product.flag,
        engine: product.engine,
        version: &choice.version,
        asset: &asset,
        pinned_checksum: choice.pinned_checksum.as_deref(),
        release_base,
    };
    download.install(&bin, &dir.join(format!(".{cached}.partial")))?;
    Ok(bin)
}

fn cache_dir(product: &Product, version: &str, engine_cache: Option<&Path>) -> PathBuf {
    let root = engine_cache.map_or_else(home_cache, Path::to_path_buf);
    root.join(product.flag)
        .join(version)
        .join(EngineName::platform(env::consts::OS, env::consts::ARCH))
}

fn home_cache() -> PathBuf {
    if let Ok(dir) = env::var("XDG_CACHE_HOME") {
        return PathBuf::from(dir).join("yckr");
    }
    if let Ok(home) = env::var("HOME") {
        return Path::new(&home).join("Library/Caches/yckr");
    }
    PathBuf::from(".yckr")
}
