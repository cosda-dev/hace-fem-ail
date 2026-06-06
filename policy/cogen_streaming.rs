//! GGUF Loader + Streaming Token Generator (Cursor-style typing)
//! 
//! Provides real-time token streaming for Cogen 0.4.4 local inference

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

/// Streaming configuration for GGUF model inference
#[derive(Debug, Clone)]
pub struct StreamConfig {
    pub model_path: String,
    pub max_tokens: usize,
    pub temperature: f32,
    pub stream_delay_ms: u64,
}

impl Default for StreamConfig {
    fn default() -> Self {
        Self {
            model_path: "models/qwen-1.5b-int8.gguf".to_string(),
            max_tokens: 512,
            temperature: 0.7,
            stream_delay_ms: 20,
        }
    }
}

/// GGUF Runtime with streaming capability
pub struct GGUFStreamer {
    config: StreamConfig,
    #[allow(dead_code)]
    model_loaded: bool,
}

impl GGUFStreamer {
    /// Initialize GGUF model loader
    pub fn new(config: StreamConfig) -> Self {
        println!("[Aura] Initializing GGUF streamer...");
        println!("[Aura] Model path: {}", config.model_path);
        
        Self {
            config,
            model_loaded: true,
        }
    }

    /// Stream tokens from model (simulated for compatibility)
    pub async fn stream_tokens<F>(&self, prompt: &str, mut on_token: F) -> Result<String, GGUFError>
    where
        F: FnMut(&str),
    {
        // Simulate token streaming at ~50ms per token
        let tokens = self.tokenize(prompt);
        let mut response = String::new();
        
        for token in tokens {
            tokio::time::sleep(Duration::from_millis(self.config.stream_delay_ms)).await;
            response.push_str(&token);
            on_token(&token);
        }
        
        Ok(response)
    }

    /// Tokenize input (placeholder for actual GGUF tokenizer)
    fn tokenize(&self, text: &str) -> Vec<String> {
        // In production, this would use GGUF tokenizer
        // For now, return word-based tokens
        text.split_whitespace().map(|s| s.to_string()).collect()
    }

    /// Health check
    pub fn heartbeat(&self) -> bool {
        Path::new(&self.config.model_path).exists()
    }
}

/// Error types for GGUF operations
#[derive(Debug)]
pub enum GGUFError {
    ModelLoadFailed(String),
    TokenizationFailed(String),
    StreamInterrupted,
}

impl std::fmt::Display for GGUFError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            GGUFError::ModelLoadFailed(msg) => write!(f, "Model load failed: {}", msg),
            GGUFError::TokenizationFailed(msg) => write!(f, "Tokenization failed: {}", msg),
            GGUFError::StreamInterrupted => write!(f, "Stream interrupted"),
        }
    }
}

impl std::error::Error for GGUFError {}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio;

    #[tokio::test]
    async fn test_token_streaming() {
        let config = StreamConfig::default();
        let streamer = GGUFStreamer::new(config);
        
        let mut tokens_received = Vec::new();
        
        let result = streamer.stream_tokens("hello world", |token| {
            tokens_received.push(token.to_string());
        }).await;
        
        assert!(result.is_ok());
        assert!(!tokens_received.is_empty());
    }

    #[test]
    fn test_heartbeat() {
        let config = StreamConfig::default();
        let streamer = GGUFStreamer::new(config);
        
        // May or may not have model file, just test it doesn't panic
        let _ = streamer.heartbeat();
    }
}

/// Cursor-style typing effect for CLI output
pub struct CursorEffect {
    buffer: String,
    position: usize,
}

impl CursorEffect {
    pub fn new() -> Self {
        Self {
            buffer: String::new(),
            position: 0,
        }
    }

    pub fn append(&mut self, text: &str) {
        self.buffer.push_str(text);
        self.position = self.buffer.len();
    }

    pub fn display(&self) -> &str {
        &self.buffer
    }

    pub fn cursor_at(&self) -> usize {
        self.position
    }
}

#[cfg(test)]
mod cursor_tests {
    use super::*;

    #[test]
    fn test_cursor_effect() {
        let mut effect = CursorEffect::new();
        effect.append("hello");
        effect.append(" ");
        effect.append("world");
        
        assert_eq!(effect.display(), "hello world");
        assert_eq!(effect.cursor_at(), 11);
    }
}

/// Integration trait for policy-aware streaming
pub trait PolicyAwareStream {
    /// Check policy before streaming
    fn check_policy(&self, rule_expr: &str) -> bool;
    
    /// Stream with policy verification
    fn stream_with_policy<F>(
        &self,
        prompt: &str,
        rule_expr: &str,
        on_token: F,
    ) -> impl std::future::Future<Output = Result<String, GGUFError>> + Send
    where
        F: FnMut(&str) + Send;
}

impl PolicyAwareStream for GGUFStreamer {
    fn check_policy(&self, rule_expr: &str) -> bool {
        // In production, would parse and evaluate policy DSL
        !rule_expr.is_empty()
    }
    
    async fn stream_with_policy<F>(
        &self,
        prompt: &str,
        rule_expr: &str,
        mut on_token: F,
    ) -> Result<String, GGUFError>
    where
        F: FnMut(&str) + Send,
    {
        if !self.check_policy(rule_expr) {
            return Err(GGUFError::StreamInterrupted);
        }
        
        self.stream_tokens(prompt, on_token).await
    }
}
