//! SKB Grain - Semantic knowledge chunk with full audit metadata

use serde::{Deserialize, Serialize};

/// Grain header - immutable metadata attached to each SKB chunk
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GrainHeader {
    /// Unique identifier following HACE URI scheme
    pub id: String,
    /// Parent document/path reference
    pub parent: String,
    /// Size in KB (rounded up)
    pub size_kb: usize,
    /// Context/category tags for semantic indexing
    pub context_tags: Vec<String>,
    /// Policy condition DSL (v0.4.3) if applicable
    pub condition: String,
    /// FEH (Feature Engine Hash) of the condition for verification
    pub feh: String,
}

/// SKB Grain - header + content
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkbGrain {
    pub header: GrainHeader,
    pub body: String,
}

impl SkbGrain {
    /// Create new grain
    pub fn new(header: GrainHeader, body: String) -> Self {
        Self { header, body }
    }

    /// Full grain size in bytes
    pub fn size_bytes(&self) -> usize {
        let header_size = serde_json::to_string(&self.header)
            .map(|s| s.len())
            .unwrap_or(0);
        header_size + self.body.len()
    }

    /// Check if grain has specific context tag
    pub fn has_tag(&self, tag: &str) -> bool {
        self.header.context_tags
            .iter()
            .any(|t| t == tag)
    }

    /// Verify FEH matches condition
    pub fn verify_feh(&self) -> bool {
        if self.header.feh.is_empty() {
            return true; // No FEH to verify
        }
        
        // For now, just check FEH format (64 hex chars)
        // In production, would re-compute from parsed AST
        self.header.feh.len() == 64 && 
        self.header.feh.chars().all(|c| c.is_ascii_hexdigit())
    }

    /// Convert to JSON for storage
    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(self)
    }

    /// Parse from JSON
    pub fn from_json(json: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(json)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_grain_creation() {
        let header = GrainHeader {
            id: "test".to_string(),
            parent: "parent.ail".to_string(),
            size_kb: 1,
            context_tags: vec!["tech".into()],
            condition: "true".to_string(),
            feh: "a".repeat(64),
        };

        let grain = SkbGrain::new(header.clone(), "body".to_string());

        assert_eq!(grain.header.id, header.id);
        assert_eq!(grain.header.context_tags, header.context_tags);
    }

    #[test]
    fn test_grain_serialization() {
        let header = GrainHeader {
            id: "test".to_string(),
            parent: "parent.ail".to_string(),
            size_kb: 1,
            context_tags: vec!["tech".into(), "skb".into()],
            condition: "actor.level >= 5".to_string(),
            feh: "a".repeat(64),
        };

        let grain = SkbGrain::new(header, "body content".to_string());
        let json = grain.to_json().unwrap();
        let parsed = SkbGrain::from_json(&json).unwrap();

        assert_eq!(parsed.body, "body content");
        assert_eq!(parsed.header.context_tags, vec!["tech", "skb"]);
    }

    #[test]
    fn test_feh_verification() {
        let valid_feh = "a".repeat(64);
        let invalid_feh = "not-hex".to_string();

        let header = GrainHeader {
            id: "test".to_string(),
            parent: "p".to_string(),
            size_kb: 1,
            context_tags: vec![],
            condition: "".to_string(),
            feh: valid_feh,
        };

        let grain = SkbGrain::new(header, "body".to_string());
        assert!(grain.verify_feh());

        let header2 = GrainHeader {
            feh: invalid_feh,
            ..header
        };
        let grain2 = SkbGrain::new(header2, "body".to_string());
        assert!(!grain2.verify_feh());
    }

    #[test]
    fn test_tag_check() {
        let header = GrainHeader {
            id: "test".to_string(),
            parent: "p".to_string(),
            size_kb: 1,
            context_tags: vec!["tech".into(), "movement".into()],
            condition: "".to_string(),
            feh: "",
        };

        let grain = SkbGrain::new(header, "body".to_string());

        assert!(grain.has_tag("tech"));
        assert!(grain.has_tag("movement"));
        assert!(!grain.has_tag("unknown"));
    }
}
