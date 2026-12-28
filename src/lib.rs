// SPDX-License-Identifier: GPL-3.0-or-later
//! SigmaOS-chmem engine — faithful port of util-linux 2.41.3
//! `sys-utils/chmem.c` (460 lines) + lib/strutils.c + lib/strv.c semantics.
//!
//! `unsafe` is used for the libc calls — no safe-std equivalent exists.

#![warn(missing_docs)]

use std::ffi::CStr;
use std::sync::OnceLock;

static PROG: OnceLock<Vec<u8>> = OnceLock::new();

/// Set the program name used in diagnostics (raw argv bytes).
pub fn set_prog(name: &[u8]) {
    let _ = PROG.set(name.to_vec());
}

fn prog() -> &'static [u8] {
    PROG.get().map(Vec::as_slice).unwrap_or(b"chmem")
}

/// Write bytes to the real glibc `stdout` FILE.
pub fn stdout_write_bytes(b: &[u8]) {
    if b.is_empty() {
        return;
    }
    // SAFETY: stdout is a valid FILE*; fwrite on a plain buffer.
    unsafe {
        libc::fwrite(b.as_ptr() as *const libc::c_void, 1, b.len(), stdout);
    }
}

/// Write a string to stdout.
pub fn stdout_write(s: &str) {
    stdout_write_bytes(s.as_bytes());
}

extern "C" {
    /// The real glibc `stdout` global.
    static stdout: *mut libc::FILE;
}

/// Write bytes to stderr without panicking.
pub fn stderr_write_bytes(s: &[u8]) {
    use std::io::Write;
    let mut e = std::io::stderr().lock();
    let _ = e.write_all(s);
    let _ = e.flush();
}

/// Write a string to stderr without panicking.
pub fn stderr_write(s: &str) {
    stderr_write_bytes(s.as_bytes());
}

/// `warnx`: `<prog>: <msg>`.
pub fn warnx(msg: &str) {
    warnx_b(msg.as_bytes());
}

/// `warnx` on raw bytes — C `%s` writes bytes verbatim.
pub fn warnx_b(msg: &[u8]) {
    let mut b = Vec::with_capacity(prog().len() + msg.len() + 3);
    b.extend_from_slice(prog());
    b.extend_from_slice(b": ");
    b.extend_from_slice(msg);
    b.push(b'\n');
    stderr_write_bytes(&b);
}

/// `warn`: `<prog>: <msg>: <strerror(errno)>` with the given errno.
pub fn warn_errno(msg: &str, errno: i32) {
    warn_errno_b(msg.as_bytes(), errno);
}

/// `warn` on raw bytes.
pub fn warn_errno_b(msg: &[u8], errno: i32) {
    let mut b = Vec::with_capacity(prog().len() + msg.len() + 40);
    b.extend_from_slice(prog());
    b.extend_from_slice(b": ");
    b.extend_from_slice(msg);
    b.extend_from_slice(b": ");
    b.extend_from_slice(&errno_str_b(errno));
    b.push(b'\n');
    stderr_write_bytes(&b);
}

/// `warn` reading the current errno — call immediately after the
/// failing libc call, before any formatting can clobber it.
pub fn warn_now(msg: &str) {
    warn_now_b(msg.as_bytes());
}

/// `warn_now` on raw bytes.
pub fn warn_now_b(msg: &[u8]) {
    warn_errno_b(msg, errno_now());
}

/// `errx`: `<prog>: <msg>` then exit `code`.
pub fn errx(code: i32, msg: &str) -> ! {
    errx_b(code, msg.as_bytes())
}

/// `errx` on raw bytes.
pub fn errx_b(code: i32, msg: &[u8]) -> ! {
    let mut b = Vec::with_capacity(prog().len() + msg.len() + 3);
    b.extend_from_slice(prog());
    b.extend_from_slice(b": ");
    b.extend_from_slice(msg);
    b.push(b'\n');
    stderr_write_bytes(&b);
    std::process::exit(code);
}

/// `err`: `<prog>: <msg>: <strerror(errno)>` then exit `code`.
pub fn err_errno(code: i32, msg: &str, errno: i32) -> ! {
    err_errno_b(code, msg.as_bytes(), errno)
}

/// `err` on raw bytes.
pub fn err_errno_b(code: i32, msg: &[u8], errno: i32) -> ! {
    let mut b = Vec::with_capacity(prog().len() + msg.len() + 40);
    b.extend_from_slice(prog());
    b.extend_from_slice(b": ");
    b.extend_from_slice(msg);
    b.extend_from_slice(b": ");
    b.extend_from_slice(&errno_str_b(errno));
    b.push(b'\n');
    stderr_write_bytes(&b);
    std::process::exit(code);
}

/// Bare `Try 'prog --help' ...` line then exit `code`.
pub fn tryhelp_exit(code: i32) -> ! {
    let mut b = Vec::new();
    b.extend_from_slice(b"Try '");
    b.extend_from_slice(prog());
    b.extend_from_slice(b" --help' for more information.\n");
    stderr_write_bytes(&b);
    std::process::exit(code);
}

