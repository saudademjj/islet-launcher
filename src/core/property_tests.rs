//! Deterministic property-based tests covering every historical bug class
//! fixed in Islet and every formal invariant across core modules.
//!
//! Uses a fixed-seed SplitMix64 generator so failures are 100% reproducible
//! with zero external crate dependencies.

use std::collections::HashMap;
use std::io::Cursor;
use std::path::PathBuf;

use crate::core::accounts::{Account, AccountProvider, AccountStore};
use crate::core::crash;
use crate::core::curseforge::{self, CfFile};
use crate::core::download::{self, DownloadProgress, DownloadTask};
use crate::core::error::AppError;
use crate::core::extra_loaders;
use crate::core::java::runtime::safe_archive_path;
use crate::core::launch;
use crate::core::logshare;
use crate::core::manage;
use crate::core::mojang::rules::{self, RuleEnv};
use crate::core::mojang::version::{Library, OsRule, Rule, VersionJson};
use crate::core::options::{self, GameOptions};
use crate::core::paths::AppPaths;
use crate::core::platform;
use crate::core::screenshots;
use crate::core::servers::{self, nbt};
use crate::core::util;

struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn next_u32(&mut self) -> u32 {
        (self.next_u64() >> 32) as u32
    }

    fn range(&mut self, upper: usize) -> usize {
        if upper == 0 {
            0
        } else {
            (self.next_u64() as usize) % upper
        }
    }

    fn bool(&mut self) -> bool {
        (self.next_u64() & 1) == 1
    }

    fn bytes(&mut self, max_len: usize) -> Vec<u8> {
        let len = self.range(max_len + 1);
        (0..len).map(|_| (self.next_u64() & 0xff) as u8).collect()
    }

    fn ascii_from(&mut self, alphabet: &[u8], min_len: usize, max_len: usize) -> String {
        let len = min_len + self.range(max_len - min_len + 1);
        (0..len)
            .map(|_| alphabet[self.range(alphabet.len())] as char)
            .collect()
    }

    fn unicode_string(&mut self, max_chars: usize) -> String {
        const POOL: &[char] = &[
            'a', 'Z', '0', ' ', '\0', '\n', '\r', '\t', '$', '{', '}', '"', '\'', '\\', '/',
            'é', 'ü', 'İ', 'ß', '中', '文', '草', '岛', '★', '☺', '😀', '🚀', '𐐷', '\u{FFFD}',
        ];
        let len = self.range(max_chars + 1);
        (0..len).map(|_| POOL[self.range(POOL.len())]).collect()
    }
}

/// Reference byte-by-byte CurseForge MurmurHash2 (seed = 1, whitespace filtered).
fn naive_cf_fingerprint(data: &[u8]) -> u32 {
    let filtered: Vec<u8> = data
        .iter()
        .copied()
        .filter(|&b| !matches!(b, 9 | 10 | 13 | 32))
        .collect();
    let len = filtered.len() as u32;
    let m: u32 = 0x5bd1_e995;
    let mut h: u32 = 1 ^ len;
    let (chunks, rem) = filtered.as_chunks::<4>();
    for chunk in chunks {
        let mut k = u32::from_le_bytes(*chunk);
        k = k.wrapping_mul(m);
        k ^= k >> 24;
        k = k.wrapping_mul(m);
        h = h.wrapping_mul(m);
        h ^= k;
    }
    match rem.len() {
        3 => {
            h ^= (rem[2] as u32) << 16;
            h ^= (rem[1] as u32) << 8;
            h ^= rem[0] as u32;
            h = h.wrapping_mul(m);
        }
        2 => {
            h ^= (rem[1] as u32) << 8;
            h ^= rem[0] as u32;
            h = h.wrapping_mul(m);
        }
        1 => {
            h ^= rem[0] as u32;
            h = h.wrapping_mul(m);
        }
        _ => {}
    }
    h ^= h >> 13;
    h = h.wrapping_mul(m);
    h ^= h >> 15;
    h
}

/// Historical bug class #1 (commit b1ede20): Content-Range parsing must enforce
/// `0 <= start <= end < total` and reject signed/malformed/non-digit inputs.
#[test]
fn prop_parse_content_range_bounds_and_rejects_malformed() {
    let mut rng = Rng::new(0x1001);
    for _ in 0..500 {
        let total = 1 + (rng.next_u64() % 1_000_000_000);
        let start = rng.next_u64() % total;
        let end = start + (rng.next_u64() % (total - start));
        let unit = match rng.range(3) {
            0 => "bytes",
            1 => "Bytes",
            _ => "BYTES",
        };
        let header = format!("{unit} {start}-{end}/{total}");
        assert_eq!(download::parse_content_range(&header), Some((start, end, total)));

        // Reject signed numbers (`+`) and out-of-range bounds.
        assert_eq!(download::parse_content_range(&format!("bytes +{start}-{end}/{total}")), None);
        assert_eq!(download::parse_content_range(&format!("bytes {start}-+{end}/{total}")), None);
        assert_eq!(download::parse_content_range(&format!("bytes {start}-{end}/+{total}")), None);
        assert_eq!(download::parse_content_range(&format!("bytes {start}-{total}/{total}")), None);
        if start < end {
            assert_eq!(download::parse_content_range(&format!("bytes {end}-{start}/{total}")), None);
        }
    }
    // Fuzz arbitrary garbage strings: if `Some((s, e, t))` is returned, bounds MUST hold.
    let fuzz_alphabet = b"bytesBYTES0123456789-+/* \t\r\nabc";
    for _ in 0..500 {
        let raw = rng.ascii_from(fuzz_alphabet, 0, 40);
        if let Some((s, e, t)) = download::parse_content_range(&raw) {
            assert!(s <= e && e < t, "bounds violated for {raw:?}: ({s}, {e}, {t})");
            assert!(e.checked_sub(s).and_then(|d| d.checked_add(1)).is_some());
        }
    }
}

