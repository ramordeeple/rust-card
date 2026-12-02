# Bankcards in Rust

An Axum service for issuing cards and moving funds between cards owned by one user. Each feature directory owns its HTTP routes, validation, and SQL. For example, `src/transfers/own.rs` coordinates a transfer, `accounts.rs` handles row locks and balance rules, and `ledger.rs` persists and replays receipts. PostgreSQL owns balances and the transfer ledger. Redis caches masked card details for five minutes.

## Run locally

Install stable Rust, PostgreSQL and Redis or a Compose-compatible container runtime. On GNU/Linux, install clang and mold. Cargo uses mold for development and release builds on that target.

1. Copy `.env.example` to `.env`. Set `ADMIN_PASSWORD`. Generate separate base64 values for `SECURITY_JWT_SECRET` and `SECURITY_ENC_KEY` with `openssl rand -base64 32`.
2. Run `docker compose up -d db redis`, then `cargo run --locked`. For the containerized service, run `docker compose up --build -d`. Add `--profile monitoring` before `up` to include Prometheus and Grafana.
3. Open Swagger UI at `http://localhost:8080/swagger-ui`. Log in with `POST /api/v1/auth/login`, then use the returned bearer token. The OpenAPI document is available at `/v3/api-docs` and `/v3/api-docs.yaml`. Swagger UI loads its assets from jsDelivr.

## Compatibility

SQLx runs migrations at startup. The migrations support fresh databases and the original Liquibase tables. Migration 0002 replaces the legacy cascading card-owner foreign key. PostgreSQL rejects user deletion while that user still owns cards. To use existing data, point `DATABASE_URL` (or the original `DB_URL`, `DB_USERNAME`, and `DB_PASSWORD`) at the existing PostgreSQL server and retain both original keys. The service reads legacy bcrypt hashes, uses the same AES-GCM envelope, and selects the JWT HMAC algorithm by key length as JJWT does. Redis uses a separate key prefix for JSON values. The Rust service rechecks whether an account is enabled on each authenticated request. A disabled account receives HTTP 401 even when its JWT is still valid.

`ADMIN_NAME` and `ADMIN_PASSWORD` bootstrap an administrator. The optional `TEST_USERNAME` and `TEST_USER_PASSWORD` pair bootstraps a user. Existing accounts keep their credentials. Set `SPRING_PROFILES_ACTIVE=dev` to enable admin seeding, thread diagnostics, and card load tests. The classic seeder runs up to 20 workers and the modern seeder up to 50. A load test runs within its HTTP request, one batch per process with up to 50 concurrent reads. Omit Redis configuration to serve card details directly from PostgreSQL.

Amounts use exact decimals. A top-up rejects a repeated request ID. A transfer retry returns the original receipt to its owner. A PostgreSQL transaction covers the balance updates and ledger insert. Every writer advances the card version. Reads check ownership and version before using Redis, so even a late cache write cannot hide a committed balance change.

## Request limits

Login allows 50 attempts per second per process and returns HTTP 429 when that rate is exceeded. Password hashing and verification share a limit based on available CPU parallelism. When all bcrypt workers are busy, additional requests get HTTP 503 immediately.

Set `DB_MAX_CONNECTIONS` to fit your PostgreSQL connection budget across replicas. The default is 50 per process. API connections use a 2-second pool checkout timeout, a 2-second lock timeout, and a 5-second statement timeout. SQLx migrations use a separate startup connection. A database timeout returns HTTP 503. Reuse the original `requestId` when retrying a transfer.

## Java vs Rust release benchmark

**Rust served 1.58× as many mixed-workload requests per second and used much less charged container memory.** Both versions slowed substantially when all clients transferred funds between the same two cards.

### Setup

