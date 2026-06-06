//! RIPE Slicer - Semantic chunking based on Markdown headers

use std::path::Path;

use super::{RipeConfig, SkbGrain, GrainHeader};
use crate::policy::Expr;

/// Main slicer implementation
pub struct RipeSlicer {
    config: RipeConfig,
}

impl RipeSlicer {
    pub fn new(config: RipeConfig) -> Self {
        Self { config }
    }

    /// Slice file into semantic grains
    pub fn slice_file(&self, path: &Path) -> Result<Vec<SkbGrain>, super::RipeError> {
        let content = std::fs::read_to_string(path)?;
        self.slice_content(path, &content)
    }

    /// Slice content string into grains
    pub fn slice_content(
        &self,
        source_path: &Path,
        content: &str,
    ) -> Result<Vec<SkbGrain>, super::RipeError> {
        let blocks = self.decompose_by_headers(content);
        let mut grains = Vec::new();
        let mut current_buffer = String::new();
        let mut part_index = 1;

        for block in blocks {
            let block_size = block.len();
            
            // If adding this block exceeds max size, seal current grain
            if !current_buffer.is_empty() 
                && current_buffer.len() + block_size > self.config.max_chunk_size {
                
                grains.push(self.seal_grain(source_path, part_index, &current_buffer)?);
                current_buffer.clear();
                part_index += 1;
            }
            
            // If single block exceeds max size, split it
            if block_size > self.config.max_chunk_size {
                // Seal current if not empty
                if !current_buffer.is_empty() {
                    grains.push(self.seal_grain(source_path, part_index, &current_buffer)?);
                    current_buffer.clear();
                    part_index += 1;
                }
                
                // Split large block into smaller chunks
                for chunk in self.split_large_block(&block) {
                    grains.push(self.seal_grain(source_path, part_index, &chunk)?);
                    part_index += 1;
                }
            } else {
                // Add block to current buffer
                if !current_buffer.is_empty() {
                    current_buffer.push_str("\n\n");
                }
                current_buffer.push_str(&block);
            }
        }

        // Seal final grain if not empty
        if !current_buffer.is_empty() {
            grains.push(self.seal_grain(source_path, part_index, &current_buffer)?);
        }

        Ok(grains)
    }

    /// Decompose content by markdown headers (##, ###, etc.)
    fn decompose_by_headers(&self, content: &str) -> Vec<String> {
        let mut blocks = Vec::new();
        let mut current_block = String::new();
        let mut lines = content.lines().peekable();

        while let Some(line) = lines.next() {
            // Detect header lines (##, ###, ####)
            let is_header = line.trim_start().starts_with("## ")
                || line.trim_start().starts_with("### ")
                || line.trim_start().starts_with("#### ");

            if is_header && !current_block.is_empty() {
                blocks.push(current_block.trim().to_string());
                current_block = String::new();
            }

            current_block.push_str(line);
            current_block.push('\n');
        }

        if !current_block.trim().is_empty() {
            blocks.push(current_block.trim().to_string());
        }

        blocks
    }

    /// Split a large block that exceeds max chunk size
    fn split_large_block(&self, block: &str) -> Vec<String> {
        let mut chunks = Vec::new();
        let mut current = String::new();
        
        // Try to split by paragraphs first
        for paragraph in block.split("\n\n") {
            if current.len() + paragraph.len() > self.config.max_chunk_size {
                if !current.is_empty() {
                    chunks.push(current);
                    current = String::new();
                }
                
                // If a single paragraph is too large, split by sentences
                if paragraph.len() > self.config.max_chunk_size {
                    chunks.extend(self.split_by_sentences(paragraph));
                } else {
                    current.push_str(paragraph);
                }
            } else {
                if !current.is_empty() {
                    current.push_str("\n\n");
                }
                current.push_str(paragraph);
            }
        }

        if !current.is_empty() {
            chunks.push(current);
        }

        // If still no chunks (shouldn't happen), split by character count
        if chunks.is_empty() {
            chunks = block
                .chars()
                .collect::<Vec<_>>()
                .chunks(self.config.max_chunk_size)
                .map(|c| c.iter().collect())
                .collect();
        }

        chunks
    }

