# Neutral plan JSON representation card v0.1

## Output envelope

Return one JSON object and no other bytes. Unknown object members and unknown operations are rejected. Member order has no meaning.

## Shape

```json
{
  "inputs": {"name": "TableType"},
  "outputs": {"name": "TableType"},
  "requires": [],
  "ensures": [],
  "effects": [],
  "steps": []
}
```

## Allowed steps

- `input` binds a declared table
- `filter` keeps rows matching an explicit predicate
- `map` constructs declared fields from explicit expressions
- `lookup_join` performs a declared equality lookup
- `group` declares keys and explicit `count` or integer `sum` aggregates

Expressions must use declared fields, local bindings, literals, equality, boolean operators, bounded integer arithmetic, and explicit branches. A step may only read fields available from its source. The task card remains the source for schemas, labels, keys, capacities, preconditions, guarantees, and effects.
