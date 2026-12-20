---
id: enterprise-visitor-gate-cache
title: "Cache per-frame visitor gate decisions by generation"
kind: statechart
status: proposed
parent: enterprise
summary: "The visitor gate caches an allow decision only under the generation
  read before inspecting the facts. Every fact writer commits its update before
  raising the generation, so no frame is ever admitted from a stale cache entry
  after a fact changes."
sources:
  - docs/state/tla/services/enterprise/VisitorGateCache.tla
  - docs/design/enterprise-layer/contracts.md
diagramLinks: {}
model:
  spec: tla/services/enterprise/VisitorGateCache.tla
  config: tla/services/enterprise/VisitorGateCache.cfg
  steps:
    WriteBegin: "A fact writer begins updating view or offer state."
    WriteEnd: "The writer commits the update and raises the gate generation."
    GateBegin: "The gate reads the current generation before inspecting facts."
    GateFinish: "The gate evaluates the facts and caches the allow only under the
      generation it read."
    Frame: "A visitor frame checks the cache against the current generation."
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-20T00:52:30.092Z
  config: tla/services/enterprise/VisitorGateCache.cfg
  modelDigest: 885533aa1f5bd84fc29d89e9895e463cff06b431f64d29d0dd9cf11afd6df66e
  states: 55
  held:
    - TypeOK
    - NoFrameAfterRaise
    - Witness
  broke: []
  unchecked: []
---
# Cache per-frame visitor gate decisions by generation

To avoid re-evaluating Cedar on every visitor frame while keeping revocation
immediate, the gate caches allow decisions keyed by a monotonic generation
counter.

## Who owns what

- **Fact writers**: commit the updated fact first, then raise the generation.
- **Visitor gate**: reads the generation before reading facts, and tags any
  cached allow with that generation so a concurrent raise invalidates it.

## State flow

```mermaid
stateDiagram-v2
    [*] --> Uncached
    Uncached --> Reading: GateBegin (reads gen)
    Reading --> Cached: GateFinish (tags allow with gen)
    Cached --> Uncached: WriteEnd raises gen
```