    /// Split text by sentences (naive implementation)
    fn split_by_sentences(&self, text: &str) -> Vec<String> {
        let mut sentences = Vec::new();
        let mut current = String::new();

        for sentence in text.split(&['.', '!', '?'][..]) {
            let sentence = sentence.trim();
            if sentence.is_empty() {
                continue;
            }

            let with_punct = format!("{}. ", sentence);
            if current.len() + with_punct.len() > self.config.max_chunk_size {
                if !current.is_empty() {
                    sentences.push(current);
                    current = String::new();
                }
            }

            if !current.is_empty() {
                current.push(' ');
            }
            current.push_str(sentence);
            current.push('.');
        }

        if !current.is_empty() {
            sentences.push(current);
        }

        sentences
    }

    /// Create a grain with proper metadata
    fn seal_grain(
        &self,
        source_path: &Path,
        part: usize,
        body: &str,
    ) -> Result<SkbGrain, super::RipeError> {
        let parent_path = source_path.to_str().unwrap_or_default().to_string();
        let grain_id = format!(
            "HACE://skb/{}/p{}",
            source_path.file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("unknown"),
            part
        );

        // Extract context tags from path
        let context_tags = self.extract_context_tags(source_path);

        // Calculate size
        let size_kb = (body.len() + 1023) / 1024; // Round up

        // Calculate condition/feh if enabled
        let condition = if self.config.inject_feh {
            // Use a simple policy condition based on context
            format!("skb.context == '{}'", 
                context_tags.first()
                    .map(|s| s.as_str())
                    .unwrap_or("default")
            )
        } else {
            String::new()
        };

        let feh = if self.config.inject_feh {
            // Create a simple AST representation for FEH
            let expr = Expr::Identifier(condition.clone());
            crate::policy::feh(&expr)
        } else {
            String::new()
        };

        let header = GrainHeader {
            id: grain_id,
            parent: parent_path,
            size_kb,
            context_tags,
            condition,
            feh,
        };

        Ok(SkbGrain { header, body: body.to_string() })
    }

    /// Extract context tags from file path
    fn extract_context_tags(&self, path: &Path) -> Vec<String> {
        let mut tags = Vec::new();

        // Add category based on path components
        if let Some(parent) = path.parent() {
            if let Some(parent_name) = parent.file_name().and_then(|n| n.to_str()) {
                tags.push(parent_name.to_lowercase());
            }
        }

        // Add default tag
        tags.push("skb".to_string());

        // Deduplicate
        tags.sort();
        tags.dedup();

        tags
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::tempdir;

    #[test]
    fn test_header_detection() {
        let config = RipeConfig::default();
        let slicer = RipeSlicer::new(config);

        let content = "## First\nContent 1\n\n## Second\nContent 2";
        let blocks = slicer.decompose_by_headers(content);

        assert_eq!(blocks.len(), 2);
        assert!(blocks[0].contains("First"));
        assert!(blocks[1].contains("Second"));
    }

    #[test]
    fn test_large_block_split() {
        let config = RipeConfig {
            max_chunk_size: 100,
            ..RipeConfig::default()
        };
        let slicer = RipeSlicer::new(config);

        let large_text = "a".repeat(250);
        let chunks = slicer.split_large_block(&large_text);

        assert!(chunks.len() > 1);
        for chunk in &chunks {
            assert!(chunk.len() <= 100);
        }
    }

    #[test]
    fn test_grain_sealing() {
        let config = RipeConfig::default();
        let slicer = RipeSlicer::new(config);

        let dir = tempdir().unwrap();
        let file_path = dir.path().join("test.ail");
        
        let body = "## Test\nContent here";
        let grain = slicer.seal_grain(&file_path, 1, body).unwrap();

        assert!(grain.header.id.contains("test"));
        assert_eq!(grain.header.size_kb, 1);
        assert!(grain.header.context_tags.contains(&"test".to_string()));
    }

    #[test]
    fn test_integration_slice() {
        let dir = tempdir().unwrap();
        let file_path = dir.path().join("test.ail");
        
        let mut content = String::new();
        for i in 0..10 {
            content.push_str(&format!("## Section {}\n", i));
            content.push_str(&"Content paragraph. ".repeat(200));
            content.push_str("\n\n");
        }

        let mut file = std::fs::File::create(&file_path).unwrap();
        file.write_all(content.as_bytes()).unwrap();

        let config = RipeConfig {
            max_chunk_size: 8 * 1024, // 8KB to force splitting
            ..RipeConfig::default()
        };
        let slicer = RipeSlicer::new(config);

        let grains = slicer.slice_file(&file_path).unwrap();
        
        assert!(grains.len() > 1, "Should split into multiple grains");
        
        for grain in grains {
            assert!(!grain.header.id.is_empty());
            assert!(grain.header.size_kb > 0);
        }
    }
}