/// `errtryhelp`: diagnostic + Try-line then exit `code`.
pub fn errtryhelp(code: i32, msg: &str) -> ! {
    warnx(msg);
    tryhelp_exit(code);
}

/// `strerror(3)` text.
pub fn errno_str(e: i32) -> String {
    String::from_utf8_lossy(&errno_str_b(e)).into_owned()
}

/// `strerror(3)` raw bytes.
pub fn errno_str_b(e: i32) -> Vec<u8> {
    // SAFETY: strerror returns a pointer to a static/thread-local
    // buffer; contents are copied out immediately.
    unsafe {
        let p = libc::strerror(e);
        if p.is_null() {
            Vec::new()
        } else {
            CStr::from_ptr(p).to_bytes().to_vec()
        }
    }
}

fn errno_now() -> i32 {
    // SAFETY: thread-local errno.
    unsafe { *libc::__errno_location() }
}

/// Flush stdout; `Err(errno)` on pending write error (`close_stdout`).
pub fn flush_stdout() -> Result<(), i32> {
    // SAFETY: stdout is a valid FILE* for the process lifetime.
    // C's flush_standard_stream zeroes errno first: a pre-set ferror
    // flag returns EOF with errno == 0 → bare "write error".
    unsafe {
        *libc::__errno_location() = 0;
        if libc::ferror(stdout) != 0 {
            return Err(0);
        }
        libc::fflush(stdout);
        if libc::ferror(stdout) != 0 {
            return Err(errno_now());
        }
    }
    Ok(())
}

/// `close_stdout_atexit` behaviour.
pub fn close_stdout_or_exit(code: i32) -> ! {
    if let Err(e) = flush_stdout() {
        if e == 0 {
            let mut b = Vec::new();
            b.extend_from_slice(prog());
            b.extend_from_slice(b": write error\n");
            stderr_write_bytes(&b);
        } else {
            let mut m = Vec::new();
            m.extend_from_slice(b"write error");
            err_errno_b(1, &m, e);
        }
        // C: _exit(CLOSE_EXIT_CODE) — write error always exits 1.
        std::process::exit(1);
    }
    std::process::exit(code);
}

/// Apply the locale from the environment.
pub fn init() {
    // SAFETY: setlocale is a plain libc call.
    unsafe {
        libc::setlocale(libc::LC_ALL, c"".as_ptr());
    }
}

/// C `isspace(3)` for ASCII bytes.
pub fn is_space_c(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r')
}

// ul_parse_size port (for -l/-o/-p) — errno-reporting variant
// ------------------------------------------------------------------

const EINVAL: i32 = libc::EINVAL;
const ERANGE: i32 = libc::ERANGE;

fn digit_val(c: u8) -> Option<u32> {
    match c {
        b'0'..=b'9' => Some((c - b'0') as u32),
        b'a'..=b'f' => Some((c - b'a' + 10) as u32),
        b'A'..=b'F' => Some((c - b'A' + 10) as u32),
        _ => None,
    }
}

fn strtoumax_base0(s: &[u8], start: usize) -> Result<(u64, usize), i32> {
    let mut i = start;
    while i < s.len() && is_space_c(s[i]) {
        i += 1;
    }
    let mut neg = false;
    if i < s.len() && (s[i] == b'+' || s[i] == b'-') {
        neg = s[i] == b'-';
        i += 1;
    }
    let (base, mut j): (u32, usize) = if i + 1 < s.len() && s[i] == b'0' {
        if matches!(s[i + 1], b'x' | b'X') {
            let mut k = i + 2;
            let mut any = false;
            while k < s.len() && digit_val(s[k]).is_some() {
                any = true;
                k += 1;
            }
            if any {
                (16, i + 2)
            } else {
                (8, i)
            }
        } else {
            (8, i)
        }
    } else {
        (10, i)
    };
    let _ = base;
    let mut val: u64 = 0;
    let mut any = false;
    let mut overflow = false;
    while j < s.len() {
        let d = match digit_val(s[j]) {
            Some(d) if d < base => d,
            _ => break,
        };
        any = true;
        match val
            .checked_mul(base as u64)
            .and_then(|v| v.checked_add(d as u64))
        {
            Some(v) => val = v,
            None => overflow = true,
        }
        j += 1;
    }
    if !any {
        return Ok((0, start));
    }
    if overflow {
        return Err(ERANGE);
    }
    if neg {
        val = val.wrapping_neg();
    }
    Ok((val, j))
}

fn do_scale_by_power(x: &mut u64, base: u64, power: u32) -> Result<(), i32> {
    for _ in 0..power {
        if u64::MAX / base < *x {
            return Err(ERANGE);
        }
        *x *= base;
    }
    Ok(())
}

