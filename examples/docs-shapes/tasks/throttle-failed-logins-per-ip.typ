#import "@local/mindtape:0.4.0": *

#show: task.with(
  title: "Throttle failed logins per IP",
  status: todo(2026, 9, 1),
  x-difficulty: 2,
  x-kind: "feat",
  x-score: (impact: 6, confidence: 0.9, ease: 6),
)

== AS-IS

Every login attempt reaches the password check, with no slowdown.

+ Send 50 wrong passwords for one account from one IP.
+ 🔴 Every attempt reaches the password check, and none is slowed down.

== TO-BE

- 🟢 After 5 failed logins in a minute, an IP gets `429 Too Many Requests`.

== Changes

- `src/auth/login.rs`: count failures per IP and refuse past the limit.
- `src/state.rs`: keep the failure counters in `AppState`.

== Out of scope

- Locking the account itself. This task slows down one IP.