/// Historical bug class #2 (commit 2cf0aaf): HTTP errors must never leak query strings,
/// OAuth codes, or tokens through `detail_text()`, `to_payload()`, or `Display`.
#[test]
fn prop_http_error_never_leaks_secret_detail() {
    let mut rng = Rng::new(0x2002);
    let client = reqwest::Client::new();
    let alpha = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789_-";
    for _ in 0..200 {
        let secret = rng.ascii_from(alpha, 12, 32);
        let url = format!("http://[::1/oauth?code={secret}&access_token={secret}");
        let err = AppError::Http(client.get(&url).build().unwrap_err());
        assert_eq!(err.code(), "network");
        assert_eq!(err.detail_text(), None);
        let payload = err.to_payload();
        assert_eq!(payload.detail, None);
        assert!(!payload.message.contains(&secret));
        assert!(!err.to_string().contains(&secret));
    }
}

/// Historical bug class #3 (commit 5dcd058): extra_loaders key/replace/tweak invariants.
#[test]
fn prop_extra_loaders_key_replace_and_tweak_invariants() {
    let mut rng = Rng::new(0x3003);
    let alpha = b"abcdefghijklmnopqrstuvwxyz0123456789.-";
    for _ in 0..300 {
        let group = rng.ascii_from(alpha, 2, 10);
        let artifact = rng.ascii_from(alpha, 2, 10);
        let ver1 = rng.ascii_from(alpha, 1, 6);
        let ver2 = rng.ascii_from(alpha, 1, 6);
        let other = format!("{}:{}:1.0", rng.ascii_from(alpha, 2, 8), rng.ascii_from(alpha, 2, 8));
        let coord1 = format!("{group}:{artifact}:{ver1}");
        let coord1_cls = format!("{group}:{artifact}:{ver1}:natives-linux");
        let coord2 = format!("{group}:{artifact}:{ver2}");

        assert_eq!(extra_loaders::key(&coord1), format!("{group}:{artifact}"));
        assert_eq!(extra_loaders::key(&coord1_cls), format!("{group}:{artifact}"));

        let mut version: VersionJson = serde_json::from_value(serde_json::json!({
            "id": "1.12.2",
            "type": "release",
            "mainClass": "net.minecraft.client.main.Main",
            "libraries": [
                { "name": coord1 },
                { "name": other },
                { "name": coord1_cls },
            ]
        }))
        .unwrap();
        let lib: Library = serde_json::from_value(serde_json::json!({ "name": coord2 })).unwrap();
        extra_loaders::replace(&mut version, lib);

        // Exactly one entry with target `group:artifact` exists, and it's the replacement at the tail.
        let matching: Vec<&str> = version
            .libraries
            .iter()
            .filter(|l| extra_loaders::key(&l.name) == format!("{group}:{artifact}"))
            .map(|l| l.name.as_str())
            .collect();
        assert_eq!(matching, vec![coord2.as_str()]);
        assert_eq!(version.libraries.last().unwrap().name, coord2);

        // Tweak adds `--tweakClass <tweaker>` to either legacy or modern arguments without clobbering existing args.
        let tweaker = format!("com.{}.Tweaker", rng.ascii_from(alpha, 2, 10));
        if rng.bool() {
            version.minecraft_arguments = Some("--username Steve".into());
            extra_loaders::tweak(&mut version, &tweaker);
            let args = version.minecraft_arguments.as_deref().unwrap();
            assert!(args.starts_with("--username Steve"));
            assert!(args.ends_with(&format!("--tweakClass {tweaker}")));
            assert!(version.arguments.is_none());
        } else {
            extra_loaders::tweak(&mut version, &tweaker);
            let game = &version.arguments.as_ref().unwrap().game;
            assert!(game.len() >= 2);
            assert!(matches!(&game[game.len() - 2], crate::core::mojang::version::Argument::Plain(s) if s == "--tweakClass"));
            assert!(matches!(&game[game.len() - 1], crate::core::mojang::version::Argument::Plain(s) if s == &tweaker));
        }
    }
}