/// `ul_parse_size` — returns Ok(value) or Err(errno).
pub fn parse_size(s: &[u8]) -> Result<u64, i32> {
    let b = s;
    let mut i = 0usize;
    while i < b.len() && is_space_c(b[i]) {
        i += 1;
    }
    if i < b.len() && b[i] == b'-' {
        return Err(EINVAL);
    }
    let s_bytes = b;
    let (mut x, mut p) = strtoumax_base0(s_bytes, 0)?;
    if p == 0 {
        return Err(EINVAL);
    }
    if p >= s_bytes.len() {
        return Ok(x);
    }

    let suf = b"KMGTPEZY";
    let suf2 = b"kmgtpezy";
    let mut frac: u64 = 0;
    let mut frac_zeros = 0usize;
    let mut base: u64 = 1024;
    let mut rc: i32 = 0;

    loop {
        let p1 = s_bytes.get(p + 1).copied();
        let p2 = s_bytes.get(p + 2).copied();
        let p3 = s_bytes.get(p + 3).copied();
        if p1 == Some(b'i') && matches!(p2, Some(b'B') | Some(b'b')) && p3.is_none() {
            base = 1024;
        } else if matches!(p1, Some(b'B') | Some(b'b')) && p2.is_none() {
            base = 1000;
        } else if p1.is_some() {
            if frac == 0 && s_bytes[p] == b'.' {
                let mut f = p + 1;
                while f < s_bytes.len() && s_bytes[f] == b'0' {
                    frac_zeros += 1;
                    f += 1;
                }
                if f < s_bytes.len() && s_bytes[f].is_ascii_digit() {
                    let (fv, fe) = strtoumax_base0(s_bytes, f)?;
                    frac = fv;
                    f = fe;
                    p = f;
                } else {
                    p = f;
                }
                if frac != 0 && (p >= s_bytes.len()) {
                    return Err(EINVAL);
                }
                continue;
            }
            return Err(EINVAL);
        }
        let c = s_bytes[p];
        let pwr = suf
            .iter()
            .position(|&k| k == c)
            .or_else(|| suf2.iter().position(|&k| k == c));
        match pwr {
            Some(pos) => {
                let pwr = pos as u32 + 1;
                if let Err(e) = do_scale_by_power(&mut x, base, pwr) {
                    rc = e;
                }
                if frac != 0 && pwr != 0 {
                    let mut frac_base: u64 = 1;
                    let _ = do_scale_by_power(&mut frac_base, base, pwr);
                    let mut frac_div: u64 = 10;
                    let mut frac_poz: u64 = 1;
                    while frac_div < frac {
                        if frac_div <= u64::MAX / 10 {
                            frac_div *= 10;
                        } else {
                            frac /= 10;
                        }
                    }
                    for _ in 0..frac_zeros {
                        if frac_div <= u64::MAX / 10 {
                            frac_div *= 10;
                        } else {
                            frac /= 10;
                        }
                    }
                    loop {
                        let seg = frac % 10;
                        let seg_div = frac_div / frac_poz;
                        frac /= 10;
                        frac_poz = frac_poz.wrapping_mul(10);
                        if seg != 0 && seg_div / seg != 0 {
                            x = x.wrapping_add(frac_base / (seg_div / seg));
                        }
                        if frac == 0 {
                            break;
                        }
                    }
                }
                if rc != 0 {
                    return Err(rc);
                }
                return Ok(x);
            }
            None => return Err(EINVAL),
        }
    }
}

// ------------------------------------------------------------------
/// `err(1, "%s: '%s'", msg, str)` when errno set, else `errx` —
/// the strtosize_or_err contract.
pub fn strtosize_or_err(s: &[u8], msg: &[u8]) -> u64 {
    match parse_size(s) {
        Ok(v) => v,
        Err(e) => {
            let mut m = Vec::with_capacity(msg.len() + s.len() + 4);
            m.extend_from_slice(msg);
            m.extend_from_slice(b": '");
            m.extend_from_slice(s);
            m.push(b'\'');
            if e != 0 {
                err_errno_b(1, &m, e);
            } else {
                errx_b(1, &m);
            }
        }
    }
}

// ------------------------------------------------------------------
// lib/strutils.c — strict numeric + human-size helpers
// ------------------------------------------------------------------

/// `ul_strtou64(str, &num, base)` — strtoimax negativity pre-check then
/// strtoumax; EINVAL on empty/junk, ERANGE on overflow/negative.
fn ul_strtou64(s: &[u8], base: i32) -> Result<u64, i32> {
    if s.is_empty() {
        return Err(libc::EINVAL);
    }
    let c = match std::ffi::CString::new(s) {
        Ok(c) => c,
        Err(_) => return Err(libc::EINVAL),
    };
    let mut end: *mut libc::c_char = std::ptr::null_mut();
    let tmp = unsafe {
        *libc::__errno_location() = 0;
        strtoimax(c.as_ptr(), &mut end, base)
    };
    if tmp < 0 {
        return Err(libc::ERANGE);
    }
    // C: `errno = 0;` again before strtoumax — strtoimax's ERANGE must not leak.
    let mut end2: *mut libc::c_char = std::ptr::null_mut();
    let num = unsafe {
        *libc::__errno_location() = 0;
        strtoumax(c.as_ptr(), &mut end2, base)
    };
    let e = errno_now();
    if e != 0 {
        return Err(e);
    }
    let consumed = end2 as usize - c.as_ptr() as usize;
    if consumed == 0 || consumed != s.len() {
        return Err(libc::EINVAL);
    }
    Ok(num)
}

