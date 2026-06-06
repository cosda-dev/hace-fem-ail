//! AIL (Alliance Intent Language) module for parsing and processing AIL documents

#[cfg(feature = "alloc")]
extern crate alloc;

pub mod policy;
pub mod ripe;

// Re-export policy module components
pub use policy::{parse_policy_condition, evaluate_policy};
pub use policy::{CompiledRule, Effect, EvalContext, Expr, PolicyEngine, PolicyRequest};
pub use policy::{canonical, feh, verify_decision, hash_context, Ledger, PolicyDecision};
pub use policy::{feh_from_condition};

// Re-export RIPE module components
pub use ripe::{RipeSlicer, SkbGrain, GrainHeader, RipePipeline, RipeConfig};
pub use ripe::{GrainValidator, ValidationError};

// AIL Parser - parses .ail files into AST
pub struct AilParser;

impl AilParser {
    pub fn parse(content: &str) -> Result<AilAst, AilError> {
        let manifest: AilManifest = serde_yaml::from_str(content)
            .map_err(|e| AilError::ParseError(alloc::format!("Failed to parse YAML: {}", e)))?;
        
        Ok(AilAst {
            manifest,
            body: alloc::vec::Vec::new(),
        })
    }
}

// AIL Abstract Syntax Tree
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AilAst {
    pub manifest: AilManifest,
    pub body: alloc::vec::Vec<AilNode>,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum AilNode {
    Intent(alloc::string::String),
    Inference(alloc::string::String),
    Information(alloc::string::String),
    Command(alloc::string::String),
    Event(alloc::string::String),
    Response(alloc::string::String),
    Memory(alloc::string::String),
    Artifact(alloc::string::String),
}

// AIL Manifest - contains metadata and configuration
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AilManifest {
    pub version: alloc::string::String,
    pub name: alloc::string::String,
    pub description: Option<alloc::string::String>,
    pub author: Option<alloc::string::String>,
    pub license: Option<alloc::string::String>,
    pub dependencies: alloc::vec::Vec<alloc::string::String>,
    pub permissions: alloc::vec::Vec<alloc::string::String>,
    pub environment: std::collections::HashMap<String, String>,
}

// AIL Runtime Object - the executable representation of an AIL document
#[derive(Debug, Clone)]
pub struct AilRuntimeObject {
    pub manifest: AilManifest,
    pub ast: AilAst,
}

// AIL Renderer - renders AilRuntimeObject to various formats
pub struct AilRenderer;

impl AilRenderer {
    pub fn render_yaml(obj: &AilRuntimeObject) -> Result<alloc::string::String, AilError> {
        serde_yaml::to_string(&obj.manifest)
            .map_err(|e| AilError::RenderError(alloc::format!("Failed to render YAML: {}", e)))
    }
    
    pub fn render_json(obj: &AilRuntimeObject) -> Result<alloc::string::String, AilError> {
        serde_json::to_string(&obj.manifest)
            .map_err(|e| AilError::RenderError(alloc::format!("Failed to render JSON: {}", e)))
    }
}

// AIL Validator - validates AilManifest and AST
pub struct AilValidator;

impl AilValidator {
    pub fn validate_manifest(manifest: &AilManifest) -> Result<(), AilError> {
        if manifest.name.is_empty() {
            return Err(AilError::ValidationError("Manifest name cannot be empty".to_string()));
        }
        if manifest.version.is_empty() {
            return Err(AilError::ValidationError("Manifest version cannot be empty".to_string()));
        }
        Ok(())
    }
}

// AIL Errors
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AilError {
    ParseError(alloc::string::String),
    ValidationError(alloc::string::String),
    RenderError(alloc::string::String),
}