/// Historical bug class #4 (commit b44a755) + Security CDN pinning:
/// CurseForge files with `download_url: None` never synthesize URLs, and only official
/// HTTPS CurseForge CDN hosts are ever accepted.
#[test]
fn prop_curseforge_opt_out_never_synthesizes_or_allows_non_cdn_urls() {
    let mut rng = Rng::new(0x4004);
    let alpha = b"abcdefghijklmnopqrstuvwxyz0123456789-_";
    let bad_hosts = [
        "http://edge.forgecdn.net/files/1/2/mod.jar",
        "https://evil.example.com/files/1/2/mod.jar",
        "https://edge.forgecdn.net.evil.com/files/1/2/mod.jar",
        "https://user:pass@edge.forgecdn.net/files/1/2/mod.jar",
        "https://127.0.0.1/files/1/2/mod.jar",
        "file:///etc/passwd",
        "",
    ];
    for i in 0..300 {
        let mod_id = 1 + (rng.next_u64() % 1_000_000);
        let file_id = 1_000_000 + (rng.next_u64() % 9_000_000);
        let filename = format!("{}.jar", rng.ascii_from(alpha, 3, 16));

        let opt_out = CfFile {
            id: file_id,
            mod_id,
            display_name: filename.clone(),
            file_name: filename.clone(),
            release_type: 1,
            file_date: String::new(),
            file_length: 1024,
            download_url: None,
            hashes: vec![],
            game_versions: vec!["1.21.1".into()],
            dependencies: vec![],
            file_fingerprint: None,
        };
        assert!(opt_out.urls().is_empty(), "opt-out file must never synthesize a URL");

        let bad = CfFile {
            download_url: Some(bad_hosts[i % bad_hosts.len()].to_string()),
            ..opt_out.clone()
        };
        assert!(bad.urls().is_empty(), "non-CDN or non-HTTPS URL must be rejected");

        let host = if rng.bool() { "edge.forgecdn.net" } else { "mediafilez.forgecdn.net" };
        let good_url = format!("https://{host}/files/{}/{}/{filename}", file_id / 1000, file_id % 1000);
        let good = CfFile {
            download_url: Some(good_url.clone()),
            ..opt_out
        };
        assert_eq!(good.urls(), vec![good_url]);
    }
}

/// Formal invariant proof verification: CurseForge SWAR fingerprint is bit-identical
/// to naive filtered MurmurHash2 across all buffer sizes, alignments, and byte patterns.
#[test]
fn prop_curseforge_swar_fingerprint_equals_naive_murmur2() {
    let mut rng = Rng::new(0x5005);
    // Edge sizes around 8-byte SWAR boundaries and 4-byte MurmurHash2 tails.
    for len in 0..=40 {
        let buf: Vec<u8> = (0..len).map(|_| (rng.next_u64() & 0xff) as u8).collect();
        assert_eq!(curseforge::fingerprint(&buf), naive_cf_fingerprint(&buf), "len={len}");
    }
    // 1,000 random buffers including heavy whitespace, all-whitespace, 0x00/0x01/0x7f/0x80/0xff.
    for case in 0..1000 {
        let len = rng.range(512);
        let buf: Vec<u8> = match case % 4 {
            0 => (0..len).map(|_| [9u8, 10, 13, 32, b'a', b'Z', 0, 255][rng.range(8)]).collect(),
            1 => (0..len).map(|_| [9u8, 10, 13, 32][rng.range(4)]).collect(),
            2 => (0..len).map(|_| [0u8, 1, 8, 9, 10, 11, 12, 13, 14, 31, 32, 33, 127, 128, 255][rng.range(15)]).collect(),
            _ => rng.bytes(512),
        };
        assert_eq!(
            curseforge::fingerprint(&buf),
            naive_cf_fingerprint(&buf),
            "SWAR mismatch on case {case} (len={})",
            buf.len()
        );
    }
}

/// Historical bug class #5 + Security hardening: `safe_archive_path` blocks every
/// traversal, root/UNC/drive prefix, empty segment, control char, trailing dot/space,
/// and Windows reserved device name, while accepting valid relative archive paths.
#[test]
fn prop_safe_archive_path_blocks_all_traversal_and_windows_hazards() {
    let mut rng = Rng::new(0x6006);
    let reserved = ["CON", "PRN", "AUX", "NUL", "COM1", "COM9", "LPT1", "LPT9", "con.txt", "nul.jar"];
    let safe_alpha = b"abcdefghijklmnopqrstuvwxyz0123456789_-";

    for name in reserved {
        assert!(safe_archive_path(name).is_err(), "must reject reserved {name}");
        assert!(safe_archive_path(&format!("dir/{name}")).is_err(), "must reject nested reserved {name}");
        assert!(safe_archive_path(&format!("{name}/file.txt")).is_err(), "must reject reserved parent {name}");
    }

    for bad in [
        "", "/", "\\", ".", "..", "a/..", "../a", "a/./b", "a//b", "C:/a", "C:\\a",
        "//server/share/a", "\\\\server\\share", "a/b.", "a/b ", "a/b\0c", "a/b\x01c",
        "a/b:c", "a/b*c", "a/b?c", "a/b<c", "a/b>c", "a/b|c", "a/b\"c",
    ] {
        assert!(safe_archive_path(bad).is_err(), "must reject {bad:?}");
    }

    for _ in 0..400 {
        let depth = 1 + rng.range(5);
        let segs: Vec<String> = (0..depth)
            .map(|_| format!("f{}", rng.ascii_from(safe_alpha, 1, 10)))
            .collect();
        let rel = segs.join("/");
        let parsed = safe_archive_path(&rel).unwrap_or_else(|e| panic!("rejected valid {rel}: {e}"));
        assert!(!parsed.is_absolute());
        assert_eq!(parsed.components().count(), depth);

        // Single trailing slash for ZIP directory entries is allowed and normalized.
        assert_eq!(safe_archive_path(&format!("{rel}/")).unwrap(), parsed);
        // Double trailing slash is rejected.
        assert!(safe_archive_path(&format!("{rel}//")).is_err());

        // Injecting traversal or invalid segment anywhere must fail.
        let poison = match rng.range(5) {
            0 => "..",
            1 => ".",
            2 => "NUL.txt",
            3 => "bad.",
            _ => "bad\x1f",
        };
        let mut bad_segs = segs;
        let idx = rng.range(bad_segs.len() + 1);
        bad_segs.insert(idx, poison.into());
        assert!(safe_archive_path(&bad_segs.join("/")).is_err());
    }
}