/// `str2unum_or_err(str, base, errmesg, up=0)` — err() on ERANGE else errx().
pub fn str2unum_or_err(s: &[u8], base: i32, msg: &[u8]) -> u64 {
    match ul_strtou64(s, base) {
        Ok(v) => v,
        Err(e) => {
            let mut m = Vec::with_capacity(msg.len() + s.len() + 4);
            m.extend_from_slice(msg);
            m.extend_from_slice(b": '");
            m.extend_from_slice(s);
            m.push(b'\'');
            if e == libc::ERANGE {
                err_errno_b(1, &m, e);
            } else {
                errx_b(1, &m);
            }
        }
    }
}

/// `strtou64_or_err` = str2unum_or_err base 10.
pub fn strtou64_or_err(s: &[u8], msg: &[u8]) -> u64 {
    str2unum_or_err(s, 10, msg)
}

/// `strtox64_or_err` = str2unum_or_err base 16.
pub fn strtox64_or_err(s: &[u8], msg: &[u8]) -> u64 {
    str2unum_or_err(s, 16, msg)
}

/// `get_exp(n)` — largest 10-step shift <= n, minus 10.
fn get_exp(n: u64) -> u32 {
    let mut shft = 10u32;
    while shft <= 60 && n >= (1u64 << shft) {
        shft += 10;
    }
    shft - 10
}

/// `size_to_human_string(SIZE_SUFFIX_1LETTER, bytes)` — options=0:
/// single-letter suffix, one rounded decimal digit, no space.
pub fn size_to_human_1letter(bytes: u64) -> String {
    const LETTERS: &[u8] = b"BKMGTPE";
    let exp = get_exp(bytes);
    let c = LETTERS[(if exp != 0 { exp / 10 } else { 0 }) as usize] as char;
    let mut dec = if exp != 0 {
        bytes / (1u64 << exp)
    } else {
        bytes
    };
    let frac = if exp != 0 { bytes % (1u64 << exp) } else { 0 };
    let suffix = c.to_string();
    let mut fracv = 0u64;
    if frac != 0 {
        let mut f = frac;
        if f >= u64::MAX / 1000 {
            f = (f / 1024) * 1000 / (1u64 << (exp - 10));
        } else {
            f = (f * 1000) / (1u64 << exp);
        }
        // no SIZE_DECIMAL_2DIGITS → ((f + 50) / 100) * 10
        f = ((f + 50) / 100) * 10;
        if f == 100 {
            dec += 1;
        } else {
            fracv = f;
        }
    }
    if fracv != 0 {
        // fracv ∈ {10..90} → "%02" then strip one trailing '0' → one digit
        format!("{dec}.{}{suffix}", fracv / 10)
    } else {
        format!("{dec}{suffix}")
    }
}

// ------------------------------------------------------------------
// lib/path.c sysfs helpers (same semantics as the chcpu port)
// ------------------------------------------------------------------

/// `_PATH_SYS_MEMORY`
pub const SYS_MEMORY: &str = "/sys/devices/system/memory";

fn c_path(file: &str) -> std::ffi::CString {
    std::ffi::CString::new(format!("{SYS_MEMORY}/{file}")).unwrap()
}

/// `ul_path_access(pc, F_OK, path)`.
pub fn access_name(name: &str) -> bool {
    let p = c_path(name);
    unsafe { libc::access(p.as_ptr(), libc::F_OK) == 0 }
}

/// `ul_path_read` + `ul_path_read_buffer`: read_all up to `bufsz - 1`,
/// strip one trailing '\n', NUL-terminate. Ok(bytes) or Err(errno).
pub fn read_buffer(file: &str, bufsz: usize) -> Result<Vec<u8>, i32> {
    read_buffer_raw(file, bufsz).map(|(_, d)| d)
}

