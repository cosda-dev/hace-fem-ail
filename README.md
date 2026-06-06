# AIL Policy DSL v0.4.4 - Glass-Box Policy System

## Overview

This implementation delivers a **transparent, auditable, and deterministic policy evaluation system** for Era 5, transforming the AI from a "black box" into a **"glass crystal"** where every decision is backed by cryptographic proof and immutable history.

## Architecture

### Core Components

#### 1. **DSL Parser** (`policy/parser.rs`)
Recursive descent parser for policy conditions:
- Grammar: `expr → or_expr → and_expr → cmp_expr → value`
- Operators: `&&`, `||`, `==`, `!=`, `>=`, `<=`, `>`, `<`
- Values: identifiers, numbers, strings

#### 2. **AST** (`policy/ast.rs`)
Expression tree with binary operations and literals:
```rust
pub enum Expr {
    Binary { op: Op, left: Box<Expr>, right: Box<Expr> },
    Identifier(String),
    Number(i64),
    String(String),
    Boolean(bool),
}
```

#### 3. **Evaluator** (`policy/evaluator.rs`)
Runtime evaluation with context binding:
- `actor.authority_level`: User privilege level
- `actor.class`: Role/category
- `tenant.quota`: Resource allocation

#### 4. **Proof System** (`policy/proof.rs`)
- **FEH (Feature Engine Hash)**: BLAKE3 hash of canonicalized AST
- Canonicalization ensures deterministic, whitespace-independent hashing
- Verification: `verify_decision(expr, feh)` validates rule integrity

#### 5. **Ledger** (`policy/ledger.rs`)
Append-only decision log:
- Records: timestamp, actor, action, resource, effect, result
- Includes: FEH of rule, context hash, node ID
- Query: find by actor, action, or FEH
- Replay: verify past decisions with current context

#### 6. **Policy Engine** (`policy/engine.rs`)
- `evaluate()`: Basic evaluation
- `evaluate_with_proof()`: Full pipeline with ledger recording
- `replay_decision()`: Verify historical decisions
- `verify_decision_feh()`: Check rule integrity via hash

#### 7. **GGUF Streamer** (`policy/cogen_streaming.rs`)
- Cursor-style token streaming for local inference
- Configurable temperature and delays
- Policy-aware streaming interface

#### 8. **RIPE Slicer** (`ripe/`)
- Semantic chunking: 32-64KB grains
- Markdown-aware splitting at `##` boundaries
- Injects YAML metadata: ID, parent, size, tags, condition, FEH
- Validates grain quality (size, content, format)

## Key Features

### ✅ Deterministic Evaluation
Same rule + same context = same result, always.
No ambiguity like string matching.

### ✅ Auditable Decisions  
Every evaluation recorded with FEH proof.
Full traceability of who did what and why.

### ✅ Reproducible Replay
Past decisions can be re-evaluated.
Verify correctness over time.

### ✅ Tamper-Evident
FEH ensures rule integrity.
Any modification → hash mismatch.

### ✅ Composable Conditions
Complex boolean logic: `(A && B) || C`
Proper operator precedence.

### ✅ Multi-Node Consistency
Portable proofs across Rosa nodes.
Same hash on different machines.

## Usage

### Basic Policy Evaluation

```rust
use hace::fem::ail::policy::*;

let mut engine = PolicyEngine::new();

engine.add_rule(
    "read".to_string(),
    "document".to_string(),
    Effect::Allow,
    "actor.authority_level >= 3",
)?;

let request = PolicyRequest {
    action: "read".to_string(),
    resource: "document".to_string(),
    actor_authority: 5,
    actor_class: "Alliag".to_string(),
    tenant_quota: 10,
};

let result = engine.evaluate(&request);
assert!(result); // true
```

### With Proof and Ledger

```rust
use std::fs::OpenOptions;

let mut ledger = Ledger::open("policy.log")?;

let result = engine.evaluate_with_proof(&request, &mut ledger, "node_1")?;

// Decision automatically recorded
let decisions = ledger.read_all()?;
assert_eq!(decisions.len(), 1);
```

### FEH Generation and Verification

```rust
use hace::fem::ail::policy::*;

let expr = parse_policy_condition("actor.authority_level >= 5")?;
let feh = feh(&expr);

assert_eq!(feh.len(), 64); // BLAKE3 hex length
assert!(verify_decision(&expr, &feh)); // true
```

