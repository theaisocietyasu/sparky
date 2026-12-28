//! The child process of WasmSandbox: loads the packages and runs one bash command over a folder.

// this runs in the child process: the engine starts itself again with "sandbox-run" as the first
// argument. one binary, two jobs, nothing extra to install.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use wasmer_config::package::PackageId;
use wasmer_wasix::PluggableRuntime;
use wasmer_wasix::UnsupportedVirtualNetworking;
use wasmer_wasix::bin_factory::BinaryPackage;
use wasmer_wasix::runners::MappedDirectory;
use wasmer_wasix::runners::wasi::{RuntimeOrEngine, WasiRunner};
use wasmer_wasix::runtime::module_cache::{FileSystemCache, ModuleCache, SharedCache};
use wasmer_wasix::runtime::package_loader::BuiltinPackageLoader;
use wasmer_wasix::runtime::resolver::{InMemorySource, PackageSummary};
use wasmer_wasix::runtime::task_manager::tokio::TokioTaskManager;
use wasmer_wasix::virtual_fs::{
    ArcFile, AsyncReadExt, AsyncSeekExt, BufferFile, NullFile, VirtualFile,
};
use wasmer_wasix::{WasiError, WasiRuntimeError};

/// Subcommand the engine runs itself under to be the child.
pub const SUBCOMMAND: &str = "sandbox-run";

/// Guest path the student folder is mapped to.
pub const GUEST_WORK: &str = "/work";

/// Package that runs the command. Every other package is put on its PATH.
pub const SHELL: &str = "wasmer/bash";

/// Exit status of a child that could not run the command at all.
pub const SETUP_FAILED: i32 = 125;

/// Bytes of each stream kept when the engine passed no usable cap.
const DEFAULT_CAP_BYTES: usize = 16_384;

/// Set before every command. bash in WASIX does not read the environment it is given.
const ENVIRONMENT: &str = "HOME=/work PYTHON_COLORS=0 NO_COLOR=1 TERM=dumb";

/// The folders a run reads and writes.
#[derive(Debug, Clone, Copy)]
pub struct RunFolders<'a> {
    /// The packages, each file named namespace__name@version.webc.
    pub packages: &'a Path,
    /// Compiled modules.
    pub cache: &'a Path,
    /// The student folder, mapped to GUEST_WORK.
    pub work: &'a Path,
}

/// What the command printed and how it ended.
#[derive(Debug)]
pub struct Ran {
    /// Exit status of the command.
    pub exit_code: i32,
    /// Standard output, cut at the cap.
    pub stdout: Vec<u8>,
    /// Standard error, cut at the cap.
    pub stderr: Vec<u8>,
}

/// Why the command did not run.
#[derive(Debug, thiserror::Error)]
pub enum RunError {
    /// The packages or the runtime could not be set up.
    #[error("{0}")]
    Setup(String),
}

fn setup_error(error: impl std::fmt::Display) -> RunError {
    RunError::Setup(error.to_string())
}

/// Runs the child: args are packages, cache and work folders and an output cap; stdin is the command.
pub fn main(args: &[String]) -> i32 {
    let [packages, cache, work, cap] = args else {
        let _ = writeln!(
            std::io::stderr(),
            "usage: {SUBCOMMAND} PACKAGES CACHE WORK CAP"
        );
        return SETUP_FAILED;
    };
    let mut command = String::new();
    if std::io::stdin().read_to_string(&mut command).is_err() {
        return SETUP_FAILED;
    }
    let folders = RunFolders {
        packages: Path::new(packages),
        cache: Path::new(cache),
        work: Path::new(work),
    };
    match run(folders, &command, cap.parse().unwrap_or(DEFAULT_CAP_BYTES)) {
        Ok(ran) => {
            let _ = std::io::stdout().write_all(&ran.stdout);
            let _ = std::io::stderr().write_all(&ran.stderr);
            ran.exit_code
        }
        Err(error) => {
            let _ = writeln!(std::io::stderr(), "sandbox: {error}");
            SETUP_FAILED
        }
    }
}

/// Runs command with bash over the work folder, every package on its PATH and no network.
pub fn run(folders: RunFolders<'_>, command: &str, cap: usize) -> Result<Ran, RunError> {
    let tokio = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(setup_error)?;
    tokio.block_on(async {
        let mut runtime = build_runtime(folders.cache);
        let files = load_packages(folders.packages, &mut runtime)?;
        let Some(shell) = files.get(SHELL) else {
            return Err(setup_error(format!(
                "no {SHELL} package in {}",
                folders.packages.display()
            )));
        };
        let shell = open_package(shell, &runtime).await?;
        let mut tools = Vec::new();
        for (name, path) in &files {
            if name != SHELL {
                tools.push(open_package(path, &runtime).await?);
            }
        }
        run_shell(runtime, shell, tools, folders.work, command, cap).await
    })
}

