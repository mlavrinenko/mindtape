// docs:slice showcase
#import "@local/mindtape:0.10.0": *
#show: task.with(
  title: "Throttle failed logins per IP",
  x-kind: "feat",
  x-priority: (impact: 7, confidence: 0.7, ease: 4),
  status: proposed(2026, 9, 28),
  estimate: (src-files: 2),
  tags: ("stateless",),
  links: edge("depends-on", "add-redis-client.typ"),
)

== AS-IS
Login answers as fast as a script can guess, with no limit per IP.

+ Run `for i in $(seq 50); do curl -so /dev/null -w '%{http_code} ' -d user=ada -d password=x localhost:8080/login; done`.
+ 🔴 It prints `401` fifty times. A script can guess passwords as fast as the server answers.

== TO-BE
- 🟢 After 10 failed logins from one IP in 10 minutes, `/login` returns `429` with a `Retry-After` header.

```sh
$ for i in $(seq 11); do curl -so /dev/null -w '%{http_code} ' -d user=ada -d password=x localhost:8080/login; done
401 401 401 401 401 401 401 401 401 401 429
$ curl -si -d user=ada -d password=x localhost:8080/login | grep -i '^retry-after:'
retry-after: 600
```

== Changes
- `src/auth/limiter.rs`, new: count failures per IP in Redis, each count expiring after 10 minutes.
- `src/auth/login.rs`: ask the limiter before checking the password, and record each failure.

== Alternatives
- A counter in process memory. Each replica would count on its own, so three replicas would allow 30 tries.

== Out of scope
- Locking accounts by username, which needs its own unlock flow.
// docs:end
