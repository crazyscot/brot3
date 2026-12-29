#[derive(thiserror::Error, Debug)]
#[allow(missing_docs)]
#[doc(hidden)]
pub enum MainError {
    #[error("Shader directory cannot be specified when CARGO_MANIFEST_DIR is set")]
    ManifestShaderConflict,
    #[error("Missing shader directory in CARGO_MANIFEST_DIR mode (manifest={mp}, shader={shader})")]
    MissingShaderDirectory { mp: String, shader: String },
    #[error("Shader directory not found")]
    ShaderDirectoryNotFound,
    #[error("SPIRV tools {0} not found")]
    SpirvToolsNotFound(String),
    #[cfg(feature = "ui")]
    #[error(transparent)]
    EasyShaderRunner(#[from] easy_shader_runner::Error),
    #[error(transparent)]
    Render(#[from] crate::app::render::RenderError),
    #[error("User interface is not present in this build")]
    UilessBuild,
    #[error("Shader source directory not found, running with prebuilt shader")]
    FallbackToPrebuiltShader,
    #[error("WGSL debug output failed")]
    WgslDebugOutputFailed(String),
}
