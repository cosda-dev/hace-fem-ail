//! Policy Ledger System - Append-only decision log with PLB (Poly Ledger Block)

use serde::{Deserialize, Serialize};
use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, SeekFrom, Write};
use std::path::Path;

use super::ast::Expr;

/// Policy Decision Record - single decision entry in the ledger
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PolicyDecision {
    pub timestamp: u64,
    pub actor_id: String,
    pub action: String,
    pub resource: String,
    pub effect: String,
    pub result: bool,
    pub feh: String,
    pub context_hash: String,
    pub node_id: String,
}

impl PolicyDecision {
    /// Create a new decision record
    pub fn new(
        timestamp: u64,
        actor_id: String,
        action: String,
        resource: String,
        effect: String,
        result: bool,
        feh: String,
        context_hash: String,
        node_id: String,
    ) -> Self {
        Self {
            timestamp,
            actor_id,
            action,
            resource,
            effect,
            result,
            feh,
            context_hash,
            node_id,
        }
    }

    /// Serialize decision to JSON line
    pub fn to_json_line(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    /// Deserialize decision from JSON line
    pub fn from_json_line(line: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(line)
    }
}

/// Ledger - append-only log for policy decisions
pub struct Ledger {
    file: File,
}

impl Ledger {
    /// Open or create a ledger file
    pub fn open<P: AsRef<Path>>(path: P) -> Result<Self, std::io::Error> {
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .read(true)
            .open(path)?;

        Ok(Self { file })
    }

    /// Append a decision record to the ledger
    pub fn append(&mut self, decision: &PolicyDecision) -> Result<(), std::io::Error> {
        let line = decision.to_json_line();
        writeln!(self.file, "{}", line)?;
        self.file.flush()?;
        Ok(())
    }

    /// Read all decisions from the ledger
    pub fn read_all(&mut self) -> Result<Vec<PolicyDecision>, serde_json::Error> {
        use std::io::Seek;
        self.file.seek(SeekFrom::Start(0)).ok();
        let reader = BufReader::new(self.file.try_clone().unwrap());
        let mut decisions = Vec::new();

        for line in reader.lines() {
            if let Ok(line_str) = line {
                if !line_str.is_empty() {
                    if let Ok(decision) = PolicyDecision::from_json_line(&line_str) {
                        decisions.push(decision);
                    }
                }
            }
        }

        Ok(decisions)
    }

    /// Get the number of decisions in the ledger
    pub fn count(&mut self) -> Result<usize, std::io::Error> {
        let decisions = self.read_all()?;
        Ok(decisions.len())
    }

    /// Find decisions by actor ID
    pub fn find_by_actor(&mut self, actor_id: &str) -> Result<Vec<PolicyDecision>, serde_json::Error> {
        let all = self.read_all()?;
        Ok(all.into_iter()
            .filter(|d| d.actor_id == actor_id)
            .collect())
    }

    /// Find decisions by action
    pub fn find_by_action(&mut self, action: &str) -> Result<Vec<PolicyDecision>, serde_json::Error> {
        let all = self.read_all()?;
        Ok(all.into_iter()
            .filter(|d| d.action == action)
            .collect())
    }

    /// Find decisions by FEH (rule hash)
    pub fn find_by_feh(&mut self, feh: &str) -> Result<Vec<PolicyDecision>, serde_json::Error> {
        let all = self.read_all()?;
        Ok(all.into_iter()
            .filter(|d| d.feh == feh)
            .collect())
    }

    /// Replay a specific decision and verify result
    pub fn replay_decision(
        &self,
        decision: &PolicyDecision,
        expr: &Expr,
        actor_authority: i64,
        actor_class: &str,
        tenant_quota: i64,
    ) -> Result<bool, String> {
        use super::evaluator::{eval, EvalContext};

        let ctx = EvalContext {
            actor_authority,
            actor_class: actor_class.to_string(),
            tenant_quota,
        };

        let result = eval(expr, &ctx)?;
        Ok(result == decision.result)
    }
}

/// Compute deterministic hash of evaluation context
pub fn hash_context(
    actor_authority: i64,
    actor_class: &str,
    tenant_quota: i64,
) -> String {
    let s = format!("{}:{}:{}", actor_authority, actor_class, tenant_quota);
    blake3::hash(s.as_bytes()).to_hex().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn test_decision_serialization() {
        let decision = PolicyDecision::new(
            1234567890,
            "actor_123".to_string(),
            "read".to_string(),
            "document".to_string(),
            "allow".to_string(),
            true,
            "feh_abc123".to_string(),
            "ctx_hash_xyz".to_string(),
            "node_1".to_string(),
        );

        let json = decision.to_json_line();
        let parsed = PolicyDecision::from_json_line(&json).unwrap();

        assert_eq!(decision.actor_id, parsed.actor_id);
        assert_eq!(decision.feh, parsed.feh);
    }

    #[test]
    fn test_ledger_append_and_read() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("policy.log");

        let mut ledger = Ledger::open(&path).unwrap();

        let decision = PolicyDecision::new(
            1234567890,
            "actor_123".to_string(),
            "read".to_string(),
            "document".to_string(),
            "allow".to_string(),
            true,
            "feh_abc123".to_string(),
            "ctx_hash_xyz".to_string(),
            "node_1".to_string(),
        );

        ledger.append(&decision).unwrap();

        let mut ledger_read = Ledger::open(&path).unwrap();
        let decisions = ledger_read.read_all().unwrap();

        assert_eq!(decisions.len(), 1);
        assert_eq!(decisions[0].actor_id, "actor_123");
    }

    #[test]
    fn test_hash_context() {
        let hash1 = hash_context(5, "Alliag", 10);
        let hash2 = hash_context(5, "Alliag", 10);
        let hash3 = hash_context(6, "Alliag", 10);

        assert_eq!(hash1, hash2);
        assert_ne!(hash1, hash3);
    }

    #[test]
    fn test_find_by_actor() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("policy.log");

        let mut ledger = Ledger::open(&path).unwrap();

        let decision1 = PolicyDecision::new(
            1234567890,
            "actor_123".to_string(),
            "read".to_string(),
            "document".to_string(),
            "allow".to_string(),
            true,
            "feh_abc123".to_string(),
            "ctx_hash_xyz".to_string(),
            "node_1".to_string(),
        );

        let decision2 = PolicyDecision::new(
            1234567891,
            "actor_456".to_string(),
            "write".to_string(),
            "document".to_string(),
            "deny".to_string(),
            false,
            "feh_def456".to_string(),
            "ctx_hash_abc".to_string(),
            "node_1".to_string(),
        );

        ledger.append(&decision1).unwrap();
        ledger.append(&decision2).unwrap();

        let mut ledger_read = Ledger::open(&path).unwrap();
        let decisions = ledger_read.find_by_actor("actor_123").unwrap();

        assert_eq!(decisions.len(), 1);
        assert_eq!(decisions[0].actor_id, "actor_123");
    }
}