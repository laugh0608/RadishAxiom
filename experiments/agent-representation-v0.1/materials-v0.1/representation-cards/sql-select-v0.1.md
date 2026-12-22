# SQL representation card v0.1

## Output envelope

Return one SQLite-compatible `SELECT` statement. Do not return a semicolon, comments, DDL, DML, a second statement, Markdown, or prose.

## Allowed constructs

- named input tables and their declared columns
- `SELECT`, `FROM`, `WHERE`, `JOIN` with explicit equality predicates
- `CASE` expressions
- `GROUP BY`, `COUNT(*)`, and integer `SUM`
- aliases needed to name the declared output fields

## Prohibited constructs

- writes, temporary tables, user-defined functions, extensions, external tables, windows, ordering dependencies, nondeterministic functions, and side effects
- implicit joins, implicit keys, guessed defaults, or fields absent from the task card

## Contract rules

The statement must satisfy the task card's preconditions, guarantees, output schema, field labels, and pure-effect boundary. SQL execution success is only an adapter input. The verifier and Evidence checker determine the registered result.