/// Same as `read_buffer` but also returns the pre-strip byte count
/// (C's `ul_path_read` rc).
pub fn read_buffer_raw(file: &str, bufsz: usize) -> Result<(usize, Vec<u8>), i32> {
    let p = c_path(file);
    let fd = unsafe { libc::open(p.as_ptr(), libc::O_RDONLY | libc::O_CLOEXEC) };
    if fd < 0 {
        return Err(errno_now());
    }
    let mut buf = vec![0u8; bufsz];
    let mut total = 0usize;
    let len = bufsz.saturating_sub(1);
    while total < len {
        let r = unsafe {
            libc::read(
                fd,
                buf.as_mut_ptr().add(total) as *mut libc::c_void,
                len - total,
            )
        };
        if r < 0 {
            let e = errno_now();
            unsafe { libc::close(fd) };
            return Err(e);
        }
        if r == 0 {
            break;
        }
        total += r as usize;
    }
    unsafe { libc::close(fd) };
    let mut data = buf[..total].to_vec();
    if data.last() == Some(&b'\n') {
        data.pop();
    }
    Ok((total, data))
}

/// `ul_path_readf_buffer(pc, buf, bufsz, fmt, name)` for "%s/<leaf>".
/// Returns Ok((raw_byte_count, stripped_line)) or Err(errno);
/// the count mirrors C's `rc > 0` check (bytes read before strip).
pub fn read_leaf(name: &str, leaf: &str) -> Result<(i64, Vec<u8>), i32> {
    let (n, d) = read_buffer_raw(&format!("{name}/{leaf}"), 8192)?;
    Ok((n as i64, d))
}

/// `ul_path_writef_string(pc, str, "%s/state", name)`.
pub fn write_state(name: &str, s: &str) -> Result<(), i32> {
    let p = c_path(&format!("{name}/state"));
    let fd = unsafe { libc::open(p.as_ptr(), libc::O_WRONLY | libc::O_CLOEXEC) };
    if fd < 0 {
        return Err(errno_now());
    }
    let bytes = s.as_bytes();
    let mut off = 0usize;
    let mut failed = false;
    while off < bytes.len() {
        let w = unsafe {
            libc::write(
                fd,
                bytes.as_ptr().add(off) as *const libc::c_void,
                bytes.len() - off,
            )
        };
        if w < 0 {
            failed = true;
            break;
        }
        off += w as usize;
    }
    let e = errno_now();
    unsafe { libc::close(fd) };
    if failed {
        Err(e)
    } else {
        Ok(())
    }
}

// ------------------------------------------------------------------
// lib/strv.c + ctype helpers
// ------------------------------------------------------------------

/// `isdigit_string(s)` — non-empty? C: all chars isdigit (empty → true? check:
/// isdigit_string returns !*s || loop — actually returns 1 for empty too? We
/// only call it on name+6 which is non-empty for "memoryN"; port: every byte
/// is ascii digit and len>0 → for empty returns true per C loop semantics).
pub fn isdigit_string(s: &[u8]) -> bool {
    s.iter().all(|c| c.is_ascii_digit())
}

/// `ul_strv_split(param, "-")` — FOREACH_WORD_SEPARATOR: maximal runs of
/// non-separator bytes; empty words dropped.
pub fn strv_split(s: &[u8]) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < s.len() {
        if s[i] == b'-' {
            i += 1;
            continue;
        }
        let start = i;
        while i < s.len() && s[i] != b'-' {
            i += 1;
        }
        out.push(s[start..i].to_vec());
    }
    out
}

/// C `strcasecmp(3)` via libc.
pub fn strcasecmp_c(a: &[u8], b: &[u8]) -> i32 {
    let ca = std::ffi::CString::new(a).unwrap_or_default();
    let cb = std::ffi::CString::new(b).unwrap_or_default();
    unsafe { libc::strcasecmp(ca.as_ptr(), cb.as_ptr()) }
}

/// C `strncasecmp(3, n)` via libc.
pub fn strncasecmp_c(a: &[u8], b: &[u8], n: usize) -> i32 {
    let ca = std::ffi::CString::new(a).unwrap_or_default();
    let cb = std::ffi::CString::new(b).unwrap_or_default();
    unsafe { libc::strncasecmp(ca.as_ptr(), cb.as_ptr(), n) }
}

/// C `strncmp(a, b, 6)` where `a` is a &str literal and `b` is a
/// NUL-terminated buffer read from sysfs — stops at NUL like C.
pub fn strncmp6_c(a: &str, b: &[u8]) -> bool {
    let ca = std::ffi::CString::new(a).unwrap();
    let cb = match std::ffi::CString::new(b) {
        Ok(c) => c,
        Err(_) => return false,
    };
    unsafe { libc::strncmp(ca.as_ptr(), cb.as_ptr(), 6) == 0 }
}

/// GNU `strcasestr(haystack, needle)` via libc; needle must be NUL-free.
pub fn strcasestr_c(haystack: &[u8], needle: &[u8]) -> bool {
    let h = std::ffi::CString::new(haystack).unwrap_or_default();
    let n = std::ffi::CString::new(needle).unwrap_or_default();
    unsafe { !libc::strcasestr(h.as_ptr(), n.as_ptr()).is_null() }
}

