Working on rust-card

* Keep request parsing, business rules, and SQL close to their feature. Extract a function when it gives a name to a clear step. Use typed inputs and return values where they make a contract easier to follow.
* Keep the crate free of unsafe code. Return errors with context using Result and ?, including in test setup. Use assertions for the behavior a test checks. Keep internal errors and secrets out of HTTP responses.
* Design ownership before implementation. Transfer ownership only when needed. Prefer shared references for read-only access and exclusive mutable references for mutation. Ensure references never outlive their owners. Keep borrows as short as practical and rely on non-lexical lifetimes.
* Resolve borrow checker conflicts by reconsidering ownership, operation ordering, and data boundaries. Do not introduce unnecessary cloning, reference counting, interior mutability, synchronization primitives, or artificial 'static bounds merely to satisfy the compiler. Prefer lifetime elision where possible.
* Use Axum state and the connection handles supplied by SQLx and Redis. Pass dependencies by reference inside a request. Move the handles a background task needs into that task. Run CPU-intensive password work on Tokio’s bounded blocking path.
* Avoid holding locks, borrowed connection resources, or database transactions across unrelated .await points. Keep blocking operations off async executor threads. Make background task ownership and cancellation behavior explicit.
* Keep SQL transactions explicit. Lock transfer rows in ID order, record balances and ledger entries in the same transaction, and evict old cache versions after commit.
* Preserve financial invariants. Use exact monetary representations and checked arithmetic where overflow is possible. Keep balance changes atomic and ensure retries cannot duplicate financial operations.
* Preserve externally observable Java behavior unless a change is intentional and documented. Cover error responses, validation, transaction semantics, concurrency, and edge cases with regression tests. Prefer idiomatic Rust over mechanically reproducing Java abstractions.
* Prefer concrete types and straightforward control flow. Introduce traits, generics, shared abstractions, and new dependencies only when they solve a demonstrated problem.
* Run cargo check --locked --all-targets after meaningful implementation changes. Verify changes with cargo fmt --all -- --check, cargo clippy --locked --all-targets -- -D warnings, and ./scripts/test. Use the Java-to-Rust inventory in docs/test-parity.md when changing migrated behavior.
* Do not weaken tests, suppress compiler diagnostics, or change public behavior merely to make verification pass. Report verification failures and checks that could not be run.

The original safety and verification guidance is adapted from Google’s migrate-to-rust skill.