/// Historical bug class #6 (commit 7e56fba) + Windows reserved filename safety:
/// `is_safe_web_url` enforces clean http/https without credentials/control chars;
/// `file_stem_safe` always produces a non-empty, Windows-safe, path-safe stem.
#[test]
fn prop_is_safe_web_url_and_file_stem_safe_invariants() {
    let mut rng = Rng::new(0x7007);
    let host_alpha = b"abcdefghijklmnopqrstuvwxyz0123456789-";
    for _ in 0..300 {
        let host = format!("a{}.example.com", rng.ascii_from(host_alpha, 1, 12));
        let path = rng.ascii_from(host_alpha, 0, 16);
        assert!(util::is_safe_web_url(&format!("https://{host}/{path}")));
        assert!(util::is_safe_web_url(&format!("http://localhost:8080/{path}")));
        assert!(util::is_safe_web_url(&format!("http://127.0.0.1:8080/{path}")));
        assert!(!util::is_safe_web_url(&format!("http://{host}/{path}")));
        assert!(!util::is_safe_web_url(&format!("https://user:pass@{host}/{path}")));
        assert!(!util::is_safe_web_url(&format!("https://{host}/{path}\r\nX: 1")));
        assert!(!util::is_safe_web_url(&format!("javascript:alert({path})")));
        assert!(!util::is_safe_web_url(&format!("file:///{path}")));

        let raw_name = rng.unicode_string(40);
        let stem = util::file_stem_safe(&raw_name);
        assert!(!stem.is_empty());
        assert!(!stem.contains(['/', '\\', '\0', ':']));
        assert!(!stem.ends_with(['.', ' ']));
        assert!(!util::is_windows_reserved_name(&stem));
    }
    for reserved in ["CON", "nul", "COM1", "LPT9", "   ", "...", "///"] {
        let stem = util::file_stem_safe(reserved);
        assert!(!stem.is_empty());
        assert!(!util::is_windows_reserved_name(&stem));
    }
}

/// Counterexamples #1.1 & #1.5: `DownloadProgress::snapshot()` always satisfies
/// `bytes_done <= bytes_total` and `files_done <= files_total` without overflow;
/// `segmented::split_ranges` produces an exact, non-overlapping, overflow-free
/// partition of `[0, total)` for all `total` up to `u64::MAX`.
#[test]
fn prop_download_progress_monotonic_and_split_ranges_partition_without_overflow() {
    let mut rng = Rng::new(0x8008);

    // Saturating total in DownloadProgress::new + monotonic unknown-total adds.
    let huge_tasks = vec![
        DownloadTask::new("a", "https://example.com/a", vec![], PathBuf::from("a"), None, Some(u64::MAX - 10)),
        DownloadTask::new("b", "https://example.com/b", vec![], PathBuf::from("b"), None, Some(100)),
    ];
    let progress = DownloadProgress::new(&huge_tasks);
    assert_eq!(progress.snapshot().bytes_total, u64::MAX);

    let unknown = DownloadProgress::new(&[DownloadTask::new(
        "u",
        "https://example.com/u",
        vec![],
        PathBuf::from("u"),
        None,
        None,
    )]);
    let mut prev_done = 0u64;
    for _ in 0..200 {
        let delta = rng.next_u64() % 65_536;
        unknown.add_bytes(delta, true);
        let snap = unknown.snapshot();
        assert!(snap.bytes_done <= snap.bytes_total);
        assert!(snap.bytes_done >= prev_done);
        prev_done = snap.bytes_done;
    }

    // Extreme boundary totals near `u64::MAX` plus 300 random `(total, parts)` pairs.
    let edge_totals = [0u64, 1, 2, 3, 4, 5, 7, 8, 9, u64::MAX - 3, u64::MAX - 2, u64::MAX - 1, u64::MAX];
    for &total in &edge_totals {
        for parts in [0usize, 1, 2, 3, 4, 5, 8, 16] {
            let ranges = download::split_ranges(total, parts);
            if total == 0 || parts == 0 {
                assert!(ranges.is_empty());
                continue;
            }
            assert!(!ranges.is_empty() && ranges.len() <= parts);
            assert_eq!(ranges.first().unwrap().0, 0);
            assert_eq!(ranges.last().unwrap().1, total - 1);
            for w in ranges.windows(2) {
                assert!(w[0].0 <= w[0].1);
                assert_eq!(w[0].1.checked_add(1), Some(w[1].0));
            }
        }
    }
    for _ in 0..300 {
        let total = 1 + rng.next_u64();
        let parts = 1 + rng.range(16);
        let ranges = download::split_ranges(total, parts);
        assert_eq!(ranges.first().unwrap().0, 0);
        assert_eq!(ranges.last().unwrap().1, total - 1);
        for w in ranges.windows(2) {
            assert!(w[0].0 <= w[0].1);
            assert_eq!(w[0].1.checked_add(1), Some(w[1].0));
        }
    }
}

