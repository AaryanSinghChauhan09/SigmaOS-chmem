// SPDX-License-Identifier: GPL-3.0-or-later
//! `chmem` — set a particular size or range of memory online/offline.
//!
//! Faithful port of util-linux 2.41.3 `sys-utils/chmem.c`.

#![forbid(unsafe_code)]

use sigmaos_chmem as cm;
use std::env;
use std::os::unix::ffi::OsStrExt;
use std::process::exit;
use std::sync::OnceLock;

static ARGV0: OnceLock<Vec<u8>> = OnceLock::new();
static PROG: OnceLock<Vec<u8>> = OnceLock::new();

fn argv0_raw() -> &'static [u8] {
    ARGV0.get().map(Vec::as_slice).unwrap_or(b"chmem")
}
fn prog() -> &'static [u8] {
    PROG.get().map(Vec::as_slice).unwrap_or(b"chmem")
}

const USAGE_SUFFIX: &str = " [options] [SIZE|RANGE|BLOCKRANGE]\n\nSet a particular size or range of memory online or offline.\n\nOptions:\n -e, --enable       enable memory\n -d, --disable      disable memory\n -b, --blocks       use memory blocks\n -z, --zone <name>  select memory zone (see below)\n -v, --verbose      verbose output\n -h, --help         display this help\n -V, --version      display version\n\nSupported zones:\n DMA\n DMA32\n Normal\n Highmem\n Movable\n Device\n\nFor more details see chmem(8).\n";

const VERSION: &str = "chmem from util-linux 2.41.3\n";

fn usage() -> ! {
    let mut b = Vec::new();
    b.extend_from_slice(b"\nUsage:\n ");
    b.extend_from_slice(prog());
    b.extend_from_slice(USAGE_SUFFIX.as_bytes());
    cm::stdout_write_bytes(&b);
    cm::close_stdout_or_exit(0);
}

fn version() -> ! {
    cm::stdout_write(VERSION);
    cm::close_stdout_or_exit(0);
}

/// `errtryhelp`: diagnostic + Try-line then exit 1.
fn gopt_err(msg: &[u8]) -> ! {
    let mut b = Vec::with_capacity(argv0_raw().len() + msg.len() + 3);
    b.extend_from_slice(argv0_raw());
    b.extend_from_slice(b": ");
    b.extend_from_slice(msg);
    b.push(b'\n');
    cm::stderr_write_bytes(&b);
    let mut t = Vec::new();
    t.extend_from_slice(b"Try '");
    t.extend_from_slice(prog());
    t.extend_from_slice(b" --help' for more information.\n");
    cm::stderr_write_bytes(&t);
    exit(1);
}

/// Long option table in declaration order: (name, char, required_arg).
const LONGOPTS: &[(&str, u8, bool)] = &[
    ("blocks", b'b', false),
    ("disable", b'd', false),
    ("enable", b'e', false),
    ("help", b'h', false),
    ("verbose", b'v', false),
    ("version", b'V', false),
    ("zone", b'z', true),
];

/// `ul_excl_t` row { 'd','e' }.
fn excl_check(seen: &mut u8, c: u8) {
    let bit = match c {
        b'd' => 1u8,
        b'e' => 2u8,
        _ => return,
    };
    if *seen & !bit != 0 {
        cm::errx_b(1, b"mutually exclusive arguments: --disable --enable");
    }
    *seen |= bit;
}

struct Parsed {
    cmd: i32, // 0=enable 1=disable 2=none (CMD_MEMORY_*)
    use_blocks: bool,
    verbose: bool,
    zone: Option<Vec<u8>>,
    /// number of non-option operands
    operands: usize,
    /// the single operand bytes (argv[optind])
    operand: Option<Vec<u8>>,
}

