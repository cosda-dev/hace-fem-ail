//! Grain Validator - Ensures SKB chunks meet quality standards

use super::{SkbGrain, GrainHeader};

/// Validation rules for SKB grains
pub struct GrainValidator {
    /// Maximum allowed grain size in KB
    max_size_kb: usize,
    /// Minimum allowed grain size in KB  
    min_size_kb: usize,
    /// Whether to enforce condition DSL
    enforce_condition: bool,
    /// Whether to enforce FEH presence
    enforce_feh: bool,
}

impl GrainValidator {
    /// Create new validator with default rules
    pub fn new() -> Self {
        Self {
            max_size_kb: 128, // Allow some flexibility above 64KB
            min_size_kb: 1,
            enforce_condition: false,
            enforce_feh: true,
        }
    }

    /// Validate a grain
    pub fn validate(&self, grain: &SkbGrain) -> Result<(), ValidationError> {
        self.validate_header(&grain.header)?;
        self.validate_content(&grain.body)?;
        self.validate_size(&grain.header, &grain.body)?;
        Ok(())
    }

    /// Validate grain header
    fn validate_header(&self, header: &GrainHeader) -> Result<(), ValidationError> {
        // Check required fields
        if header.id.is_empty() {
            return Err(ValidationError::MissingField("id".to_string()));
        }

        if !header.id.starts_with("HACE://skb/") {
            return Err(ValidationError::InvalidFormat(
                "id must start with HACE://skb/".to_string(),
            ));
        }

        if header.parent.is_empty() {
            return Err(ValidationError::MissingField("parent".to_string()));
        }

        // Check size validity
        if header.size_kb == 0 {
            return Err(ValidationError::InvalidFormat(
                "size_kb must be > 0".to_string(),
            ));
        }

        // Check context tags
        if header.context_tags.is_empty() {
            return Err(ValidationError::MissingField("context_tags".to_string()));
        }

        // Validate each tag
        for tag in &header.context_tags {
            if tag.is_empty() {
                return Err(ValidationError::InvalidFormat(
                    "context tags cannot be empty".to_string(),
                ));
            }
            if tag.contains(|c: char| !c.is_alphanumeric() && c != '_') {
                return Err(ValidationError::InvalidFormat(
                    format!("invalid tag '{}': only alphanumeric and underscore allowed", tag),
                ));
            }
        }

        // Validate condition if enforced
        if self.enforce_condition && header.condition.is_empty() {
            return Err(ValidationError::MissingField("condition".to_string()));
        }

        // Validate FEH if enforced
        if self.enforce_feh && !header.feh.is_empty() {
            if header.feh.len() != 64 {
                return Err(ValidationError::InvalidFormat(
                    "FEH must be 64 hex characters".to_string(),
                ));
            }

            if !header.feh.chars().all(|c| c.is_ascii_hexdigit()) {
                return Err(ValidationError::InvalidFormat(
                    "FEH must be valid hex".to_string(),
                ));
            }
        }

        Ok(())
    }

    /// Validate grain content
    fn validate_content(&self, body: &str) -> Result<(), ValidationError> {
        if body.trim().is_empty() {
            return Err(ValidationError::InvalidContent(
                "body cannot be empty".to_string(),
            ));
        }

        // Check for minimum content quality
        let word_count = body.split_whitespace().count();
        if word_count < 3 {
            return Err(ValidationError::InvalidContent(
                format!("body must have at least 3 words, found {}", word_count),
            ));
        }

        Ok(())
    }

    /// Validate grain size
    fn validate_size(
        &self,
        header: &GrainHeader,
        body: &str,
    ) -> Result<(), ValidationError> {
        let actual_size_kb = (body.len() + 1023) / 1024;

        // Check if reported size matches actual
        if header.size_kb != actual_size_kb {
            return Err(ValidationError::InvalidFormat(format!(
                "reported size {}KB doesn't match actual {}KB",
                header.size_kb, actual_size_kb
            )));
        }

        // Check size bounds
        if actual_size_kb > self.max_size_kb {
            return Err(ValidationError::InvalidSize(format!(
                "grain size {}KB exceeds maximum {}KB",
                actual_size_kb, self.max_size_kb
            )));
        }

        if actual_size_kb < self.min_size_kb {
            return Err(ValidationError::InvalidSize(format!(
                "grain size {}KB below minimum {}KB",
                actual_size_kb, self.min_size_kb
            )));
        }

        Ok(())
    }