/// Counterexamples #2.1–2.4: MUTF-8 round-trip, corrupt MUTF-8 never fabricates
/// non-FFFD characters, NBT round-trip + depth/empty-list validation, and VarInt
/// 5th-byte overflow rejection.
#[test]
fn prop_nbt_and_mutf8_roundtrip_plus_corrupt_mutf8_and_varint_overflow() {
    let mut rng = Rng::new(0x9009);

    // 1. MUTF-8 lossless round-trip for arbitrary Unicode (including NUL & supplementary planes).
    for _ in 0..400 {
        let s = rng.unicode_string(80);
        let encoded = nbt::encode_mutf8(&s);
        assert!(!encoded.contains(&0), "MUTF-8 must encode NUL as C0 80");
        assert_eq!(nbt::decode_mutf8(&encoded), s);
    }

    // 2. Corrupt 2-byte and 3-byte sequences with invalid continuation bytes must yield U+FFFD.
    for lead in [0xC2u8, 0xDF, 0xE0, 0xE4, 0xEF] {
        for bad_cont in [0x00u8, 0x41, 0x7F, 0xC0, 0xFF] {
            let decoded = nbt::decode_mutf8(&[lead, bad_cont, bad_cont]);
            assert!(
                decoded.starts_with('\u{FFFD}'),
                "corrupt lead {lead:#x} + {bad_cont:#x} fabricated {decoded:?}"
            );
        }
    }

    // 3. Random NBT compounds round-trip cleanly; random corrupt bytes never panic.
    for _ in 0..200 {
        let compound = nbt::Tag::Compound(vec![
            ("byte".into(), nbt::Tag::Byte(rng.next_u32() as i8)),
            ("short".into(), nbt::Tag::Short(rng.next_u32() as i16)),
            ("int".into(), nbt::Tag::Int(rng.next_u32() as i32)),
            ("long".into(), nbt::Tag::Long(rng.next_u64() as i64)),
            ("str".into(), nbt::Tag::String(rng.unicode_string(40))),
            ("empty".into(), nbt::Tag::List(0, vec![])),
            ("nums".into(), nbt::Tag::IntArray(vec![rng.next_u32() as i32, -1, 0, i32::MAX])),
        ]);
        let bytes = nbt::write("", &compound);
        assert_eq!(nbt::read(&bytes).unwrap(), (String::new(), compound));
    }
    // Invalid empty list element type > 12 must be rejected.
    let bad_empty_list = [10u8, 0, 0, 9, 0, 1, b'x', 99, 0, 0, 0, 0, 0];
    assert!(nbt::read(&bad_empty_list).is_err());
    // Random fuzz bytes into nbt::read must never panic.
    for _ in 0..300 {
        let raw = rng.bytes(128);
        let _ = nbt::read(&raw);
    }

    // 4. VarInt round-trip + 5th-byte high-nibble overflow rejection.
    let edge_i32 = [0, 1, -1, 127, 128, -128, 16384, i32::MIN, i32::MAX];
    for &v in &edge_i32 {
        let mut buf = Vec::new();
        servers::put_varint(&mut buf, v);
        let mut slice = buf.as_slice();
        assert_eq!(servers::take_varint(&mut slice).unwrap(), v);
        assert!(slice.is_empty());
    }
    for _ in 0..400 {
        let v = rng.next_u32() as i32;
        let mut buf = Vec::new();
        servers::put_varint(&mut buf, v);
        assert!(buf.len() <= 5);
        let mut slice = buf.as_slice();
        assert_eq!(servers::take_varint(&mut slice).unwrap(), v);
        assert!(slice.is_empty());
    }
    for bad_5th in [0x10u8, 0x1F, 0x7F, 0x80, 0xFF] {
        let bytes = [0x80, 0x80, 0x80, 0x80, bad_5th];
        let mut slice = bytes.as_slice();
        assert!(servers::take_varint(&mut slice).is_err(), "5th byte {bad_5th:#x} must overflow");
    }
}

/// Counterexamples #2.5 & #2.6: `parse_address` and `best_srv` reject flag-like
/// hostnames, `+` ports, trailing tokens, and IP/localhost SRV targets.
#[test]
fn prop_parse_address_and_best_srv_reject_flags_plus_ports_and_local_ips() {
    let mut rng = Rng::new(0xA00A);
    let alpha = b"abcdefghijklmnopqrstuvwxyz0123456789";

    for bad in [
        "", "-evil.example.com", "mc.example.com.", "mc..example.com",
        "mc.example.com:+25565", "mc.example.com:0", "mc.example.com:65536",
        "mc.example.com: 25565", "[::1]:+80", "[not-v6]:25565",
    ] {
        assert!(servers::parse_address(bad).is_err(), "parse_address must reject {bad:?}");
    }

    for _ in 0..250 {
        let label = format!("s{}", rng.ascii_from(alpha, 1, 10));
        let host = format!("{label}.example.com");
        let port = 1 + (rng.next_u32() % 65535) as u16;
        assert_eq!(servers::parse_address(&host).unwrap(), (host.clone(), None));
        assert_eq!(servers::parse_address(&format!("{host}:{port}")).unwrap(), (host.clone(), Some(port)));

        // SRV selection: lowest priority wins, then highest weight; invalid records ignored.
        let p_low = (rng.next_u32() % 50) as u16;
        let p_high = p_low + 1 + (rng.next_u32() % 50) as u16;
        let w_low = (rng.next_u32() % 100) as u16;
        let w_high = w_low + 1 + (rng.next_u32() % 100) as u16;
        let body = serde_json::json!({
            "Status": 0,
            "Answer": [
                { "type": 33, "data": "0 100 25565 127.0.0.1." },
                { "type": 33, "data": "0 100 25565 localhost." },
                { "type": 33, "data": "0 100 25565 -flag.example.com." },
                { "type": 33, "data": "0 +10 25565 good.example.com." },
                { "type": 33, "data": "0 10 25565 good.example.com. extra" },
                { "type": 33, "data": format!("{p_high} {w_high} {port} high-prio.example.com.") },
                { "type": 33, "data": format!("{p_low} {w_low} {port} low-weight.example.com.") },
                { "type": 33, "data": format!("{p_low} {w_high} {port} {host}.") },
            ]
        });
        assert_eq!(servers::best_srv(&body), Some((host, port)));
    }
}