/// `versionsort` ordering for memory block dirents — glibc `strverscmp`.
fn strverscmp_c(a: &[u8], b: &[u8]) -> i32 {
    let ca = std::ffi::CString::new(a).unwrap_or_default();
    let cb = std::ffi::CString::new(b).unwrap_or_default();
    unsafe { strverscmp(ca.as_ptr(), cb.as_ptr()) }
}

extern "C" {
    fn strverscmp(s1: *const libc::c_char, s2: *const libc::c_char) -> libc::c_int;
    fn strtoimax(
        nptr: *const libc::c_char,
        endptr: *mut *mut libc::c_char,
        base: libc::c_int,
    ) -> libc::c_longlong;
    fn strtoumax(
        nptr: *const libc::c_char,
        endptr: *mut *mut libc::c_char,
        base: libc::c_int,
    ) -> libc::c_ulonglong;
}

// ------------------------------------------------------------------
// chmem.c implementation
// ------------------------------------------------------------------

/// Exit status for partial success: `CHMEM_EXIT_SOMEOK`.
pub const CHMEM_EXIT_SOMEOK: i32 = 64;

/// `enum zone_id` order.
pub const ZONE_NAMES: [&str; 6] = ["DMA", "DMA32", "Normal", "Highmem", "Movable", "Device"];

/// `zone_name_to_id` — case-insensitive.
pub fn zone_name_to_id(name: &[u8]) -> i32 {
    for (i, zn) in ZONE_NAMES.iter().enumerate() {
        if strcasecmp_c(name, zn.as_bytes()) == 0 {
            return i as i32;
        }
    }
    -1
}

/// `idxtostr` — "Memory Block %u (0x%016x-0x%016x)".
pub fn idxtostr(index: u64, block_size: u64) -> String {
    let start = index.wrapping_mul(block_size);
    let end = start.wrapping_add(block_size).wrapping_sub(1);
    format!("Memory Block {index} (0x{start:016x}-0x{end:016x})")
}

/// `struct chmem_desc` — parsed operands + sysfs state.
pub struct ChmemDesc {
    /// memoryN directory names in versionsort order.
    pub dirs: Vec<String>,
    /// `block_size_bytes` from sysfs (hex).
    pub block_size: u64,
    /// First memory block index (or byte address / block_size).
    pub start: u64,
    /// Last memory block index (inclusive).
    pub end: u64,
    /// Number of blocks for size operands.
    pub size: u64,
    /// `-b/--blocks`.
    pub use_blocks: bool,
    /// Operand was a size, not a range.
    pub is_size: bool,
    /// `-v/--verbose`.
    pub verbose: bool,
    /// `memory0/valid_zones` exists.
    pub have_zones: bool,
}

/// `read_info` — scandir(_PATH_SYS_MEMORY, filter, versionsort) +
/// block_size_bytes (hex strtoumax, errno checked).
pub fn read_info() -> ChmemDesc {
    let mut dirs = Vec::new();
    let p = c_path("");
    // opendir + readdir equivalent via libc::scandir would need a
    // comparator over dirent; collect names then strverscmp-sort.
    let d = unsafe { libc::opendir(p.as_ptr()) };
    if d.is_null() {
        err_errno_b(1, b"Failed to read /sys/devices/system/memory", errno_now());
    }
    loop {
        let de = unsafe { libc::readdir(d) };
        if de.is_null() {
            break;
        }
        let name = unsafe { std::ffi::CStr::from_ptr((*de).d_name.as_ptr()) }
            .to_bytes()
            .to_vec();
        // filter: strncmp("memory",6)==0 && isdigit_string(+6)
        if name.len() > 6 && &name[..6] == b"memory" && isdigit_string(&name[6..]) {
            dirs.push(String::from_utf8_lossy(&name).into_owned());
        }
    }
    unsafe { libc::closedir(d) };
    dirs.sort_by(|a, b| strverscmp_c(a.as_bytes(), b.as_bytes()).cmp(&0));
    if dirs.is_empty() {
        err_errno_b(1, b"Failed to read /sys/devices/system/memory", errno_now());
    }
    let line = read_buffer("block_size_bytes", 128).unwrap_or_default();
    let c = std::ffi::CString::new(&line[..]).unwrap_or_default();
    let mut endp: *mut libc::c_char = std::ptr::null_mut();
    unsafe { *libc::__errno_location() = 0 };
    let bs = unsafe { strtoumax(c.as_ptr(), &mut endp, 16) };
    let e = errno_now();
    if e != 0 {
        err_errno_b(1, b"Failed to read /sys/devices/system/memory", e);
    }
    ChmemDesc {
        dirs,
        block_size: bs,
        start: 0,
        end: 0,
        size: 0,
        use_blocks: false,
        is_size: false,
        verbose: false,
        have_zones: false,
    }
}

/// onoff selection shared by size/range paths.
fn onoff_for(enable: bool, zone_id: i32) -> &'static str {
    if !enable {
        return "offline";
    }
    if zone_id >= 0 {
        if zone_id == 5 {
            "online_movable"
        } else {
            "online_kernel"
        }
    } else {
        "online"
    }
}