- Tested on December 2, 2026 on an AMD Ryzen 5 5600G with 6 cores and 12 logical CPUs. Podman, the load generator, PostgreSQL 16, and Redis 7 ran on the same host.
- Built the [Java reference at `528bcfb`](https://github.com/ramordeeple/card-management/tree/528bcfb) with its Maven Dockerfile and ran OpenJDK 21.0.13.1 with the image's ZGC and `MaxRAMPercentage=75` settings. Built the Rust image with `cargo build --locked --release` and mold. Local image IDs were `9fc317733240` for Java and `fafad6c977c0` for Rust.
- Ran one app at a time with the same 1 GiB memory limit and a 50-connection database pool limit. Each started from a clone of the same PostgreSQL fixture with 101,024 cards, 200,000 ledger rows, and matching owner indexes. Redis was cleared between apps and card details were warmed before measurement. Both apps logged at WARN or above, with Java's bearer-token request logger disabled.
- Used a `uv run` load generator with 32 persistent HTTP/1.1 connections and one outstanding request per client. Each workload had an 8-second warm-up followed by three 10-second measurement windows. Requests used previously issued JWTs and a 10-second client socket timeout. The mixed workload was 60% card details, 30% first-page lists, and 10% transfers between a user’s own cards, with a separate user per client. The hot workload sent every transfer through the same two cards, in both directions.

### Results

Throughput counts successful responses per second. Parentheses show the range across the three windows. Latencies are the median of each window's p95 or p99, including failed attempts. SQL statements per attempt come from `pg_stat_statements` and exclude transaction control statements.

| Workload | App | Requests/s (range) | p95 (ms) | p99 (ms) | SQL per attempt | Errors / attempts |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| Warm card details | Java | 3,873 (3,074–4,785) | 16.6 | 22.5 | 2.00 | 0 / 117,382 |
| Warm card details | Rust | 7,767 (7,742–7,770) | 9.6 | 13.2 | 2.00 | 0 / 232,887 |
| First page of 20 cards | Java | 3,940 (3,171–3,956) | 15.6 | 21.2 | 4.00 | 0 / 110,733 |
| First page of 20 cards | Rust | 6,000 (5,961–6,000) | 11.4 | 15.5 | 3.00 | 0 / 179,692 |
| Mixed workload | Java | 4,094 (3,664–4,213) | 17.3 | 23.6 | 3.30 | 0 / 119,816 |
| Mixed workload | Rust | 6,454 (6,408–6,459) | 12.4 | 17.0 | 2.90 | 0 / 193,385 |
| Transfers on one card pair | Java | 132 (130–138) | 108.7 | 10,014.8 | 6.95 | 81 / 4,094 |
| Transfers on one card pair | Rust | 143 (137–144) | 742.2 | 1,217.9 | 7.00 | 0 / 4,340 |

Memory covers the application container alone. Idle is sampled just after readiness. Peaks are the highest values sampled every 100 ms during the measurement windows. Cgroup memory is the charge recorded by Linux for the container, including file-cache charges. Process RSS counts resident mappings and can be inflated by ZGC's heap mappings. [OpenJDK explanation of ZGC's RSS accounting](https://inside.java/2025/10/20/jdk-25-performance-improvements/#jdk-8350441-zgc-overhaul-page-allocation)

| Metric | Java | Rust | Saved |
|---|---:|---:|---:|
| Idle container RAM | 1,007.3 MiB | 14.5 MiB | 992.8 MiB (98.6%) |
| Peak container RAM | 1,024.0 MiB | 25.9 MiB | 998.1 MiB (97.5%) |
| Local container image size | 292.5 MB | 96.2 MB | 196.3 MB (67.1%) |

Process RSS was 1,502.8 MiB idle and 2,509.8 MiB peak for Java, and 9.0 MiB idle and 18.9 MiB peak for Rust.

### What explains the results

**Reads and mixed traffic.** Warm card details took two SQL statements in both implementations. Rust still processed roughly twice as many requests per second in that test. For a first-page list, Rust selected the card and owner fields in one joined query and used three SQL statements per request overall. Java's JPA path used four. In the mixed run, the app containers used about 1.29 CPU-seconds per 1,000 successful Java requests and 0.29 for Rust. These are measurements of the whole request stack. Java's throughput also improved across the warm-cache samples, and its memory charge reached the cap. The size of the gap is specific to these builds, warm-up, and memory settings. [Rust list query](src/cards/list.rs)

**Hot-card transfers.** Both implementations serialize conflicting balance updates on PostgreSQL row locks. The locking queries dominated database execution time, which summed to about 120 ms per attempt for Java and 213 ms for Rust. Both app containers averaged below one CPU core of use. Java had the lower p95, and its p99 reached the client timeout. Rust completed every request, with a higher p95 and a much lower p99. All 81 timed-out Java requests still committed. Including warm-up, Java returned 19,492 successful transfer responses for 19,573 ledger commits, and Rust returned 30,050 responses for 30,050 commits. Account totals and the hot pair's balances reconciled in both databases. [Rust lock ordering](src/transfers/accounts.rs)

**Conclusion.** Rust is the better fit for this deployment when the priorities are mixed-traffic throughput and a small memory footprint. Capacity for a busy card pair depends on database lock hold time and tail latency. The closed-loop local runs characterize these workloads over short windows. Production capacity still needs a longer run with the intended traffic, database latency, and resource limits.

## Verification

Run the following checks from the repository root.

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
scripts/test
```

The test runner starts disposable PostgreSQL and Redis containers using Podman or Docker and stops them on exit. To use existing test services, set both `DATABASE_URL` (with permission to create databases) and `TEST_REDIS_URL` (a dedicated test Redis database), then run `cargo test --locked`. SQLx creates an isolated PostgreSQL database for each integration test. Run `cargo test --locked --lib` for the database-independent unit tests. The [test parity inventory](docs/test-parity.md) maps all Java cases to Rust test names.

The feature modules use typed extractors, standard traits, and explicit error returns following Google’s [Comprehensive Rust course](https://google.github.io/comprehensive-rust/idiomatic/welcome.html).

## Thesis defense

The thesis evaluates a migration of Bankcards from Java 21 and Spring Boot to Rust. The project keeps the core banking workflows, PostgreSQL records, and Redis-backed card details. It changes how the application expresses authorization, queries, transactions, and concurrency. The evaluation uses the original Java tests as a behavioral baseline and compares both release builds under the same workloads.

### What changed and why

| Area | Java reference | Rust solution |
| --- | --- | --- |
| Application structure | Spring controllers call services, repositories, and mappers organized by technical layer. | The Rust code uses vertical slices. Axum modules group routes, input types, rules, and SQL by feature. Following a transfer takes you from the handler to the balance and ledger operations in the same directory. Axum state carries the SQLx pool and Redis connection manager. [Transfer module](src/transfers/mod.rs) · [Application state](src/app/mod.rs) |
| HTTP and security | Spring Security, JJWT, bcrypt, and DTOs implement the API. | Axum's typed `User` and `Admin` extractors enforce access at the handler boundary, and SQL checks card ownership. The authenticated request reloads the enabled flag and role from PostgreSQL, so a disabled account loses access even with a valid token. The port retains bcrypt hashes, JJWT's HMAC key-length rules, and the Java AES-GCM envelope. [Authorization](src/auth/principal.rs) · [JWT](src/auth/tokens.rs) · [Card encryption](src/cards/pan.rs) |
| Queries and errors | Spring Data JPA and Hibernate map entities and manage persistence. | SQLx executes explicit, parameterized SQL. The card list selects the required card and owner fields in one joined page query. The count and page read share a read-only repeatable-read snapshot. Sort fields are allowlisted. Handlers return `Result` and propagate failures with `?`. Expected errors become structured HTTP responses. Clients receive a generic error for unexpected database failures. [Card list](src/cards/list.rs) · [Sorting](src/cards/page.rs) · [HTTP errors](src/app/error.rs) |
| Money and transactions | `BigDecimal`, Spring transactions, ordered pessimistic locks, and a unique request ID protect transfers. | `rust_decimal` and PostgreSQL `NUMERIC` preserve exact amounts. Validation rejects fractional cents before the transaction starts. SQLx makes the transaction boundary explicit and locks both owned cards in one ordered `SELECT ... FOR UPDATE`. A transaction-scoped advisory lock serializes requests with the same ID before a ledger row exists. [Amount validation](src/transfers/amount.rs) · [Row locks](src/transfers/accounts.rs) · [Request IDs](src/transfers/ledger.rs) |
| Cache consistency | Spring uses a versioned cache and transaction-aware eviction. | Rust uses Redis JSON keys scoped to owner, card, and version. The handler checks ownership and version in PostgreSQL before a cache hit can be returned. Card updates advance the version in the same database transaction and evict old keys after commit. [Card details](src/cards/details.rs) · [Cache](src/cards/cache.rs) |
| Schema and deletion | Liquibase creates the schema with `ON DELETE CASCADE` on the card-owner foreign key. | SQLx migrations support a fresh database and the legacy tables. Migration 0002 replaces that cascade with `ON DELETE NO ACTION`, so PostgreSQL rejects deleting an owner with cards. Foreign keys from the ledger also protect cards with transaction history. [Schema](migrations/0001_bankcards.sql) · [Foreign-key migration](migrations/0002_prevent_cascading_card_deletes.sql) |
| Runtime and builds | Java 21 virtual threads handle requests, and a multi-stage Maven build ships the JAR with a JRE. | Tokio uses a multithreaded scheduler for async I/O and a bounded blocking path for bcrypt. The multi-stage Cargo build links a release binary with mold and runs it as a numeric non-root user on Debian slim. Axum drains in-flight HTTP requests on SIGTERM or Ctrl-C. [Password workers](src/auth/password.rs) · [Server lifecycle](src/main.rs) · [Dockerfile](Dockerfile) |

### Professor FAQ

**What is the contribution of the thesis?**

The contribution is a working migration with explicit correctness guarantees and a measurable evaluation. PostgreSQL transactions, lock ordering, and cache versions were already part of the Java design. The Rust implementation carries those guarantees forward, serializes duplicate request IDs before the insert, tightens account and deletion behavior, and measures the costs of both implementations. [Java reference and experiment](#java-vs-rust-release-benchmark)

**Why Rust, and what is the trade-off?**

Rust was chosen to test whether a native service with explicit data access could lower resource use and improve throughput for this API. Ownership and borrowing help prevent memory errors and data races in safe application code. The trade-off is maintaining the SQL, error mapping, and HTTP wiring explicitly. `#![forbid(unsafe_code)]` enforces the application-code rule at compile time. Dependencies have their own safety boundaries, and financial invariants still need database constraints and tests. [Crate policy](src/lib.rs) · [HTTP errors](src/app/error.rs)

**Is the Rust service a drop-in replacement?**

The port preserves the tested core API workflows and supports the existing tables, password hashes, JWT signing key, and card encryption key. The deliberate differences include the owner-deletion constraint, the enabled-account check for existing JWTs, and new Redis cache keys that repopulate on reads. A cutover should be rehearsed on a copy of the Java database with the original keys, then verified with login, card reads, and a transfer. The legacy-schema regression test recreates the Java cascade constraint, runs the SQLx migrator, and verifies that the owner and card survive a rejected delete. [Compatibility](#compatibility) · [Migration test](tests/migrations.rs)

**What happens when two requests try to spend the same balance?**

Both must obtain the source row lock before checking funds. The second request sees the balance left by the first committed transfer. Ordering the locks by card ID gives a transfer and its reverse the same acquisition order. The debit, credit, version updates, and ledger insert commit together. The rollback test forces the credit to fail after debiting and verifies that the debit is undone and the request ID can be reused. [Transfer handler](src/transfers/own.rs) · [Concurrency tests](tests/api/transfers/concurrency.rs) · [Rollback test](tests/api/transfers/rollback.rs)

**Can a client retry after a timeout without moving the money twice?**

Yes, with the same request ID. The advisory lock serializes an in-progress request and its retry across service instances that use the same PostgreSQL database. The unique constraint is the database backstop. An own-card transfer returns the saved receipt only to its owner. A duplicate top-up returns a duplicate-request error and adds no second credit. The request ID identifies the original operation, so a new payment needs a new request ID. [Ledger](src/transfers/ledger.rs) · [Top-up](src/transfers/top_up.rs) · [Concurrent retry tests](tests/api/transfers/concurrency.rs)

**What happens if Redis is stale or unreachable?**

A reader that starts after commit looks up the new version. Even if an earlier read writes an old Redis value after the eviction, that value sits under the old key and expires after five minutes. Runtime cache misses and Redis read failures fall back to PostgreSQL. At startup, the service requires a connection if a Redis URL is configured. Running without a Redis URL uses PostgreSQL directly. [Cache](src/cards/cache.rs) · [Startup](src/startup/mod.rs) · [Late-fill regression test](tests/api/cache/reads.rs)

**Why use async workers and still keep a semaphore?**

Async database and Redis operations let Tokio run other tasks while requests wait for I/O. The scheduler can use multiple CPU cores. Bcrypt is CPU-bound, so it runs on blocking threads with a semaphore sized to the available parallelism. The permit stays with the hashing work even if the HTTP request is cancelled. This bounds CPU work during login bursts and lets the service return HTTP 503 immediately when the workers are occupied. The configurable SQLx pool limits database connections separately. [Password workers](src/auth/password.rs) · [Database pool](src/startup/mod.rs)

**How did you demonstrate parity and test beyond the Java suite?**

The parity inventory maps 42 Java test methods covering 45 cases to Rust tests. The Rust suite has 59 tests, including integration tests against disposable PostgreSQL and Redis and unit tests for decimal precision, JWTs, and the AES-GCM format. Additional cases cover duplicate requests racing each other, rollback after a failed credit, a disabled account with an issued JWT, and the foreign key on fresh and migrated databases. [Parity inventory](docs/test-parity.md) · [Test runner](scripts/test)

**What do the benchmark results actually prove?**

In the defined mixed workload, Rust served 6,454 requests/s versus 4,094 for Java. Across the measured runs, the application containers peaked at 25.9 versus 1,024.0 MiB of charged cgroup memory. The comparison covers the whole stack under the recorded resource limits, JVM settings, and short warm-up. Warm card details took the same number of SQL statements, while the first-page list used one fewer in Rust. Isolating the effect of the language, framework, SQL, and runtime settings would require separate experiments. [Benchmark setup and results](#java-vs-rust-release-benchmark)

**Is it ready for high-load production, and what would you optimize next?**

The local benchmark establishes a baseline. With transfers on one card pair, PostgreSQL row-lock waits dominated and both application containers averaged less than one core. Rust had the higher p95 and the lower p99 in that test. I would profile transaction lock hold time for hot cards, check query plans for large filtered pages, and run a longer saturation test with the intended database latency and traffic mix before setting a capacity target. [Benchmark analysis](#what-explains-the-results)

**How are image size, RAM, and mold related?**

The 96.2 MB Debian-based Rust image is the uncompressed local container image size. The 25.9 MiB peak is runtime container memory charged during the benchmark. Mold runs in the build stage to speed linking. A separate x86-64 experiment built a stripped static musl binary with mold and produced 17.7 MB on Alpine and 9.0 MB on `scratch`. Both prototypes passed the PostgreSQL and Redis smoke test. The benchmark uses the Debian image in the repository. [Dockerfile](Dockerfile) · [Benchmark setup](#setup)

### Suggested live demonstration

1. In Swagger UI, use an administrator to create a test user and issue two cards to that user. Log in as the owner, top up one card, and record both balances. Send `POST /transfers/own` with a fresh `requestId`, then repeat it. Show that both responses carry the same receipt ID and that only the first call changes the balances. [OpenAPI contract](docs/openapi.yaml)
2. Run `scripts/test concurrent_transfer_replays_identical_receipt` and `scripts/test late_cache_fill_cannot_make_next_read_return_old_balance`. These tests put concurrent retries and a stale Redis write on display. [Concurrency test](tests/api/transfers/concurrency.rs) · [Cache test](tests/api/cache/reads.rs)
3. Present the mixed and hot-card workload rows together to show how contention changes throughput and tail latency. [Results](#results)
