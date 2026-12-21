use ort::session::{builder::GraphOptimizationLevel, Session};
use std::path::Path;

use ort::execution_providers::ExecutionProviderDispatch;

fn accelerator() -> Option<(&'static str, ExecutionProviderDispatch)> {
    #[cfg(all(target_os = "linux", feature = "linux-cuda"))]
    use ort::execution_providers::CUDAExecutionProvider as Provider;
    #[cfg(target_os = "macos")]
    use ort::execution_providers::CoreMLExecutionProvider as Provider;
    #[cfg(windows)]
    use ort::execution_providers::DirectMLExecutionProvider as Provider;

    #[cfg(any(
        windows,
        target_os = "macos",
        all(target_os = "linux", feature = "linux-cuda")
    ))]
    {
        use ort::execution_providers::ExecutionProvider;
        let provider = Provider::default();
        let name = match provider.name() {
            "DmlExecutionProvider" => "DirectMLExecutionProvider (DmlExecutionProvider)",
            name => name,
        };
        match provider.is_available() {
            Ok(true) => return Some((name, provider.build().error_on_failure())),
            Ok(false) => log::debug!("ONNX {name} unavailable"),
            Err(error) => log::warn!("ONNX {name} probe failed: {error}"),
        }
    }
    None
}

pub fn gpu_supported() -> bool {
    accelerator().is_some()
}

pub fn load(cpu: &Path, gpu: Option<&Path>, threads: usize) -> anyhow::Result<(Session, bool)> {
    if let Some((path, (name, provider))) = gpu.and_then(|path| accelerator().map(|ep| (path, ep)))
    {
        let accelerated = (|| {
            Session::builder()?
                .with_optimization_level(GraphOptimizationLevel::Level3)?
                .with_memory_pattern(false)?
                .with_parallel_execution(false)?
                .with_intra_threads(4)?
                .with_intra_op_spinning(false)?
                .with_execution_providers([provider])?
                .commit_from_file(path)
        })();
        match accelerated {
            Ok(session) => {
                log::info!(
                    "ONNX {}: {name} enabled (CPU fallback available)",
                    path.display()
                );
                return Ok((session, true));
            }
            Err(e) => log::warn!("ONNX {name} initialization failed, using CPU: {e}"),
        }
    }
    let session = Session::builder()?
        .with_optimization_level(GraphOptimizationLevel::Level3)?
        .with_intra_threads(threads)?
        .with_intra_op_spinning(false)?
        .commit_from_file(cpu)?;
    log::info!("ONNX {}: CPUExecutionProvider", cpu.display());
    Ok((session, false))
}