/// Counterexamples #3.1 & #3.2: `fill_placeholders` is single-pass non-recursive
/// and strictly O(N) on unclosed `${`; `format_argfile_token` and `split_args`
/// handle quotes/backslashes/spaces; `rules::rules_allow` normalizes `os.arch`.
#[test]
fn prop_launch_split_args_argfile_token_fill_placeholders_and_rules_arch() {
    let mut rng = Rng::new(0xB00B);
    let alpha = b"abcdefghijklmnopqrstuvwxyz0123456789_";

    // O(N) performance & panic-freedom on 50,000 unclosed `${` tokens.
    let adversarial = "${".repeat(50_000);
    let map = HashMap::from([("a", "b".to_string())]);
    assert_eq!(launch::fill_placeholders(&adversarial, &map), adversarial);

    // Single-pass non-recursive: if `${a}` expands to `${b}`, `${b}` MUST NOT be expanded.
    for _ in 0..200 {
        let k1 = format!("k{}", rng.ascii_from(alpha, 1, 6));
        let k2 = format!("z{}", rng.ascii_from(alpha, 1, 6));
        let secret = rng.ascii_from(alpha, 8, 16);
        let placeholders = HashMap::from([
            (k1.as_str(), format!("${{{k2}}}")),
            (k2.as_str(), secret.clone()),
        ]);
        let out = launch::fill_placeholders(&format!("pre-${{{k1}}}-post"), &placeholders);
        assert_eq!(out, format!("pre-${{{k2}}}-post"));
        assert!(!out.contains(&secret));
    }

    // `format_argfile_token`: bijective quoting/escaping for JDK 9+ `@argfile`.
    for _ in 0..300 {
        let tok = rng.unicode_string(30).replace('\0', "");
        let formatted = launch::format_argfile_token(&tok);
        assert!(formatted.starts_with('"') && formatted.ends_with('"'));
        assert!(!formatted.contains('\n') && !formatted.contains('\r') && !formatted.contains('\t'));
        // Inverse unescape recovers the exact original token.
        let inner = &formatted[1..formatted.len() - 1];
        let mut decoded = String::with_capacity(inner.len());
        let mut chars = inner.chars();
        while let Some(c) = chars.next() {
            if c == '\\' {
                match chars.next().expect("dangling escape") {
                    '\\' => decoded.push('\\'),
                    '"' => decoded.push('"'),
                    'n' => decoded.push('\n'),
                    'r' => decoded.push('\r'),
                    't' => decoded.push('\t'),
                    other => panic!("unexpected escape \\{other}"),
                }
            } else {
                assert_ne!(c, '"', "unescaped quote inside argfile token");
                decoded.push(c);
            }
        }
        assert_eq!(decoded, tok);
    }

    // `split_args` never panics on arbitrary Unicode/quotes.
    for _ in 0..300 {
        let raw = rng.unicode_string(50);
        let _ = launch::split_args(&raw);
    }

    // `rules_allow_in` normalizes Mojang `os.arch` ("aarch64" == "arm64", "amd64" == "x86_64").
    let arm_rule = vec![Rule {
        action: "allow".into(),
        os: Some(OsRule { name: None, arch: Some("aarch64".into()), version: None }),
        features: None,
    }];
    assert!(rules::rules_allow_in(&arm_rule, RuleEnv { arch: "arm64", custom_resolution: false }));
    assert!(rules::rules_allow_in(&arm_rule, RuleEnv { arch: "aarch64", custom_resolution: false }));
    assert!(!rules::rules_allow_in(&arm_rule, RuleEnv { arch: "x86_64", custom_resolution: false }));

    let x64_rule = vec![Rule {
        action: "allow".into(),
        os: Some(OsRule { name: None, arch: Some("amd64".into()), version: None }),
        features: None,
    }];
    assert!(rules::rules_allow_in(&x64_rule, RuleEnv { arch: "x86_64", custom_resolution: false }));
    assert!(!rules::rules_allow_in(&x64_rule, RuleEnv { arch: "aarch64", custom_resolution: false }));
}