/// getopt_long("bdehvVz:") emulation — permuting;
/// `POSIXLY_CORRECT` stops at the first non-option.
fn getopt(args: &[Vec<u8>], p: &mut Parsed, excl_seen: &mut u8) {
    let posix = env::var_os("POSIXLY_CORRECT").is_some();
    let mut i = 0usize;
    let mut boundary = false;
    while i < args.len() {
        let a = &args[i];
        if boundary {
            p.operands += 1;
            if p.operand.is_none() {
                p.operand = Some(a.clone());
            }
            i += 1;
            continue;
        }
        let b = a.as_slice();
        if b == b"--" {
            boundary = true;
            i += 1;
            continue;
        }
        if b.len() <= 1 || b[0] != b'-' {
            if posix {
                for a2 in &args[i..] {
                    p.operands += 1;
                    if p.operand.is_none() {
                        p.operand = Some(a2.clone());
                    }
                }
                break;
            }
            p.operands += 1;
            if p.operand.is_none() {
                p.operand = Some(a.clone());
            }
            i += 1;
            continue;
        }
        if b[1] == b'-' {
            // long option
            let body = &b[2..];
            let eq = body.iter().position(|&c| c == b'=');
            let (name, attached) = match eq {
                Some(pp) => (&body[..pp], Some(&body[pp + 1..])),
                None => (body, None),
            };
            let mut cands: Vec<&'static str> = Vec::new();
            for (lname, _, _) in LONGOPTS {
                if lname.as_bytes().starts_with(name) {
                    cands.push(*lname);
                }
            }
            let chosen = if cands.len() == 1 {
                cands[0]
            } else if cands.iter().any(|l| l.as_bytes() == name) {
                *cands.iter().find(|l| l.as_bytes() == name).unwrap()
            } else if cands.is_empty() {
                let mut m = Vec::with_capacity(b.len() + 22);
                m.extend_from_slice(b"unrecognized option '");
                m.extend_from_slice(b);
                m.push(b'\'');
                gopt_err(&m);
            } else {
                let mut m = Vec::with_capacity(b.len() + 60);
                m.extend_from_slice(b"option '");
                m.extend_from_slice(b);
                m.extend_from_slice(b"' is ambiguous; possibilities:");
                for c in &cands {
                    m.extend_from_slice(b" '--");
                    m.extend_from_slice(c.as_bytes());
                    m.push(b'\'');
                }
                gopt_err(&m);
            };
            let (_, ch, req) = *LONGOPTS.iter().find(|(l, _, _)| *l == chosen).unwrap();
            let mut arg: Option<Vec<u8>> = None;
            if let Some(v) = attached {
                if !req {
                    let mut m = Vec::with_capacity(chosen.len() + 40);
                    m.extend_from_slice(b"option '--");
                    m.extend_from_slice(chosen.as_bytes());
                    m.extend_from_slice(b"' doesn't allow an argument");
                    gopt_err(&m);
                }
                arg = Some(v.to_vec());
            } else if req {
                i += 1;
                if i >= args.len() {
                    let mut m = Vec::with_capacity(chosen.len() + 30);
                    m.extend_from_slice(b"option '--");
                    m.extend_from_slice(chosen.as_bytes());
                    m.extend_from_slice(b"' requires an argument");
                    gopt_err(&m);
                }
                arg = Some(args[i].clone());
            }
            excl_check(excl_seen, ch);
            apply(p, ch, arg);
            i += 1;
            continue;
        }
        // short cluster — getopt string "bdehvVz:"
        let mut j = 1usize;
        while j < b.len() {
            let c = b[j];
            let (ch, req) = match c {
                b'z' => (c, true),
                b'b' | b'd' | b'e' | b'h' | b'v' | b'V' => (c, false),
                _ => {
                    let mut bytes = argv0_raw().to_vec();
                    bytes.extend_from_slice(b": invalid option -- '");
                    bytes.push(c);
                    bytes.extend_from_slice(b"'\n");
                    cm::stderr_write_bytes(&bytes);
                    let mut t = Vec::new();
                    t.extend_from_slice(b"Try '");
                    t.extend_from_slice(prog());
                    t.extend_from_slice(b" --help' for more information.\n");
                    cm::stderr_write_bytes(&t);
                    exit(1);
                }
            };
            let arg: Option<Vec<u8>> = if req {
                if j + 1 < b.len() {
                    Some(b[j + 1..].to_vec())
                } else {
                    i += 1;
                    if i >= args.len() {
                        let mut m = Vec::with_capacity(40);
                        m.extend_from_slice(b"option requires an argument -- '");
                        m.push(c);
                        m.push(b'\'');
                        gopt_err(&m);
                    }
                    Some(args[i].clone())
                }
            } else {
                None
            };
            excl_check(excl_seen, ch);
            apply(p, ch, arg);
            if req {
                j = b.len();
            }
            j += 1;
        }
        i += 1;
    }
}

fn apply(p: &mut Parsed, ch: u8, arg: Option<Vec<u8>>) {
    match ch {
        b'd' => p.cmd = 1,
        b'e' => p.cmd = 0,
        b'b' => p.use_blocks = true,
        b'v' => p.verbose = true,
        b'z' => p.zone = arg,
        b'h' => usage(),
        b'V' => version(),
        _ => unreachable!(),
    }
}

fn basename(a0: &[u8]) -> Vec<u8> {
    match a0.iter().rposition(|&c| c == b'/') {
        Some(i) => a0[i + 1..].to_vec(),
        None => a0.to_vec(),
    }
}

fn main() {
    let raw0: Vec<u8> = env::args_os()
        .next()
        .map(|s| s.as_bytes().to_vec())
        .unwrap_or_else(|| b"chmem".to_vec());
    let _ = ARGV0.set(raw0);
    let _ = PROG.set(basename(argv0_raw()));
    cm::set_prog(prog());
    cm::init();

    let mut desc = cm::read_info();

    let args: Vec<Vec<u8>> = env::args_os()
        .skip(1)
        .map(|a| a.as_bytes().to_vec())
        .collect();
    let mut p = Parsed {
        cmd: 2,
        use_blocks: false,
        verbose: false,
        zone: None,
        operands: 0,
        operand: None,
    };
    let mut excl_seen = 0u8;
    getopt(&args, &mut p, &mut excl_seen);

    // (argc == 1) || (argc != optind + 1) || (cmd == CMD_NONE)
    if args.is_empty() || p.operands != 1 || p.cmd == 2 {
        cm::warnx("bad usage");
        cm::tryhelp_exit(1);
    }

    desc.use_blocks = p.use_blocks;
    desc.verbose = p.verbose;
    cm::parse_parameter(&mut desc, p.operand.as_deref().unwrap_or(b""));

    // valid_zones sysfs attribute (kernel 3.18+)
    if cm::access_name("memory0/valid_zones") {
        desc.have_zones = true;
    } else if p.zone.is_some() {
        cm::warnx("zone ignored, no valid_zones sysfs attribute present");
    }

    let mut zone_id = -1i32;
    if let Some(z) = &p.zone {
        if desc.have_zones {
            zone_id = cm::zone_name_to_id(z);
            if zone_id == -1 {
                let mut m = b"unknown memory zone: ".to_vec();
                m.extend_from_slice(z);
                cm::warnx_b(&m);
                cm::tryhelp_exit(1);
            }
        }
    }

    let enable = p.cmd == 0;
    let rc = if desc.is_size {
        cm::chmem_size(&mut desc, enable, zone_id)
    } else {
        cm::chmem_range(&desc, enable, zone_id)
    };

    let code = if rc == 0 {
        0
    } else if rc < 0 {
        1
    } else {
        cm::CHMEM_EXIT_SOMEOK
    };
    cm::close_stdout_or_exit(code);
}
