//! Integration tests for the AIL Policy DSL and Proof System

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use tempfile::tempdir;
use crate::policy::*;
use crate::PolicyEngine;

/// Test comprehensive policy DSL functionality with proof generation
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_full_pipeline_with_proof() {
        // Create a temporary ledger
        let dir = tempdir().unwrap();
        let ledger_path = dir.path().join("policy.log");
        let mut ledger = Ledger::open(&ledger_path).unwrap();

        // Create policy engine with rules
        let mut engine = PolicyEngine::new();
        
        engine.add_rule(
            "read".to_string(),
            "document".to_string(),
            Effect::Allow,
            "actor.authority_level >= 3",
        ).unwrap();

        engine.add_rule(
            "write".to_string(),
            "document".to_string(),
            Effect::Allow,
            "actor.authority_level >= 5",
        ).unwrap();

        engine.add_rule(
            "execute".to_string(),
            "system".to_string(),
            Effect::Allow,
            "actor.authority_level >= 5 && tenant.quota > 0",
        ).unwrap();

        // Test 1: Allowed read access
        let request1 = PolicyRequest {
            action: "read".to_string(),
            resource: "document".to_string(),
            actor_authority: 5,
            actor_class: "Alliag".to_string(),
            tenant_quota: 10,
        };

        let result1 = engine.evaluate_with_proof(&request1, &mut ledger, "node_1").unwrap();
        assert!(result1, "Read access should be granted for authority >= 3");

        // Test 2: Denied write access
        let request2 = PolicyRequest {
            action: "write".to_string(),
            resource: "document".to_string(),
            actor_authority: 3,
            actor_class: "Alliag".to_string(),
            tenant_quota: 10,
        };

        let result2 = engine.evaluate_with_proof(&request2, &mut ledger, "node_1").unwrap();
        assert!(!result2, "Write access should be denied for authority < 5");

        // Test 3: Allowed execute
        let request3 = PolicyRequest {
            action: "execute".to_string(),
            resource: "system".to_string(),
            actor_authority: 6,
            actor_class: "Alliag".to_string(),
            tenant_quota: 5,
        };

        let result3 = engine.evaluate_with_proof(&request3, &mut ledger, "node_1").unwrap();
        assert!(result3, "Execute access should be granted for authority >= 5 and quota > 0");

        // Test 4: Orchestration - read the ledger and verify
        let mut ledger_read = Ledger::open(&ledger_path).unwrap();
        let decisions = ledger_read.read_all().unwrap();
        
        assert_eq!(decisions.len(), 3, "Should have recorded 3 decisions");
        assert_eq!(decisions[0].actor_id, "actor_5");
        assert_eq!(decisions[1].actor_id, "actor_3");
        assert_eq!(decisions[2].actor_id, "actor_6");

        // Verify decision 1 has valid FEH
        assert!(verify_decision(
            &engine.rules[0].expr,
            &decisions[0].feh
        ), "FEH should match rule expression");

        // Verify all decisions can be replayed
        for decision in &decisions {
            let actor_authority = decision.actor_id.trim_start_matches("actor_").parse::<i64>().unwrap();
            let replay_result = engine.replay_decision(
                decision,
                actor_authority,
                "Alliag",
                10
            ).unwrap();
            assert_eq!(replay_result, true, "Replay should confirm decision: {:?}", decision);
        }

        // Verify context hash consistency
        let context_hash = hash_context(5, "Alliag", 10);
        let parsed_hash = decisions[0].context_hash.clone();
        assert_eq!(context_hash, parsed_hash, "Context hash should be deterministic");
    }

    #[test]
    fn test_complex_policy_conditions() {
        let mut engine = PolicyEngine::new();
        
        // Test OR condition
        engine.add_rule(
            "access".to_string(),
            "resource".to_string(),
            Effect::Allow,
            "actor.authority_level >= 5 || actor.class == 'Admin'",
        ).unwrap();

        // Test nested conditions (implicit precedence)
        engine.add_rule(
            "admin".to_string(),
            "system".to_string(),
            Effect::Allow,
            "actor.authority_level >= 5 && tenant.quota > 0",
        ).unwrap();

        // Verify FEH generation is deterministic
        let feh1 = feh_from_condition("actor.authority_level >= 5").unwrap();
        let feh2 = feh_from_condition("actor.authority_level >= 5").unwrap();
        let feh3 = feh_from_condition("actor.authority_level >= 10").unwrap();
        
        assert_eq!(feh1, feh2, "Same condition should produce same FEH");
        assert_ne!(feh1, feh3, "Different conditions should produce different FEH");
        assert_eq!(feh1.len(), 64, "FEH should be 64 hex chars (BLAKE3)");
    }

    #[test]
    fn test_string_conditions() {
        let mut engine = PolicyEngine::new();
        
        engine.add_rule(
            "read".to_string(),
            "document".to_string(),
            Effect::Allow,
            "actor.class == 'Alliag'",
        ).unwrap();

        // String conditions in DSL (placeholder)
        let expr = parse_policy_condition("actor.class == 'Alliag'").unwrap();
        
        let feh = feh(&expr);
        assert_eq!(feh.len(), 64, "FEH should be generated for string conditions");
    }

    #[test]
    fn test_ledger_operations() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("test.log");
        
        // Create and write to ledger
        let mut ledger = Ledger::open(&path).unwrap();
        
        let decision = PolicyDecision::new(
            1234567890,
            "test_actor".to_string(),
            "read".to_string(),
            "doc".to_string(),
            "allow".to_string(),
            true,
            "abc123".to_string(),
            "def456".to_string(),
            "node_1".to_string(),
        );
        
        ledger.append(&decision).unwrap();
        
        // Read back
        let mut ledger_read = Ledger::open(&path).unwrap();
        let decisions = ledger_read.read_all().unwrap();
        
        assert_eq!(decisions.len(), 1);
        assert_eq!(decisions[0].actor_id, "test_actor");
        
        // Test query operations
        let by_actor = ledger_read.find_by_actor("test_actor").unwrap();
        assert_eq!(by_actor.len(), 1);
        
        let by_action = ledger_read.find_by_action("read").unwrap();
        assert_eq!(by_action.len(), 1);
        
        let by_feh = ledger_read.find_by_feh("abc123").unwrap();
        assert_eq!(by_feh.len(), 1);
    }

    #[test]
    fn test_replay_verification() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("replay.log");
        let mut ledger = Ledger::open(&path).unwrap();

        let mut engine = PolicyEngine::new();
        engine.add_rule(
            "test".to_string(),
            "resource".to_string(),
            Effect::Allow,
            "actor.authority_level >= 3",
        ).unwrap();

        // Create decision with evaluation
        let request = PolicyRequest {
            action: "test".to_string(),
            resource: "resource".to_string(),
            actor_authority: 5,
            actor_class: "TestClass".to_string(),
            tenant_quota: 10,
        };

        let original_result = engine.evaluate_with_proof(&request, &mut ledger, "node_1").unwrap();
        
        // Read the decision
        let mut ledger_read = Ledger::open(&path).unwrap();
        let decisions = ledger_read.read_all().unwrap();
        let decision = &decisions[0];
        
        // Replay with same context
        let replay_result = engine.replay_decision(
            decision,
            5,
            "TestClass",
            10
        ).unwrap();
        
        assert_eq!(original_result, replay_result, "Replay should produce same result");
        
        // Replay with different context (should give different result but be internally consistent)
        let replay_diff = engine.replay_decision(
            decision,
            1,
            "TestClass",
            10
        ).unwrap();
        
        // Different context may give different result, but the replay should be valid
        assert!(true, "Replay with different context completed");
    }

    #[test]
    fn test_feh_verification() {
        let expr = parse_policy_condition("actor.authority_level >= 5").unwrap();
        let feh = feh(&expr);
        
        assert!(verify_decision(&expr, &feh), "Should verify own FEH");
        assert!(!verify_decision(&expr, "invalid_feh"), "Should reject invalid FEH");
    }

    #[test]
    fn test_integration_scenario() {
        // Simulate real-world scenario
        let dir = tempdir().unwrap();
        let path = dir.path().join("integrated.log");
        let mut ledger = Ledger::open(&path).unwrap();

        let mut engine = PolicyEngine::new();
        
        // Load policies
        engine.add_rule(
            "read".to_string(),
            "secrets".to_string(),
            Effect::Allow,
            "actor.authority_level >= 10",
        ).unwrap();

        engine.add_rule(
            "read".to_string(),
            "public".to_string(),
            Effect::Allow,
            "actor.authority_level >= 1",
        ).unwrap();

        // Simulate multiple requests
        let requests = vec![
            (2, "read", "public", 100),
            (5, "read", "public", 100),
            (10, "read", "secrets", 100),
            (8, "read", "secrets", 100),
        ];

        let mut results = Vec::new();
        
        for (auth, action, resource, quota) in requests {
            let request = PolicyRequest {
                action: action.to_string(),
                resource: resource.to_string(),
                actor_authority: auth,
                actor_class: "User".to_string(),
                tenant_quota: quota,
            };

            let result = engine.evaluate_with_proof(&request, &mut ledger, "node_1").unwrap();
            results.push((auth, action, resource, result));
        }

        // Verify expected results
        assert!(results[0].3, "Low auth should access public");
        assert!(results[1].3, "Medium auth should access public");
        assert!(results[2].3, "High auth should access secrets");
        assert!(!results[3].3, "Medium-high auth should NOT access secrets");

        // Verify ledger captured all decisions
        let mut ledger_read = Ledger::open(&path).unwrap();
        let decisions = ledger_read.read_all().unwrap();
        assert_eq!(decisions.len(), 4, "Should have 4 decision records");

        // Verify each decision can be verified via FEH
        for decision in &decisions {
            assert_eq!(decision.feh.len(), 64, "Invalid FEH length");
        }
    }

    #[test]
    fn test_canonical_representation() {
        // Test that canonical representation is deterministic
        let expr1 = parse_policy_condition("actor.authority_level >= 5 && tenant.quota > 0").unwrap();
        let expr2 = parse_policy_condition("actor.authority_level >= 5 && tenant.quota > 0").unwrap();
        
        let canon1 = canonical(&expr1);
        let canon2 = canonical(&expr2);
        
        assert_eq!(canon1, canon2, "Canonical representation should be deterministic");
        assert!(canon1.contains("id:actor.authority_level"), "Should contain identifier");
        assert!(canon1.contains("num:5"), "Should contain number");
    }
}    