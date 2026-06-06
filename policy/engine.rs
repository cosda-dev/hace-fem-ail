//! Policy Engine for AIL DSL with runtime evaluation and proof generation

use super::{
    ast::{CompiledRule, Effect},
    evaluator::{eval, EvalContext},
    ledger::{hash_context, Ledger, PolicyDecision},
    parser::Parser,
    proof::{feh, verify_decision},
};

#[derive(Debug, Clone)]
pub struct PolicyRequest {
    pub action: String,
    pub resource: String,
    pub actor_authority: i64,
    pub actor_class: String,
    pub tenant_quota: i64,
}

#[derive(Debug, Clone)]
pub struct PolicyEngine {
    pub rules: Vec<CompiledRule>,
}

impl PolicyEngine {
    pub fn new() -> Self {
        Self { rules: Vec::new() }
    }
    
    pub fn add_rule(&mut self, action: String, resource: String, effect: Effect, condition: &str) -> Result<(), String> {
        let mut parser = Parser::new(condition);
        let expr = parser.parse_expr()?;
        
        self.rules.push(CompiledRule {
            action,
            resource,
            effect,
            expr,
        });
        
        Ok(())
    }
    
    pub fn evaluate(&self, request: &PolicyRequest) -> bool {
        let eval_ctx = EvalContext {
            actor_authority: request.actor_authority,
            actor_class: request.actor_class.clone(),
            tenant_quota: request.tenant_quota,
        };
        
        for rule in &self.rules {
            if rule.action == request.action && rule.resource == request.resource {
                match eval(&rule.expr, &eval_ctx) {
                    Ok(result) => {
                        match rule.effect {
                            Effect::Allow if result => return true,
                            Effect::Deny if result => return false,
                            _ => continue,
                        }
                    }
                    Err(e) => {
                        println!("Policy evaluation error: {}", e);
                        continue;
                    }
                }
            }
        }
        
        false
    }
    
    pub fn evaluate_with_proof(
        &self,
        request: &PolicyRequest,
        ledger: &mut Ledger,
        node_id: &str,
    ) -> Result<bool, String> {
        let eval_ctx = EvalContext {
            actor_authority: request.actor_authority,
            actor_class: request.actor_class.clone(),
            tenant_quota: request.tenant_quota,
        };
        
        for rule in &self.rules {
            if rule.action == request.action && rule.resource == request.resource {
                let result = eval(&rule.expr, &eval_ctx)?;
                let feh_val = feh(&rule.expr);
                
                let context_hash = hash_context(
                    request.actor_authority,
                    &request.actor_class,
                    request.tenant_quota,
                );
                
                let decision = PolicyDecision::new(
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap()
                        .as_secs(),
                    format!("actor_{}", request.actor_authority),
                    rule.action.clone(),
                    rule.resource.clone(),
                    format!("{:?}", rule.effect),
                    result,
                    feh_val.clone(),
                    context_hash,
                    node_id.to_string(),
                );
                
                ledger.append(&decision).map_err(|e| e.to_string())?;
                
                match rule.effect {
                    Effect::Allow if result => return Ok(true),
                    Effect::Deny if result => return Ok(false),
                    _ => continue,
                }
            }
        }
        
        Ok(false)
    }
    
    pub fn from_ail_rules(rules: Vec<(String, String, Effect, String)>) -> Result<Self, String> {
        let mut engine = Self::new();
        
        for (action, resource, effect, condition) in rules {
            engine.add_rule(action, resource, effect, &condition)?;
        }
        
        Ok(engine)
    }
    
    pub fn clear_rules(&mut self) {
        self.rules.clear();
    }
    
    pub fn rule_count(&self) -> usize {
        self.rules.len()
    }
    
    pub fn replay_decision(
        &self,
        decision: &PolicyDecision,
        actor_authority: i64,
        actor_class: &str,
        tenant_quota: i64,
    ) -> Result<bool, String> {
        let eval_ctx = EvalContext {
            actor_authority,
            actor_class: actor_class.to_string(),
            tenant_quota,
        };
        
        for rule in &self.rules {
            if rule.action == decision.action && rule.resource == decision.resource {
                let result = eval(&rule.expr, &eval_ctx)?;
                return Ok(result == decision.result);
            }
        }
        
        Err("No matching rule found for replay".to_string())
    }
    
