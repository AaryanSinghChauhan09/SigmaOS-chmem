# AGENTS.md — SigmaOS-chmem

## Build & Test

```sh
cargo build
cargo test
cargo clippy -- -D warnings
cargo fmt --check
```

## Rules

- No unsafe code in `main.rs` (`#![forbid(unsafe_code)]`); libc FFI lives in `lib.rs`.
- No hardcoded secrets — env vars or secret manager only.
- GPL-3.0-or-later. SigmaOS identity only; no upstream project references.
- Single `main` branch; tests follow AAA pattern.
- Component manifest: `COMPONENT.toml`. Interconnect: `tools-sigmaos.sh`.
- NO DEMO & NO STUB — real working code only.

## Component notes

- Faithful port of util-linux `chmem(8)`; sysfs backend is
  `/sys/devices/system/memory` (`memoryN/state`, `valid_zones`,
  `block_size_bytes`, `phys_index`, `phys_device`).
- Empty `ul_strv_split` result (`-e ""`, `-e "-"`) reproduces the
  upstream NULL-deref SIGSEGV.
- All stdout goes through buffered `stdout_write_bytes` so `/dev/full`
  surfaces `write error` at exit like C stdio.
- All stdout goes through buffered `stdout_write_bytes` so `/dev/full`
  surfaces `write error` at exit like C stdio.

## Repository Skill

- Read `.agents/skills/sigmaos-chmem-maintenance/SKILL.md` before changing code, tests, manifests, or documentation.
- Also load `.agents/skills/sigmaos-debian-mint-parity/SKILL.md`, `.agents/skills/sigmaos-testing-and-verification/SKILL.md`, and `.agents/skills/sigmaos-docs-wiki-and-security/SKILL.md`.
