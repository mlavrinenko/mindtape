#import "@local/mindtape:0.4.0": *
#show: task.with(
  title: "Add a Redis client to the app state",
  x-kind: "feat",
  priority: ice(impact: 7, confidence: 0.8, ease: 6),
  status: proposed(2026, 9, 25),
  estimate: (src-files: 3),
  tags: ("stateless",),
)

== AS-IS
AppState holds a Postgres pool and nothing else, so no replica shares a counter.

+ Open `src/state.rs`.
+ 🔴 `AppState` holds a Postgres pool and nothing else. A handler that needs a counter shared by every replica has nowhere to keep it.

== TO-BE
- 🟢 Handlers reach a pooled Redis connection through `AppState`.

```rust
let redis = ConnectionManager::new(&config.redis_url).await?;
let state = AppState { db, redis };
```

== Changes
- `Cargo.toml`: add the `redis` crate with its `tokio-comp` and `connection-manager` features.
- `src/config.rs`: read `REDIS_URL` from the environment.
- `src/state.rs`: open a `ConnectionManager` from `REDIS_URL` at startup and keep it in `AppState`.

== Alternatives
- Counters in Postgres. Every failed login would become a write to the primary database.

== Out of scope
- Caching responses in Redis. This task only connects to it.