    /// Set max size in KB
    pub fn with_max_size(mut self, kb: usize) -> Self {
        self.max_size_kb = kb;
        self
    }

    /// Set min size in KB
    pub fn with_min_size(mut self, kb: usize) -> Self {
        self.min_size_kb = kb;
        self
    }

    /// Toggle condition enforcement
    pub fn enforce_condition(mut self, enforce: bool) -> Self {
        self.enforce_condition = enforce;
        self
    }

    /// Toggle FEH enforcement
    pub fn enforce_feh(mut self, enforce: bool) -> Self {
        self.enforce_feh = enforce;
        self
    }
}

impl Default for GrainValidator {
    fn default() -> Self {
        Self::new()
    }
}

/// Validation error types
#[derive(Debug)]
pub enum ValidationError {
    MissingField(String),
    InvalidFormat(String),
    InvalidSize(String),
    InvalidContent(String),
}

impl std::fmt::Display for ValidationError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            ValidationError::MissingField(field) => {
                write!(f, "missing required field: {}", field)
            }
            ValidationError::InvalidFormat(msg) => {
                write!(f, "invalid format: {}", msg)
            }
            ValidationError::InvalidSize(msg) => {
                write!(f, "invalid size: {}", msg)
            }
            ValidationError::InvalidContent(msg) => {
                write!(f, "invalid content: {}", msg)
            }
        }
    }
}

impl std::error::Error for ValidationError {}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_valid_header() -> GrainHeader {
        GrainHeader {
            id: "HACE://skb/test/p1".to_string(),
            parent: "test.ail".to_string(),
            size_kb: 1,
            context_tags: vec!["tech".into()],
            condition: "true".to_string(),
            feh: "a".repeat(64),
        }
    }

    #[test]
    fn test_valid_grain() {
        let validator = GrainValidator::new();
        let grain = SkbGrain::new(create_valid_header(), "valid content here".to_string());

        assert!(validator.validate(&grain).is_ok());
    }

    #[test]
    fn test_missing_id() {
        let validator = GrainValidator::new();
        let mut header = create_valid_header();
        header.id = String::new();

        let grain = SkbGrain::new(header, "body".to_string());
        let result = validator.validate(&grain);

        assert!(result.is_err());
        match result.unwrap_err() {
            ValidationError::MissingField(f) => assert_eq!(f, "id"),
            _ => panic!("wrong error type"),
        }
    }

    #[test]
    fn test_invalid_id_format() {
        let validator = GrainValidator::new();
        let mut header = create_valid_header();
        header.id = "invalid".to_string();

        let grain = SkbGrain::new(header, "body".to_string());
        let result = validator.validate(&grain);

        assert!(result.is_err());
    }

    #[test]
    fn test_empty_body() {
        let validator = GrainValidator::new();
        let grain = SkbGrain::new(create_valid_header(), "   ".to_string());

        let result = validator.validate(&grain);
        assert!(result.is_err());
    }

    #[test]
    fn test_size_mismatch() {
        let validator = GrainValidator::new();
        let mut header = create_valid_header();
        header.size_kb = 100; // Wrong size

        let grain = SkbGrain::new(header, "small".to_string());
        let result = validator.validate(&grain);

        assert!(result.is_err());
    }

    #[test]
    fn test_invalid_feh() {
        let validator = GrainValidator::new();
        let mut header = create_valid_header();
        header.feh = "not-hex".to_string();

        let grain = SkbGrain::new(header, "body".to_string());
        let result = validator.validate(&grain);

        assert!(result.is_err());
    }

    #[test]
    fn test_builder_pattern() {
        let validator = GrainValidator::new()
            .with_max_size(256)
            .enforce_condition(false);

        assert_eq!(validator.max_size_kb, 256);
        assert!(!validator.enforce_condition);
    }
}
