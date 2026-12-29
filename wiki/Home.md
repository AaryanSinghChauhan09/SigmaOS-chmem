# SigmaOS-chmem

chmem(8)-compatible memory hotplug tool: enable/disable memory blocks via /sys/devices/system/memory state writes, size/range/block operands, zone filtering, versionsort dir ordering, permuting getopt_long with {d,e} exclusion and empty-split NULL-deref fidelity (util-linux chmem port)

## Overview

`SigmaOS-chmem` — chmem(8)-compatible memory hotplug tool: enable/disable memory blocks via /sys/devices/system/memory state writes, size/range/block operands, zone filtering, versionsort dir ordering, permuting getopt_long with {d,e} exclusion and empty-split NULL-deref fidelity (util-linux chmem port). It follows the fleet-wide
engineering principles: single responsibility, fail-fast errors, secure
defaults, AAA-tested code, and SigmaOS identity only.

## Component Contract

See `COMPONENT.toml` for the machine-readable contract (`provides`,
`depends_on`, maturity). See `AGENTS.md` for agent/contributor rules.

## See Also

- [SigmaOS](https://github.com/AaryanSinghChauhan09/SigmaOS) — fleet connector and registry