/// The registry name and version of a file named namespace__name@version.webc.
pub fn package_id(path: &Path) -> Option<(String, semver::Version)> {
    let stem = path.file_name()?.to_str()?.strip_suffix(".webc")?;
    let (name, version) = stem.split_once('@')?;
    let (namespace, name) = name.split_once("__")?;
    let version = semver::Version::parse(version).ok()?;
    Some((format!("{namespace}/{name}"), version))
}

/// A runtime that compiles once, keeps what it compiled in cache, and has no network.
fn build_runtime(cache: &Path) -> PluggableRuntime {
    let tasks = Arc::new(TokioTaskManager::new(tokio::runtime::Handle::current()));
    let mut runtime = PluggableRuntime::new(Arc::clone(&tasks) as Arc<_>);
    let compiler = wasmer::sys::Cranelift::default();
    runtime.set_engine(wasmer::sys::EngineBuilder::new(compiler).engine().into());
    runtime.set_networking_implementation(UnsupportedVirtualNetworking::default());
    runtime
        .set_module_cache(SharedCache::default().with_fallback(FileSystemCache::new(cache, tasks)));
    runtime
}

/// The packages in folder by registry name, loaded into the runtime source and loader.
fn load_packages(
    folder: &Path,
    runtime: &mut PluggableRuntime,
) -> Result<HashMap<String, PathBuf>, RunError> {
    let mut source = InMemorySource::new();
    let loader = BuiltinPackageLoader::new();
    let mut files = HashMap::new();
    for entry in std::fs::read_dir(folder).map_err(setup_error)? {
        let path = entry.map_err(setup_error)?.path();
        let Some((name, version)) = package_id(&path) else {
            continue;
        };
        let mut summary = PackageSummary::from_webc_file(&path).map_err(setup_error)?;
        summary.pkg.id = PackageId::new_named(name.clone(), version);
        let container = wasmer_package::utils::from_disk(&path).map_err(setup_error)?;
        loader.insert_cached(summary.dist.webc_sha256, &container);
        source.add(summary);
        files.insert(name, path);
    }
    runtime.set_source(source);
    runtime.set_package_loader(loader);
    Ok(files)
}

/// One package, ready to run.
async fn open_package(path: &Path, runtime: &PluggableRuntime) -> Result<BinaryPackage, RunError> {
    let container = wasmer_package::utils::from_disk(path).map_err(setup_error)?;
    BinaryPackage::from_webc(&container, runtime)
        .await
        .map_err(setup_error)
}

/// Runs the command with bash and the tools beside it, and collects what it printed.
async fn run_shell(
    runtime: PluggableRuntime,
    shell: BinaryPackage,
    tools: Vec<BinaryPackage>,
    work: &Path,
    command: &str,
    cap: usize,
) -> Result<Ran, RunError> {
    let stdout = ArcFile::new(Box::<BufferFile>::default());
    let stderr = ArcFile::new(Box::<BufferFile>::default());
    let (guest_stdout, guest_stderr) = (stdout.clone(), stderr.clone());
    let script = format!("export {ENVIRONMENT}\n{command}");
    let workspace = MappedDirectory {
        host: work.to_path_buf(),
        guest: GUEST_WORK.into(),
    };
    let ended = tokio::task::spawn_blocking(move || {
        WasiRunner::new()
            .with_args(["-c", script.as_str()])
            .with_injected_packages(tools)
            .with_mapped_directories([workspace])
            .with_current_dir(GUEST_WORK)
            .with_stdin(Box::<NullFile>::default())
            .with_stdout(Box::new(guest_stdout) as Box<dyn VirtualFile + Send + Sync>)
            .with_stderr(Box::new(guest_stderr) as Box<dyn VirtualFile + Send + Sync>)
            .run_command("bash", &shell, RuntimeOrEngine::Runtime(Arc::new(runtime)))
    })
    .await
    .map_err(setup_error)?;
    let exit_code = match ended {
        Ok(()) => 0,
        Err(error) => exit_code_of(&error).ok_or_else(|| setup_error(format!("{error:#}")))?,
    };
    Ok(Ran {
        exit_code,
        stdout: drain(stdout, cap).await,
        stderr: drain(stderr, cap).await,
    })
}

/// The exit status a run that ended with a non-zero code carries.
fn exit_code_of(error: &anyhow::Error) -> Option<i32> {
    for cause in error.chain() {
        if let Some(WasiError::Exit(code)) = cause.downcast_ref::<WasiError>() {
            return Some(code.raw());
        }
        if let Some(error) = cause.downcast_ref::<WasiRuntimeError>()
            && let Some(code) = error.as_exit_code()
        {
            return Some(code.raw());
        }
    }
    None
}

/// The first cap bytes written to file.
async fn drain(mut file: ArcFile<BufferFile>, cap: usize) -> Vec<u8> {
    let mut bytes = Vec::new();
    if file.rewind().await.is_ok() {
        let _ = file.read_to_end(&mut bytes).await;
    }
    bytes.truncate(cap);
    bytes
}
