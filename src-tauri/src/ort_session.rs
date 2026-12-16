use ort::session::{builder::GraphOptimizationLevel, Session};
use std::path::Path;

pub fn gpu_supported() -> bool {
    #[cfg(target_os = "windows")]
    {
        use ort::execution_providers::{DirectMLExecutionProvider, ExecutionProvider};
        DirectMLExecutionProvider::default()
            .is_available()
            .unwrap_or(false)
    }
    #[cfg(not(target_os = "windows"))]
    false
}

pub fn load(cpu: &Path, gpu: Option<&Path>, threads: usize) -> anyhow::Result<(Session, bool)> {
    #[cfg(target_os = "windows")]
    if let Some(path) = gpu.filter(|_| gpu_supported()) {
        use ort::execution_providers::DirectMLExecutionProvider;
        let accelerated = (|| {
            Session::builder()?
                .with_optimization_level(GraphOptimizationLevel::Level3)?
                .with_memory_pattern(false)?
                .with_parallel_execution(false)?
                .with_intra_threads(4)?
                .with_intra_op_spinning(false)?
                .with_execution_providers([DirectMLExecutionProvider::default()
                    .build()
                    .error_on_failure()])?
                .commit_from_file(path)
        })();
        match accelerated {
            Ok(session) => {
                log::info!("ONNX {}: DirectMLExecutionProvider", path.display());
                return Ok((session, true));
            }
            Err(e) => log::warn!("DirectML initialization failed: {e}"),
        }
    }
    let _ = gpu;
    let session = Session::builder()?
        .with_optimization_level(GraphOptimizationLevel::Level3)?
        .with_intra_threads(threads)?
        .with_intra_op_spinning(false)?
        .commit_from_file(cpu)?;
    log::info!("ONNX {}: CPUExecutionProvider", cpu.display());
    Ok((session, false))
}