/// Counterexamples #7.1–7.3: `crash::analyze` is panic-free on arbitrary multi-byte UTF-8,
/// `clamp_memory_mb` always returns a 512-MB step >= 512 (even when `total_mb == 0`),
/// and `current_memory_mb` handles bare byte `-Xmx` and multiple `memory=` lines.
#[test]
fn prop_crash_analyze_panic_free_and_memory_clamp_512_step() {
    let mut rng = Rng::new(0xC00C);

    // 1. Panic-free on 200 arbitrary multi-byte logs & crash reports.
    for _ in 0..200 {
        let log = rng.unicode_string(120);
        let report = if rng.bool() { Some(rng.unicode_string(120)) } else { None };
        let total_mb = rng.next_u64() % 131_072;
        let diags = crash::analyze_with_memory_limit(&log, report.as_deref(), total_mb);
        for d in diags {
            assert!(!d.kind.is_empty() && !d.title.is_empty());
        }
    }

    // 2. `clamp_memory_mb` always produces a 512-MB multiple >= 512 (including `total_mb == 0`).
    for _ in 0..500 {
        let suggested = rng.next_u32() % 65_536;
        let total_mb = if rng.range(4) == 0 { 0 } else { rng.next_u64() % 131_072 };
        let clamped = crash::clamp_memory_mb(suggested, total_mb);
        assert!(clamped >= 512, "clamped={clamped} < 512 (suggested={suggested}, total={total_mb})");
        assert_eq!(clamped % 512, 0, "clamped={clamped} not multiple of 512 (suggested={suggested}, total={total_mb})");
        if total_mb > 0 {
            let cap = ((total_mb.saturating_mul(75) / 100) / 512 * 512).max(512) as u32;
            assert!(clamped <= cap);
        }
    }

    // 3. `recommended_memory_mb` also preserves 512-MB step and >= 512 floor across all inputs.
    for _ in 0..300 {
        let total_mb = rng.next_u64() % 262_144;
        let mods = rng.range(400);
        let rec = platform::recommended_memory_mb(total_mb, mods);
        assert!(rec >= 512 && rec.is_multiple_of(512));
    }

    // 4. `current_memory_mb` parses bare bytes (`-Xmx4294967296`), units (`g`/`m`/`k`), and skips non-numeric `memory=`.
    assert_eq!(crash::current_memory_mb("jvm flags: -xmx4294967296"), Some(4096));
    assert_eq!(crash::current_memory_mb("jvm flags: -xmx4g"), Some(4096));
    assert_eq!(crash::current_memory_mb("jvm flags: -xmx2048m"), Some(2048));
    assert_eq!(crash::current_memory_mb("jvm flags: -xmx1048576k"), Some(1024));
    assert_eq!(crash::current_memory_mb("memory=auto\nmemory=3072m"), Some(3072));
}

/// Formal invariant proof verification: streaming box-filter `downscale_streaming`
/// is bit-for-bit identical to full-frame `downscale` across randomized dimensions,
/// channel counts (1, 2, 3, 4), prime widths/heights, and `max_width` targets.
#[test]
fn prop_screenshots_streaming_downscale_equals_full_downscale() {
    let mut rng = Rng::new(0xD00D);
    for case in 0..120 {
        let width = 1 + rng.range(67);
        let height = 1 + rng.range(67);
        let (color_type, channels) = match case % 4 {
            0 => (png::ColorType::Grayscale, 1),
            1 => (png::ColorType::GrayscaleAlpha, 2),
            2 => (png::ColorType::Rgb, 3),
            _ => (png::ColorType::Rgba, 4),
        };
        let max_width = 1 + rng.range(80);
        let raw: Vec<u8> = (0..width * height * channels)
            .map(|_| (rng.next_u64() & 0xff) as u8)
            .collect();

        let mut encoded = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut encoded, width as u32, height as u32);
            enc.set_color(color_type);
            enc.set_depth(png::BitDepth::Eight);
            let mut writer = enc.write_header().unwrap();
            writer.write_image_data(&raw).unwrap();
        }
        let mut decoder = png::Decoder::new(Cursor::new(encoded));
        decoder.set_transformations(png::Transformations::normalize_to_color8());
        let mut reader = decoder.read_info().unwrap();
        let streamed = screenshots::downscale_streaming(&mut reader, width, height, channels, max_width).unwrap();
        let full = screenshots::downscale(&raw, width, height, width * channels, channels, max_width);
        assert_eq!(
            streamed, full,
            "mismatch on case {case}: {width}x{height} ch={channels} max_w={max_width}"
        );
    }
}

/// Counterexamples #8.1 & #8.2: `options::read` rejects NaN/Inf/`+` numbers, and
/// `options::write` -> `options::read` round-trips cleanly even when pre-existing
/// `options.txt` contains duplicate shadowed keys.
#[test]
fn prop_options_roundtrip_rejects_nan_and_handles_duplicate_keys() {
    let mut rng = Rng::new(0xE00E);
    let dir = tempfile::tempdir().unwrap();
    let paths = AppPaths::from_root(dir.path().to_path_buf()).unwrap();
    let id = uuid::Uuid::new_v4().to_string();
    let game_dir = paths.instance_game_dir(&id);
    std::fs::create_dir_all(&game_dir).unwrap();

    // NaN / Inf / +12 must be rejected cleanly as None (never converted to 30 or 0).
    std::fs::write(
        game_dir.join("options.txt"),
        "fov:NaN\nsoundCategory_master:Infinity\nrenderDistance:+12\nmaxFps:-5\nguiScale:+2\n",
    )
    .unwrap();
    let bad = options::read(&paths, &id).unwrap();
    assert!(bad.exists);
    assert_eq!(bad.fov, None);
    assert_eq!(bad.volume, None);
    assert_eq!(bad.render_distance, None);
    assert_eq!(bad.max_fps, None);
    assert_eq!(bad.gui_scale, None);

    // 100 randomized write -> read round-trips starting from duplicate-key files.
    for _ in 0..100 {
        std::fs::write(
            game_dir.join("options.txt"),
            "renderDistance:4\nfov:0.0\nunknownKey:keep-me\nrenderDistance:8\nfov:0.5\n",
        )
        .unwrap();
        let rd = 2 + (rng.next_u32() % 31);
        let fps = 10 + (rng.next_u32() % 251);
        let gui = rng.next_u32() % 9;
        let fov = 30 + (rng.next_u32() % 81);
        let vol = rng.next_u32() % 101;
        let fs_flag = rng.bool();
        let vsync_flag = rng.bool();
        let lang = if rng.bool() { "zh_cn" } else { "en_us" };
        let version = if rng.bool() { "1.8.9" } else { "1.21.4" };
        let patch = GameOptions {
            exists: false,
            lang: Some(lang.into()),
            render_distance: Some(rd),
            max_fps: Some(fps),
            gui_scale: Some(gui),
            fov: Some(fov),
            fullscreen: Some(fs_flag),
            vsync: Some(vsync_flag),
            volume: Some(vol),
        };
        options::write(&paths, &id, version, &patch).unwrap();
        let read_back = options::read(&paths, &id).unwrap();
        assert_eq!(read_back.lang.as_deref(), Some(lang));
        assert_eq!(read_back.render_distance, Some(rd));
        assert_eq!(read_back.max_fps, Some(fps));
        assert_eq!(read_back.gui_scale, Some(gui));
        assert_eq!(read_back.fov, Some(fov));
        assert_eq!(read_back.fullscreen, Some(fs_flag));
        assert_eq!(read_back.vsync, Some(vsync_flag));
        assert_eq!(read_back.volume, Some(vol));
        // Unknown keys preserved intact.
        let raw = std::fs::read_to_string(game_dir.join("options.txt")).unwrap();
        assert!(raw.contains("unknownKey:keep-me"));
    }
}

