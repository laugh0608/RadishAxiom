# Axiom projection representation card v0.1

## Output envelope

Return one complete symbolic Axiom IR v0.1 projection and no other bytes. Do not emit content IDs, canonical digests, Evidence states, trust claims, or Markdown.

## Required concepts

- declared record and table types with explicit capacities
- public and sensitive field labels
- named input and output ports
- typed nodes using the registered `input`, `filter`, `map`, `lookup_join`, and `group` operations
- explicit expressions and local bindings
- `requires`, `ensures`, `effects`, and `noninterference` contracts from the task card

The adapter normalizes the projection, computes canonical identities, derives obligations, and rejects unknown fields, operations, labels, versions, or dangling references. The candidate cannot claim `proved`, `checked`, `unknown`, `failed`, or `trusted`. Those states come from the verification and Evidence stages.

This projection is an experiment representation. It is not `.rax` source syntax and it does not change the Axiom IR or Evidence public formats.
