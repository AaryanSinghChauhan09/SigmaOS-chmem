# SigmaOS-chmem

chmem — set a particular size or range of memory online/offline (util-linux port)

**Status:** stable · GPL-3.0-or-later

## Component Contract

- **Provides:** `sigmaos-chmem`
- **Depends on:** none declared

## Overview

`chmem` — set a particular size or range of memory online/offline.
Faithful Rust port of the util-linux `chmem(8)` tool, verified
byte-identical against the system util-linux 2.41.3 oracle
(stdout, stderr, and exit codes).

## Features

- `-e/--enable`, `-d/--disable` `<size|start-end|block>` — memory hotplug
  via `/sys/devices/system/memory/memoryN/state`
- `-b/--blocks` — operand is a block index / index range instead of bytes
- `-z/--zone <name>` — restrict to a memory zone
  (DMA/DMA32/Normal/Highmem/Movable/Device)
- `-v/--verbose` — print per-block action lines
- Full `ul_parse_size` semantics (1024/1000 suffixes, `XiB`/`XB` forms,
  fractions, base-0 `strtoumax` octal/hex, bare numbers = MiB)
- `versionsort` directory ordering, `strcasestr`/`strncasecmp` zone
  matching, `size_to_human_string` 1-letter suffix formatting
- Permuting `getopt_long` replica with unique-prefix abbreviation,
  `{d,e}` mutual exclusion, `POSIXLY_CORRECT` support
- Faithful upstream quirk: empty split (`-e ""`) reproduces the C
  NULL-deref SIGSEGV

## Usage

```sh
sigmaos-chmem --enable 1G
sigmaos-chmem --disable 0x0-0x7ffffff
sigmaos-chmem --blocks --enable 0-3
sigmaos-chmem --zone Movable --enable 128M
```

## License

GPL-3.0-or-later

## See Also

- [Repository](https://github.com/AaryanSinghChauhan09/SigmaOS-chmem)
- [README](../README.md) · [AGENTS](../AGENTS.md) · [COMPONENT.toml](../COMPONENT.toml)
- [SigmaOS Fleet Registry](https://github.com/AaryanSinghChauhan09/SigmaOS)
- [SigmaOS Documentation](https://github.com/AaryanSinghChauhan09/SigmaOS/wiki)