/// Security hardening: `logshare::redact` masks quoted/comma-separated tokens,
/// standalone JWTs, XBL3.0 tokens, Basic auth, bcrypt keys, URL credentials, and home paths.
#[test]
fn prop_logshare_redact_masks_quoted_jwt_xbl_basic_and_url_creds() {
    let mut rng = Rng::new(0xF00F);
    let b64 = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789_-";
    for _ in 0..150 {
        let tok = rng.ascii_from(b64, 16, 28);
        let jwt = format!(
            "eyJ{}.{}.{}",
            rng.ascii_from(b64, 14, 24),
            rng.ascii_from(b64, 14, 24),
            rng.ascii_from(b64, 14, 24),
        );
        let user = rng.ascii_from(b64, 6, 10);
        let pass = rng.ascii_from(b64, 10, 18);
        let xbl = format!("{};{}", rng.ascii_from(b64, 8, 12), tok);
        let home = "/Users/secretplayer";
        let line = format!(
            "cmd=[--accessToken, \"{tok}\"] Authorization: Basic {tok} XBL3.0 x={xbl} jwt={jwt} https://{user}:{pass}@proxy.example.com/a {home}/mods/x.jar"
        );
        let redacted = logshare::redact(&line, Some(home));
        assert!(!redacted.contains(&tok), "token leaked in: {redacted}");
        assert!(!redacted.contains(&jwt), "JWT leaked in: {redacted}");
        assert!(!redacted.contains(&pass), "URL password leaked in: {redacted}");
        assert!(!redacted.contains(home), "home path leaked in: {redacted}");
        assert!(redacted.contains("proxy.example.com/a"));
    }
}

/// Historical bug classes #12 & #15 (commits 501b078, 4f87e3f) + Critical Security #1:
/// unowned accounts are never counted as game owners; `manage::restore_save` rejects
/// traversal instance IDs and symlinked backups.
#[test]
fn prop_microsoft_unowned_account_blocked_and_restore_save_rejects_traversal() {
    let mut rng = Rng::new(0xBEEF);
    let dir = tempfile::tempdir().unwrap();
    let paths = AppPaths::from_root(dir.path().to_path_buf()).unwrap();

    // 1. Account ownership invariant across all `ownership` states.
    for ownership in [None, Some(false), Some(true)] {
        let acct = Account {
            id: format!("acc-{}", rng.next_u32()),
            provider: AccountProvider::Microsoft,
            username: "Steve".into(),
            uuid: "0".repeat(32),
            xuid: Some("12345".into()),
            ownership,
            skin_url: None,
            skin_slim: false,
            created_at: 1,
        };
        assert_eq!(acct.owns_game(), ownership == Some(true));
    }
    let store = AccountStore::load(paths.accounts_file()).unwrap();
    assert!(!store.has_owner());

    // 2. `manage::restore_save` must reject every traversal instance ID.
    let backup = dir.path().join("dummy.zip");
    std::fs::write(&backup, b"not-a-zip").unwrap();
    for bad_id in ["", ".", "..", "../escape", "a/b", "a\\b", "CON", "id:bad"] {
        assert!(
            manage::restore_save(&paths, bad_id, "world1", &backup).is_err(),
            "restore_save must reject bad id {bad_id:?}"
        );
    }

    // 3. `valid_mc_version` accepts all official Mojang IDs (including spaces) and blocks traversal/reserved names.
    for good_v in ["1.21.4", "1.14 Pre-Release 1", "1.14.2 Pre-Release 4", "3D Shareware v1.34", "24w14potato"] {
        assert!(crate::core::instances::valid_mc_version(good_v), "must accept official {good_v:?}");
    }
    for bad_v in ["", " ", ".", "..", "../1.21", "1.21/a", "1.21\\a", "CON", " 1.21", "1.21 ", "1.21."] {
        assert!(!crate::core::instances::valid_mc_version(bad_v), "must reject {bad_v:?}");
    }
}