/// Per-block onoff refinement for enable without explicit zone:
/// "By default, use zone Movable for online, if valid".
fn onoff_for_block(enable: bool, zone_id: i32, valid_zones: &[u8], cur: &str) -> String {
    if !enable {
        return cur.to_string();
    }
    if zone_id >= 0 {
        return cur.to_string();
    }
    if strcasestr_c(valid_zones, ZONE_NAMES[5].as_bytes()) {
        "online_movable".to_string()
    } else {
        "online".to_string()
    }
}

/// `chmem_size(desc, enable, zone_id)`.
pub fn chmem_size(desc: &mut ChmemDesc, enable: bool, zone_id: i32) -> i32 {
    let mut size = desc.size;
    let onoff = onoff_for(enable, zone_id);
    // C iterates i = enable ? 0..ndirs : ndirs-1..0 while size != 0.
    let indices: Vec<usize> = if enable {
        (0..desc.dirs.len()).collect()
    } else {
        (0..desc.dirs.len()).rev().collect()
    };
    // C's single `line` buffer persists across iterations.
    let mut line: Vec<u8> = Vec::new();

    for i in indices {
        if size == 0 {
            break;
        }
        let name = desc.dirs[i].clone();
        let index = name_index(&name);
        // ul_path_readf_buffer(...) > 0 && strncmp(onoff, line, 6) == 0
        let mut state_rc: i64 = -1;
        if let Ok((rc, d)) = read_leaf(&name, "state") {
            line = d;
            state_rc = rc;
        }
        if state_rc > 0 && strncmp6_c(onoff, &line) {
            continue;
        }
        let mut onoff_s = onoff.to_string();
        if desc.have_zones {
            if let Ok((_, d)) = read_leaf(&name, "valid_zones") {
                line = d;
            }
            let vz = &line;
            if zone_id >= 0 {
                let zn = ZONE_NAMES[zone_id as usize].as_bytes();
                if enable && !strcasestr_c(vz, zn) {
                    continue;
                }
                if !enable && !zone_prefix_match(vz, zn) {
                    continue;
                }
            } else if enable {
                onoff_s = onoff_for_block(true, zone_id, vz, &onoff_s);
            }
        }
        let str_desc = idxtostr(index, desc.block_size);
        let rc = write_state(&name, &onoff_s);
        if rc.is_err() && desc.verbose {
            out_line(if enable {
                format!("{str_desc} enable failed")
            } else {
                format!("{str_desc} disable failed")
            });
        } else if rc.is_ok() && desc.verbose {
            out_line(if enable {
                format!("{str_desc} enabled")
            } else {
                format!("{str_desc} disabled")
            });
        }
        if rc.is_ok() {
            size -= 1;
        }
    }
    if size != 0 {
        let bytes = (desc.size - size) * desc.block_size;
        let sizestr = size_to_human_1letter(bytes);
        if enable {
            warnx(&format!("Could only enable {sizestr} of memory"));
        } else {
            warnx(&format!("Could only disable {sizestr} of memory"));
        }
    }
    if size == 0 {
        0
    } else if size == desc.size {
        -1
    } else {
        1
    }
}

fn zone_prefix_match(line: &[u8], zn: &[u8]) -> bool {
    let n = zn.len();
    line.len() >= n && strncasecmp_c(&line[..n], zn, n) == 0
}

/// index from "memory<N>" d_name + 6, strtou64 base 10 or_err.
fn name_index(name: &str) -> u64 {
    let b = name.as_bytes();
    strtou64_or_err(&b[6.min(b.len())..], b"Failed to parse index")
}

/// `chmem_range(desc, enable, zone_id)`.
pub fn chmem_range(desc: &ChmemDesc, enable: bool, zone_id: i32) -> i32 {
    let mut todo = desc.end.wrapping_sub(desc.start).wrapping_add(1);
    let total = todo;
    let onoff = onoff_for(enable, zone_id);
    let mut line: Vec<u8> = Vec::new();

    for name in &desc.dirs {
        let index = name_index(name);
        if index < desc.start {
            continue;
        }
        if index > desc.end {
            break;
        }
        let str_desc = idxtostr(index, desc.block_size);
        let mut state_rc: i64 = -1;
        if let Ok((rc, d)) = read_leaf(name, "state") {
            line = d;
            state_rc = rc;
        }
        if state_rc > 0 && strncmp6_c(onoff, &line) {
            if desc.verbose && enable {
                out_line(format!("{str_desc} already enabled"));
            } else if desc.verbose && !enable {
                out_line(format!("{str_desc} already disabled"));
            }
            todo -= 1;
            continue;
        }
        let mut onoff_s = onoff.to_string();
        if desc.have_zones {
            if let Ok((_, d)) = read_leaf(name, "valid_zones") {
                line = d;
            }
            let vz = &line;
            if zone_id >= 0 {
                let zn = ZONE_NAMES[zone_id as usize].as_bytes();
                if enable && !strcasestr_c(vz, zn) {
                    warnx(&format!("{str_desc} enable failed: Zone mismatch"));
                    continue;
                }
                if !enable && !zone_prefix_match(vz, zn) {
                    warnx(&format!("{str_desc} disable failed: Zone mismatch"));
                    continue;
                }
            } else if enable {
                onoff_s = onoff_for_block(true, zone_id, vz, &onoff_s);
            }
        }
        let rc = write_state(name, &onoff_s);
        if let Err(e) = rc {
            if enable {
                warn_errno(&format!("{str_desc} enable failed"), e);
            } else {
                warn_errno(&format!("{str_desc} disable failed"), e);
            }
        } else if desc.verbose {
            if enable {
                out_line(format!("{str_desc} enabled"));
            } else {
                out_line(format!("{str_desc} disabled"));
            }
        }
        if rc.is_ok() {
            todo -= 1;
        }
    }
    if todo == 0 {
        0
    } else if todo == total {
        -1
    } else {
        1
    }
}

