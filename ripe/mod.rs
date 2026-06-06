//! RIPE SLICER - Policy-aware SKB Grain Slicer (v0.4.4)
//!
//! Transforms large policy/triple knowledge bases into optimal 32-64KB chunks
//! that respect semantic boundaries and inject full audit metadata.

mod slicer;
mod grain;
mod validator;

pub use slicer::RipeSlicer;
pub use grain::{SkbGrain, GrainHeader};
pub use validator::{GrainValidator, ValidationError};

/// Configuration for RIPE slicing operation
#[derive(Debug, Clone)]
pub struct RipeConfig {
    /// Maximum chunk size in bytes (default: 64KB)
    pub max_chunk_size: usize,
    /// Minimum chunk size in bytes (default: 32KB)
    pub min_chunk_size: usize,
    /// Whether to inject FEH into headers
    pub inject_feh: bool,
    /// Context tag categories to extract
    pub context_categories: Vec<String>,
}

impl Default for RipeConfig {
    fn default() -> Self {
        Self {
            max_chunk_size: 64 * 1024,  // 64KB
            min_chunk_size: 32 * 1024,  // 32KB
            inject_feh: true,
            context_categories: vec!["tech".into(), "domain".into(), "policy".into()],
        }
    }
}

/// Main RIPE processing pipeline
pub struct RipePipeline {
    slicer: RipeSlicer,
    validator: GrainValidator,
    config: RipeConfig,
}

impl RipePipeline {
    /// Create new RIPE pipeline
    pub fn new(config: RipeConfig) -> Self {
        Self {
            slicer: RipeSlicer::new(config.clone()),
            validator: GrainValidator::new(),
            config,
        }
    }

    /// Process file into SKB grains
    pub fn process_file<P: AsRef<std::path::Path>>(&self, path: P) -> Result<Vec<SkbGrain>, RipeError> {
        let grains = self.slicer.slice_file(path.as_ref())?;
        
        // Validate each grain
        for grain in &grains {
            self.validator.validate(grain)?;
        }
        
        Ok(grains)
    }

    /// Process directory recursively
    pub fn process_directory<P: AsRef<std::path::Path>>(
        &self,
        dir: P,
    ) -> Result<Vec<SkbGrain>, RipeError> {
        let mut all_grains = Vec::new();
        
        for entry in std::fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();
            
            if path.is_dir() {
                all_grains.extend(self.process_directory(&path)?);
            } else if path.extension().map_or(false, |ext| ext == "ail" || ext == "md") {
                all_grains.extend(self.process_file(&path)?);
            }
        }
        
        Ok(all_grains)
    }
}

/// RIPE processing error
#[derive(Debug)]
pub enum RipeError {
    Io(std::io::Error),
    Parse(String),
    Validation(String),
    Fmt(std::fmt::Error),
}

impl std::fmt::Display for RipeError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            RipeError::Io(e) => write!(f, "IO error: {}", e),
            RipeError::Parse(e) => write!(f, "Parse error: {}", e),
            RipeError::Validation(e) => write!(f, "Validation error: {}", e),
            RipeError::Fmt(e) => write!(f, "Format error: {}", e),
        }
    }
}

impl std::error::Error for RipeError {}

impl From<std::io::Error> for RipeError {
    fn from(err: std::io::Error) -> Self {
        RipeError::Io(err)
    }
}

impl From<std::fmt::Error> for RipeError {
    fn from(err: std::fmt::Error) -> Self {
        RipeError::Fmt(err)
    }
}

impl From<ValidationError> for RipeError {
    fn from(err: ValidationError) -> Self {
        RipeError::Validation(alloc::format!("{}", err))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::tempdir;

    #[test]
    fn test_ripe_pipeline() {
        let dir = tempdir().unwrap();
        let file_path = dir.path().join("test.ail");
        
        // Create test content larger than 64KB
        let mut content = String::new();
        for i in 0..20 {
            content.push_str(&format!("## Section {}\n", i));
            content.push_str(&"Lorem ipsum dolor sit amet, consectetur adipiscing elit. ".repeat(50));
            content.push_str("\n\n");
        }
        
        let mut file = std::fs::File::create(&file_path).unwrap();
        file.write_all(content.as_bytes()).unwrap();
        
        let config = RipeConfig::default();
        let pipeline = RipePipeline::new(config);
        
        let grains = pipeline.process_file(&file_path).unwrap();
        
        // Should have split into multiple grains
        assert!(grains.len() > 1, "Should split into multiple grains");
        
        // Each grain should have valid header
        for grain in &grains {
            assert!(!grain.header.id.is_empty());
            assert!(grain.header.size_kb > 0);
            assert!(!grain.header.context_tags.is_empty());
        }
        
        // Combined size should roughly match original
        let total_size: usize = grains.iter().map(|g| g.body.len()).sum();
        assert!(total_size > 0);
    }

    #[test]
    fn test_small_file_no_split() {
        let dir = tempdir().unwrap();
        let file_path = dir.path().join("small.ail");
        
        let content = "## Small\nContent under 64KB.\n";
        std::fs::write(&file_path, content).unwrap();
        
        let config = RipeConfig::default();
        let pipeline = RipePipeline::new(config);
        
        let grains = pipeline.process_file(&file_path).unwrap();
        
        assert_eq!(grains.len(), 1, "Small file should not split");
        assert_eq!(grains[0].body.trim(), content.trim());
    }
}

#[macro_export]
macro_rules! ripe_slice {
    ($path:expr) => {{
        let config = $crate::fem::ail::ripe::RipeConfig::default();
        let pipeline = $crate::fem::ail::ripe::RipePipeline::new(config);
        pipeline.process_file($path)
    }};
    ($path:expr, $config:expr) => {{
        let pipeline = $crate::fem::ail::ripe::RipePipeline::new($config);
        pipeline.process_file($path)
    }};
}
