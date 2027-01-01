# STATUS — SigmaOS-chmem

- Port of util-linux 2.41.3 `sys-utils/chmem.c` (460 lines) +
  `lib/strutils.c` + `lib/strv.c` + `lib/path.c` semantics.
- Oracle: system `chmem` (util-linux 2.41.3).
- Differential verification: **158 CLI invocations + 28 edge cases —
  all byte-identical** (stdout, stderr, rc, signal), including
  `POSIXLY_CORRECT`, `/dev/full`, non-UTF8 args, argv[0] variants, and
  the `-e ""` NULL-deref SIGSEGV (rc 139).
- Tests: 13 integration tests green; `cargo clippy -- -D warnings` and
  `cargo fmt --check` clean.
- Known limits: `state` writes are EPERM-gated for non-root (verified
  up to the syscall boundary); zone/sysfs reads verified against the
  live `/sys/devices/system/memory` tree.

<!-- sigmaos-whats-next:begin -->

## What's next

- **Declared maturity:** `stable`
- Regression-watch: keep parity audits green, respond to fleet issues, and document behavior changes in `wiki/`.
- Agent entry points: `AGENTS.md` (rules), `STATUS.md` (current state + fleet connections), `COMPONENT.toml` (contract), `wiki/` (full docs).

<!-- sigmaos-whats-next:end -->