### Replay Decisions

```rust
let decision = ledger.read_all()?.first().unwrap();

let valid = engine.replay_decision(
    decision,
    5,                    // actor_authority
    "Alliag",             // actor_class
    10,                   // tenant_quota
)?;

assert!(valid); // Replay confirms decision
```

### SKB Grain Processing

```rust
use hace::fem::ail::ripe::*;

let config = RipeConfig::default();
let pipeline = RipePipeline::new(config);

// Process single file
let grains = pipeline.process_file("knowledge-base.ail")?;

// Process directory recursively
let all_grains = pipeline.process_directory("skb/")?;

for grain in grains {
    println!("Grain: {} ({}KB)", grain.header.id, grain.header.size_kb);
    println!("Tags: {:?}", grain.header.context_tags);
    
    assert!(grain.verify_feh());
}
```

### GGUF Streaming

```rust
use hace::fem::ail::policy::*;

let config = StreamConfig::default();
let streamer = GGUFStreamer::new(config);

let mut output = String::new();

streamer.stream_tokens("Generate code for...", |token| {
    print!("{}", token); // Cursor-style typing
    output.push_str(token);
}).await?;
```

## Integration with Config-Compiler

The config-compiler uses the DSL parser for policy evaluation:

```rust
use hace_fem::ail::policy::{parse_policy_condition, EvalContext};

let expr = parse_policy_condition(condition)?;
let ctx = EvalContext { actor_authority: 5, .. };
let result = evaluate_policy(&expr, &ctx)?;
```

## Benefits

1. **No String Hacks**: Proper grammar and AST
2. **Extensible**: Easy to add operators and identifiers
3. **Deterministic**: Same input → same output, always
4. **Auditable**: Every decision recorded with proof
5. **Verifiable**: FEH ensures rule integrity
6. **Reproducible**: Decisions can be replayed
7. **Portable**: Consistent across nodes

## ACM 3.0 Alignment

| Stage | Implementation |
|-------|----------------|
| **Input** | Intent + Context (Policy DSL) |
| **Process** | eval(AST) with deterministic evaluation |
| **Gate** | Allow/Deny based on rules |
| **Output** | Decision with proof (FEH) |
| **Proof** | BLAKE3 hash of canonicalized rule |
| **Record** | Append-only ledger (PLB entries) |

## Performance

- **Parsing**: ~100-500μs per condition (one-time)
- **Evaluation**: ~10-50μs per decision
- **FEH**: ~5-20μs (BLAKE3 is fast)
- **Ledger Append**: ~100-500μs (disk I/O bound)

## Migration from v0.4.2

### Before (String Matching)
```rust
if condition.contains("authority_level >= 5") {
    return ctx.actor.authority_level >= 5;
}
// Fragile, can't compose conditions
```

### After (DSL Parser)
```rust
let expr = parse_policy_condition("actor.authority_level >= 5")?;
let result = eval(&expr, &ctx)?;
// Proper parsing + evaluation
```

## Testing

```bash
# Run all tests
cargo test

# Run integration tests
cargo test --features "ail-parser"

# Run specific module
cargo test --lib policy
```

Tests cover:
- DSL parsing and evaluation
- FEH generation and verification
- Ledger operations (append, query, replay)
- Complex policy conditions
- RIPE slicing and validation
- End-to-end scenarios

## Files

- `policy/ast.rs` - Expression tree
- `policy/lexer.rs` - Tokenizer
- `policy/parser.rs` - Recursive descent parser
- `policy/evaluator.rs` - Runtime evaluation
- `policy/proof.rs` - FEH and canonicalization
- `policy/ledger.rs` - Decision log and replay
- `policy/engine.rs` - Policy evaluation engine
- `policy/cogen_streaming.rs` - GGUF streaming
- `ripe/slicer.rs` - Semantic chunking
- `ripe/grain.rs` - Grain structure
- `ripe/validator.rs` - Grain validation

## Future Enhancements (v0.5)

- [ ] PLB (Poly Ledger Block) with Merkle trees
- [ ] Batch decision recording
- [ ] Distributed consensus for multi-node validation
- [ ] Query language for ledger analysis
- [ ] Web interface for audit trail
- [ ] Policy versioning and rollback
- [ ] ZES (Zero-Knowledge) proof support

## License

Internal use only - Era 5 Governance Framework