    pub fn verify_decision_feh(&self, decision: &PolicyDecision) -> bool {
        for rule in &self.rules {
            if rule.action == decision.action && rule.resource == decision.resource {
                return verify_decision(&rule.expr, &decision.feh);
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;
    
    #[test]
    fn test_policy_engine_basic() {
        let mut engine = PolicyEngine::new();
        
        engine.add_rule(
            "read".to_string(),
            "document".to_string(),
            Effect::Allow,
            "actor.authority_level >= 3",
        ).unwrap();
        
        let request = PolicyRequest {
            action: "read".to_string(),
            resource: "document".to_string(),
            actor_authority: 5,
            actor_class: "Alliag".to_string(),
            tenant_quota: 10,
        };
        
        assert!(engine.evaluate(&request));
    }
    
    #[test]
    fn test_policy_engine_deny() {
        let mut engine = PolicyEngine::new();
        
        engine.add_rule(
            "write".to_string(),
            "document".to_string(),
            Effect::Deny,
            "actor.authority_level < 5",
        ).unwrap();
        
        let request = PolicyRequest {
            action: "write".to_string(),
            resource: "document".to_string(),
            actor_authority: 3,
            actor_class: "Alliag".to_string(),
            tenant_quota: 10,
        };
        
        assert!(!engine.evaluate(&request));
    }
    
    #[test]
    fn test_policy_engine_complex_condition() {
        let mut engine = PolicyEngine::new();
        
        engine.add_rule(
            "execute".to_string(),
            "system".to_string(),
            Effect::Allow,
            "actor.authority_level >= 5 && tenant.quota > 0",
        ).unwrap();
        
        let request = PolicyRequest {
            action: "execute".to_string(),
            resource: "system".to_string(),
            actor_authority: 6,
            actor_class: "Alliag".to_string(),
            tenant_quota: 5,
        };
        
        assert!(engine.evaluate(&request));
        
        let request_low_quota = PolicyRequest {
            action: "execute".to_string(),
            resource: "system".to_string(),
            actor_authority: 6,
            actor_class: "Alliag".to_string(),
            tenant_quota: 0,
        };
        
        assert!(!engine.evaluate(&request_low_quota));
    }
    
    #[test]
    fn test_evaluate_with_proof() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("policy.log");
        
        let mut engine = PolicyEngine::new();
        
        engine.add_rule(
            "read".to_string(),
            "document".to_string(),
            Effect::Allow,
            "actor.authority_level >= 3",
        ).unwrap();
        
        let request = PolicyRequest {
            action: "read".to_string(),
            resource: "document".to_string(),
            actor_authority: 5,
            actor_class: "Alliag".to_string(),
            tenant_quota: 10,
        };
        
        let mut ledger = Ledger::open(&path).unwrap();
        let result = engine.evaluate_with_proof(&request, &mut ledger, "node_1").unwrap();
        
        assert!(result);
        
        let mut ledger_read = Ledger::open(&path).unwrap();
        let decisions = ledger_read.read_all().unwrap();
        
        assert_eq!(decisions.len(), 1);
        assert_eq!(decisions[0].actor_id, "actor_5");
    }
    
    #[test]
    fn test_replay_decision() {
        let mut engine = PolicyEngine::new();
        
        engine.add_rule(
            "read".to_string(),
            "document".to_string(),
            Effect::Allow,
            "actor.authority_level >= 3",
        ).unwrap();
        
        let decision = PolicyDecision::new(
            1234567890,
            "actor_5".to_string(),
            "read".to_string(),
            "document".to_string(),
            "Allow".to_string(),
            true,
            "test_feh".to_string(),
            "test_ctx_hash".to_string(),
            "node_1".to_string(),
        );
        
        let result = engine.replay_decision(&decision, 5, "Alliag", 10).unwrap();
        assert!(result);
    }
}