# Working on rust-card

- Keep request parsing, business rules, and SQL close to their feature. Extract a function when it gives a name to a clear step. Use typed inputs and return values where they make a contract easier to follow.
- Keep the crate free of unsafe code. Return errors with context using `Result` and `?`, including in test setup. Use assertions for the behavior a test checks. Keep internal errors and secrets out of HTTP responses.
- Use Axum state and the connection handles supplied by SQLx and Redis. Pass dependencies by reference inside a request. Move the handles a background task needs into that task. Run CPU-intensive password work on Tokio's bounded blocking path.
- Keep SQL transactions explicit. Lock transfer rows in ID order, record balances and ledger entries in the same transaction, and evict old cache versions after commit.
- Verify changes with `cargo fmt --all -- --check`, `cargo clippy --locked --all-targets -- -D warnings`, and `./scripts/test`. Use the Java-to-Rust inventory in `docs/test-parity.md` when changing migrated behavior.

The safety and verification guidance is adapted from [Google’s migrate-to-rust skill](https://github.com/google/skills/tree/main/skills/developers/migrate-to-rust).