/// `parse_single_param`.
pub fn parse_single_param(desc: &mut ChmemDesc, s: &[u8]) {
    if desc.use_blocks {
        desc.start = strtou64_or_err(s, b"Failed to parse block number");
        desc.end = desc.start;
        return;
    }
    desc.is_size = true;
    desc.size = strtosize_or_err(s, b"Failed to parse size");
    if s.last().is_some_and(|c| c.is_ascii_digit()) {
        desc.size = desc.size.wrapping_mul(1024 * 1024);
    }
    if desc.size % desc.block_size != 0 {
        errx_b(
            1,
            &format_args_b(&[
                b"Size must be aligned to memory block size (".as_slice(),
                size_to_human_1letter(desc.block_size).as_bytes(),
                b")".as_slice(),
            ]),
        );
    }
    desc.size /= desc.block_size;
}

/// `parse_range_param`.
pub fn parse_range_param(desc: &mut ChmemDesc, start: &[u8], end: &[u8]) {
    if desc.use_blocks {
        desc.start = strtou64_or_err(start, b"Failed to parse start");
        desc.end = strtou64_or_err(end, b"Failed to parse end");
        return;
    }
    if start.len() < 2 || start[1] != b'x' {
        let mut m = b"Invalid start address format: ".to_vec();
        m.extend_from_slice(start);
        errx_b(1, &m);
    }
    if end.len() < 2 || end[1] != b'x' {
        let mut m = b"Invalid end address format: ".to_vec();
        m.extend_from_slice(end);
        errx_b(1, &m);
    }
    desc.start = strtox64_or_err(start, b"Failed to parse start address");
    desc.end = strtox64_or_err(end, b"Failed to parse end address");
    if desc.start % desc.block_size != 0 || desc.end.wrapping_add(1) % desc.block_size != 0 {
        let mut m =
            b"Start address and (end address + 1) must be aligned to memory block size (".to_vec();
        m.extend_from_slice(size_to_human_1letter(desc.block_size).as_bytes());
        m.push(b')');
        errx_b(1, &m);
    }
    desc.start /= desc.block_size;
    desc.end /= desc.block_size;
}

/// `parse_parameter` — ul_strv_split(param, "-").
pub fn parse_parameter(desc: &mut ChmemDesc, param: &[u8]) {
    let split = strv_split(param);
    if split.len() > 2 {
        let mut m = b"Invalid parameter: ".to_vec();
        m.extend_from_slice(param);
        errx_b(1, &m);
    }
    if split.len() == 1 {
        parse_single_param(desc, &split[0]);
    } else {
        // C passes split[0]/split[1] which are NULL for len==0 → strlen(NULL)
        // segfaults. Replicate with a real NULL strlen.
        if split.is_empty() {
            segfault_null_strlen();
        }
        parse_range_param(
            desc,
            &split[0],
            split.get(1).map(Vec::as_slice).unwrap_or(b""),
        );
    }
    if desc.start > desc.end {
        let mut m = b"Invalid range: ".to_vec();
        m.extend_from_slice(param);
        errx_b(1, &m);
    }
}

/// C `strlen(NULL)` — reproduces the upstream NULL-deref crash for
/// empty `ul_strv_split` results (chmem -e "").
pub fn segfault_null_strlen() -> ! {
    unsafe {
        libc::strlen(std::ptr::null());
    }
    unreachable!()
}

/// Join byte slices for errx messages.
pub fn format_args_b(parts: &[&[u8]]) -> Vec<u8> {
    let mut v = Vec::new();
    for p in parts {
        v.extend_from_slice(p);
    }
    v
}

/// Buffered stdout line — C `fprintf(stdout)` via stdio.
fn out_line(msg: String) {
    let mut b = msg.into_bytes();
    b.push(b'\n');
    stdout_write_bytes(&b);
}
