use gonavo::actions;
use gonavo::calc;
use gonavo::catalog::{
    Catalog, EntryKind, FILE_CREATE, FILE_DELETE, Query, QueryFilter, RENAME_NEW_NAME, Record,
    SortBy,
};
use gonavo::cli;
use gonavo::fuzzy;
use gonavo::i18n::{ALL_SETTINGS, LanguageSetting};
use gonavo::launcher::{self, Candidate, Kind};
use gonavo::settings::{GlassStyle, Settings};
use gonavo::usage::{Learned, Usage};
use gonavo::web;
use std::ffi::OsString;
use std::fs::File;
use std::sync::Arc;
use std::thread;
use std::time::Instant;

fn make_record(id: u64, parent: u64, directory: bool, name: &str, reason: u32) -> Record {
    Record {
        id,
        parent,
        reason,
        directory,
        name: name.encode_utf16().collect(),
        size: 0,
        modified: 0,
    }
}

fn build_synthetic_catalog(total_files: u64) -> Catalog {
    let mut catalog = Catalog::new(9, 5000);
    let dirs = [
        (20, 5, "Users"),
        (21, 20, "Documents"),
        (22, 21, "Reports"),
        (23, 21, "Designs"),
        (24, 21, "Projects"),
        (25, 24, "node_modules"),
        (26, 24, "target"),
        (27, 26, ".fingerprint"),
        (28, 5, "Windows"),
        (29, 28, "WinSxS"),
        (30, 20, ".cargo"),
        (31, 30, "registry"),
    ];
    for &(id, parent, name) in &dirs {
        catalog.insert_link(make_record(id, parent, true, name, 0));
    }
    let prefixes = [
        "bao_cao",
        "budget",
        "invoice",
        "mockup",
        "banner",
        "project",
        "config",
        "notes",
        "photo",
        "lecture",
        "tai_lieu",
        "presentation",
    ];
    let exts = [
        ".pdf", ".docx", ".xlsx", ".png", ".psd", ".mp4", ".rs", ".toml", ".md", ".txt", ".json",
        ".svg",
    ];
    for i in 0..total_files {
        let id = 100 + i;
        let bucket = (i % prefixes.len() as u64) as usize;
        let ext = exts[((i / 12) % exts.len() as u64) as usize];
        let parent = match i % 16 {
            0..=3 => 22,
            4..=6 => 23,
            7..=9 => 24,
            10 => 25,
            11 => 27,
            12 => 29,
            13 => 31,
            _ => 21,
        };
        let name = if parent == 27 {
            format!("{}-{:016x}", prefixes[bucket], i)
        } else {
            format!("{}_{}{}", prefixes[bucket], i, ext)
        };
        catalog.insert_link(make_record(id, parent, false, &name, 0));
    }
    catalog.insert_link(make_record(
        100 + total_files + 1,
        22,
        false,
        "Báo cáo tổng kết quý 4.pdf",
        0,
    ));
    catalog.insert_link(make_record(
        100 + total_files + 2,
        23,
        false,
        "Hero Banner Final.psd",
        0,
    ));
    catalog.insert_link(make_record(
        100 + total_files + 3,
        24,
        false,
        "Cargo.toml",
        0,
    ));
    catalog.insert_link(make_record(
        100 + total_files + 4,
        31,
        false,
        "Cargo.toml",
        0,
    ));
    catalog.remove_unreachable();
    catalog
}

fn percentile(sorted: &[u128], pct: usize) -> u128 {
    let idx = ((sorted.len() * pct) / 100).min(sorted.len().saturating_sub(1));
    sorted[idx]
}

#[test]
#[ignore]
fn bench_1m_catalog_strict_sla() {
    let build_start = Instant::now();
    let mut catalog = build_synthetic_catalog(1_000_000);
    let mut index = catalog.search_index();
    let build_ms = build_start.elapsed().as_millis();
    let (files, dirs) = catalog.counts();
    assert!(files + dirs >= 1_000_000);

    let queries = [
        "a",
        "b",
        "bao cao",
        "bao cao .pdf",
        "báo cáo tổng kết",
        "cargo.toml",
        "banner .psd",
        "budget .xlsx",
        "notes .md",
        "mockup .png",
        ".pdf",
        ".rs",
        "tai lieu .docx",
        "bctk",
        "zzznomatch99999",
    ];
    let mut latencies_us = Vec::with_capacity(300);
    for round in 0..20 {
        for &query in &queries {
            let start = Instant::now();
            let ranked = index.ranked_ids(&catalog, query, 120);
            if ranked.is_empty() {
                let _ = index.fuzzy_ids(&catalog, query, 80);
            }
            latencies_us.push(start.elapsed().as_micros());
            if round == 0 && query == "cargo.toml" {
                let top_path = catalog
                    .path("D:\\", ranked[0])
                    .expect("top path")
                    .to_string_lossy()
                    .into_owned();
                assert!(
                    top_path.contains(r"\Projects\Cargo.toml"),
                    "expected project Cargo.toml ahead of .cargo cache, got {top_path}"
                );
            }
        }
    }
    latencies_us.sort_unstable();
    let p50_us = percentile(&latencies_us, 50);
    let p95_us = percentile(&latencies_us, 95);
    let p99_us = percentile(&latencies_us, 99);
    let max_us = *latencies_us.last().unwrap_or(&0);

    let storm_start = Instant::now();
    for i in 0..8_000u64 {
        catalog.apply(make_record(
            2_000_000 + i,
            24,
            false,
            &format!("storm_file_{i}.rs"),
            FILE_CREATE,
        ));
    }
    for i in 0..6_000u64 {
        catalog.apply(make_record(
            2_000_000 + i,
            22,
            false,
            &format!("storm_moved_{i}.pdf"),
            RENAME_NEW_NAME,
        ));
    }
    for i in 0..6_000u64 {
        catalog.apply(make_record(2_000_000 + i, 22, false, "", FILE_DELETE));
    }
    index.update(&mut catalog);
    let storm_ms = storm_start.elapsed().as_millis();

    assert_eq!(index.ranked_ids(&catalog, "storm_file_7999", 5).len(), 1);
    assert!(index.ranked_ids(&catalog, "storm_moved_0", 5).is_empty());

    eprintln!(
        "[EXTREME 1M] items={} build={}ms p50={}us p95={}us p99={}us max={}us usn_storm(20k)={}ms",
        files + dirs,
        build_ms,
        p50_us,
        p95_us,
        p99_us,
        max_us,
        storm_ms
    );

    assert!(build_ms < 5_000, "1M build exceeded 5000ms: {build_ms}ms");
    assert!(p50_us < 15_000, "1M p50 exceeded 15ms: {p50_us}us");
    assert!(p95_us < 60_000, "1M p95 exceeded 60ms: {p95_us}us");
    assert!(storm_ms < 500, "20k USN storm exceeded 500ms: {storm_ms}ms");
}

#[test]
#[ignore]
fn bench_parallel_16_threads_and_disk_snapshot() {
    let mut catalog = build_synthetic_catalog(250_000);
    let index = catalog.search_index();
    let expected_counts = catalog.counts();

    let snapshot_path = std::env::temp_dir().join(format!(
        "gonavo-extreme-snapshot-{}.bin",
        std::process::id()
    ));
    let write_start = Instant::now();
    catalog
        .write(&File::create(&snapshot_path).expect("create snapshot"))
        .expect("write snapshot");
    let write_ms = write_start.elapsed().as_millis();
    let file_bytes = std::fs::metadata(&snapshot_path).expect("meta").len();

    let read_start = Instant::now();
    let restored =
        Catalog::read(File::open(&snapshot_path).expect("open snapshot")).expect("read snapshot");
    let read_ms = read_start.elapsed().as_millis();
    let _ = std::fs::remove_file(&snapshot_path);
    assert_eq!(restored.counts(), expected_counts);

    let shared = Arc::new((catalog, index));
    let wall_start = Instant::now();
    let handles: Vec<_> = (0..16)
        .map(|tid| {
            let shared = Arc::clone(&shared);
            thread::spawn(move || {
                let queries = [
                    "a",
                    "bao cao .pdf",
                    "cargo.toml",
                    "banner .psd",
                    ".rs",
                    "zzznomatch",
                    "budget .xlsx",
                    "notes .md",
                    "mockup .png",
                    "b",
                ];
                let mut local = Vec::with_capacity(100);
                for i in 0..100 {
                    let q = queries[(tid + i) % queries.len()];
                    let start = Instant::now();
                    let ids = shared.1.ranked_ids(&shared.0, q, 60);
                    if ids.is_empty() {
                        let _ = shared.1.fuzzy_ids(&shared.0, q, 40);
                    }
                    local.push(start.elapsed().as_micros());
                }
                local
            })
        })
        .collect();
    let mut all_us = Vec::with_capacity(1600);
    for handle in handles {
        all_us.extend(handle.join().expect("worker panicked"));
    }
    let wall_ms = wall_start.elapsed().as_millis().max(1);
    all_us.sort_unstable();
    let qps = (all_us.len() as u128 * 1000) / wall_ms;

    eprintln!(
        "[PARALLEL 16T x 250k] queries=1600 wall={}ms qps={} p50={}us p95={}us p99={}us | snapshot(250k)={:.1}MB write={}ms read={}ms",
        wall_ms,
        qps,
        percentile(&all_us, 50),
        percentile(&all_us, 95),
        percentile(&all_us, 99),
        file_bytes as f64 / (1024.0 * 1024.0),
        write_ms,
        read_ms
    );
    assert!(qps >= 200, "parallel throughput too low: {qps} qps");
}

#[test]
#[ignore]
fn bench_fuzz_10k_adversarial_and_50_churn_cycles() {
    let alphabet: &[&str] = &[
        "a", "Z", "0", "9", "+", "-", "*", "/", "%", "^", "(", ")", ".", ",", ":", "\\", "/", " ",
        "\t", "\n", "\0", "đ", "Đ", "ệ", "ố", "日", "本", "語", "Ж", "한", "🚀", "https://",
        "www.", "CON", "../", "sqrt(", "==", "\"",
    ];
    let mut state: u64 = 0x9E37_79B9_7F4A_7C15;
    let next = |s: &mut u64| -> usize {
        *s ^= *s << 13;
        *s ^= *s >> 7;
        *s ^= *s << 17;
        *s as usize
    };

    let sample_apps = [
        Candidate {
            name: "Visual Studio Code".to_owned(),
            detail: String::new(),
            kind: Kind::Application,
            target: OsString::from("vscode"),
            shell_item: None,
            keywords: "",
        },
        Candidate {
            name: "Báo cáo 2026.pdf".to_owned(),
            detail: r"D:\Docs".to_owned(),
            kind: Kind::File,
            target: OsString::from(r"D:\Docs\Báo cáo 2026.pdf"),
            shell_item: None,
            keywords: "",
        },
    ];
    let learned = Learned::default();
    let usage = Usage::default();
    let fuzz_start = Instant::now();
    for i in 0..10_000 {
        let len = (next(&mut state) % 28) + 1;
        let mut s = String::with_capacity(len * 3);
        for _ in 0..len {
            s.push_str(alphabet[next(&mut state) % alphabet.len()]);
        }
        let _ = calc::evaluate(&s);
        let _ = web::direct_url(&s);
        let parsed = Query::parse(&s);
        let _ = fuzzy::score_tokens(&[parsed.text.as_bytes()], b"visual studio code");
        let _ = Settings::parse(&s);
        let _ = GlassStyle::parse(&s);
        let _ = cli::parse_size(&s);
        if i % 10 == 0 {
            let _ = launcher::ranked_with(&s, sample_apps.iter(), &learned, &usage);
            let _ = cli::parse(&[OsString::from("--files"), OsString::from(&s)]);
        }
    }
    let fuzz_ms = fuzz_start.elapsed().as_millis();

    for setting in ALL_SETTINGS {
        if let LanguageSetting::Fixed(lang) = setting {
            assert!(!actions::candidates(lang).is_empty());
        }
    }

    let mut catalog = build_synthetic_catalog(50_000);
    let mut index = catalog.search_index();
    let baseline = catalog.counts();
    let churn_start = Instant::now();
    for cycle in 0..50u64 {
        let base_id = 500_000 + cycle * 2_000;
        for i in 0..1_000u64 {
            let size = if i < 20 {
                (5 + (i % 4)) << 30
            } else {
                (i + 1) * 512
            };
            catalog.apply(Record {
                id: base_id + i,
                parent: 24,
                reason: FILE_CREATE,
                directory: false,
                name: format!("cycle_{cycle}_file_{i}.txt")
                    .encode_utf16()
                    .collect(),
                size,
                modified: 1_750_000_000 + cycle as u32,
            });
        }
        for i in 0..20u64 {
            catalog.set_size(base_id + i, 1024);
            catalog.set_size(base_id + i, 9u64 << 30);
        }
        for i in 0..1_000u64 {
            catalog.apply(make_record(
                base_id + i,
                22,
                false,
                &format!("cycle_{cycle}_moved_{i}.pdf"),
                RENAME_NEW_NAME,
            ));
        }
        for i in 0..1_000u64 {
            catalog.apply(make_record(base_id + i, 22, false, "", FILE_DELETE));
        }
        index.update(&mut catalog);
    }
    let churn_ms = churn_start.elapsed().as_millis();
    assert_eq!(
        catalog.counts(),
        baseline,
        "orphan/slot leak detected after 150k mutations"
    );
    assert!(
        index
            .ranked_ids(&catalog, "cycle_49_moved_500", 5)
            .is_empty()
    );

    eprintln!(
        "[FUZZ & LEAK] fuzz_10k={}ms churn_50x3k(150k_ops)={}ms final_counts={:?}",
        fuzz_ms, churn_ms, baseline
    );
    assert!(fuzz_ms < 2_000, "10k fuzz exceeded 2000ms: {fuzz_ms}ms");
}

#[repr(C)]
#[derive(Default)]
struct ProcessMemoryCountersEx {
    cb: u32,
    page_fault_count: u32,
    peak_working_set_size: usize,
    working_set_size: usize,
    quota_peak_paged_pool_usage: usize,
    quota_paged_pool_usage: usize,
    quota_peak_non_paged_pool_usage: usize,
    quota_non_paged_pool_usage: usize,
    pagefile_usage: usize,
    peak_pagefile_usage: usize,
    private_usage: usize,
}

unsafe extern "system" {
    fn GetCurrentProcess() -> *mut std::ffi::c_void;
    fn K32GetProcessMemoryInfo(
        process: *mut std::ffi::c_void,
        counters: *mut ProcessMemoryCountersEx,
        cb: u32,
    ) -> i32;
}

fn current_mem_mb() -> (f64, f64) {
    let mut info = ProcessMemoryCountersEx {
        cb: std::mem::size_of::<ProcessMemoryCountersEx>() as u32,
        ..Default::default()
    };
    let ok = unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut info, info.cb) };
    assert!(ok != 0);
    (
        info.working_set_size as f64 / (1024.0 * 1024.0),
        info.private_usage as f64 / (1024.0 * 1024.0),
    )
}

#[test]
#[ignore]
fn bench_memory_footprint_by_scale() {
    let (base_ws, base_priv) = current_mem_mb();
    for &count in &[100_000u64, 300_000, 600_000, 1_000_000] {
        let start = Instant::now();
        let mut catalog = build_synthetic_catalog(count);
        let index = catalog.search_index();
        let ms = start.elapsed().as_millis();
        let (ws, priv_mb) = current_mem_mb();
        let hit = index.ranked_ids(&catalog, "bao cao .pdf", 10);
        assert!(!hit.is_empty());
        eprintln!(
            "[MEM SCALE {:>7} items] build={}ms delta_ws={:.1}MB delta_private={:.1}MB (~{:.0} bytes/item)",
            count,
            ms,
            (ws - base_ws).max(0.0),
            (priv_mb - base_priv).max(0.0),
            ((priv_mb - base_priv).max(0.0) * 1024.0 * 1024.0) / count as f64
        );
        drop(index);
        drop(catalog);
    }
}

#[test]
#[ignore]
fn bench_1m_disk_cleanup_queries() {
    let mut catalog = build_synthetic_catalog(1_000_000);
    for i in 0..1_000_000u64 {
        let size = match i % 10_000 {
            0 => 500_000_000 + (i % 7) * 100_000_000,
            1..=10 => 20_000_000 + (i % 50) * 1_000_000,
            _ => (i * 2654435761 % 256_000) + 128,
        };
        let modified = 1_700_000_000u32 + (i % 90_000_000) as u32;
        catalog.set_meta(100 + i, Some(size), Some(modified));
    }
    let index = catalog.search_index();

    let t_top_files = Instant::now();
    let top_files = index.query_filtered(
        &catalog,
        "",
        50,
        &QueryFilter {
            kind: EntryKind::Files,
            sort: SortBy::Size,
            ..Default::default()
        },
        None,
    );
    let top_files_us = t_top_files.elapsed().as_micros();
    assert_eq!(top_files.len(), 50);

    let t_folder_sizes = Instant::now();
    let fsizes = catalog.folder_sizes(None, &[]);
    let folder_sizes_us = t_folder_sizes.elapsed().as_micros();

    let t_top_dirs = Instant::now();
    let top_dirs = index.query_filtered(
        &catalog,
        "",
        20,
        &QueryFilter {
            kind: EntryKind::Folders,
            max_depth: Some(1),
            sort: SortBy::Size,
            ..Default::default()
        },
        Some(&fsizes),
    );
    let top_dirs_us = t_top_dirs.elapsed().as_micros();
    assert!(!top_dirs.is_empty());

    let t_exact = Instant::now();
    let exact_nm = index.query_filtered(
        &catalog,
        "node_modules",
        50,
        &QueryFilter {
            kind: EntryKind::Folders,
            exact: true,
            no_nested: true,
            sort: SortBy::Size,
            ..Default::default()
        },
        Some(&fsizes),
    );
    let exact_us = t_exact.elapsed().as_micros();
    assert_eq!(exact_nm.len(), 1);

    eprintln!(
        "[CLEANUP 1M] top50_files={}us folder_sizes={}us top_dirs_d1={}us exact_no_nested={}us",
        top_files_us, folder_sizes_us, top_dirs_us, exact_us
    );
}

#[test]
#[ignore]
fn bench_1m_files_100k_dirs_realistic_tree() {
    const GIB: u64 = 1 << 30;
    let (_, base_priv) = current_mem_mb();
    let build_start = Instant::now();
    let mut catalog = Catalog::new(21, 9000);
    let roots = [
        (20u64, "Windows"),
        (21, "Program Files"),
        (22, "Users"),
        (23, "Projects"),
        (24, "Games"),
        (25, "Temp"),
        (26, "Data"),
        (27, "Media"),
        (28, "Backups"),
        (29, "Tools"),
    ];
    for &(id, name) in &roots {
        catalog.insert_link(make_record(id, 5, true, name, 0));
    }
    let mut dir_ids = Vec::with_capacity(100_000);
    let mut next_id = 100u64;
    let mut l2 = Vec::with_capacity(1_000);
    for i in 0..1_000u64 {
        let parent = roots[(i as usize) % 9].0;
        let parent = if parent == 25 { 26 } else { parent };
        let id = next_id;
        next_id += 1;
        let name = if parent == 23 && i % 5 == 0 {
            "node_modules".to_owned()
        } else {
            format!("sub_{i:04}")
        };
        catalog.insert_link(make_record(id, parent, true, &name, 0));
        l2.push(id);
        dir_ids.push(id);
    }
    let mut l3 = Vec::with_capacity(10_000);
    for i in 0..10_000u64 {
        let parent = l2[(i as usize) % l2.len()];
        let id = next_id;
        next_id += 1;
        let name = if i % 40 == 0 {
            "node_modules".to_owned()
        } else {
            format!("pkg_{i:05}")
        };
        catalog.insert_link(make_record(id, parent, true, &name, 0));
        l3.push(id);
        dir_ids.push(id);
    }
    for i in 0..89_000u64 {
        let parent = l3[(i as usize) % l3.len()];
        let id = next_id;
        next_id += 1;
        catalog.insert_link(make_record(id, parent, true, &format!("leaf_{i:05}"), 0));
        dir_ids.push(id);
    }
    let mut temp_dirs = vec![25u64];
    for i in 0..10u64 {
        let id = next_id;
        next_id += 1;
        catalog.insert_link(make_record(id, 25, true, &format!("tmp_{i}"), 0));
        temp_dirs.push(id);
    }
    let mut expected_temp_bytes = 0u64;
    for i in 0..200u64 {
        let id = next_id;
        next_id += 1;
        let size = (i + 1) * 100_000;
        expected_temp_bytes += size;
        let modified = if i < 150 {
            1_720_000_000 + i as u32
        } else {
            1_795_000_000 + i as u32
        };
        catalog.insert_link(Record {
            id,
            parent: temp_dirs[(i as usize) % temp_dirs.len()],
            reason: 0,
            directory: false,
            name: format!("temp_blob_{i:03}.tmp").encode_utf16().collect(),
            size,
            modified,
        });
    }
    let file_base = next_id + 10;
    for i in 0..1_000_000u64 {
        let parent = dir_ids[(i as usize) % dir_ids.len()];
        let size = if i < 20 {
            (5 + i) * GIB
        } else if i % 20 == 0 {
            0
        } else {
            ((i * 2654435761) % 512_000) + 128
        };
        let modified = 1_700_000_000u32 + (i % 95_000_000) as u32;
        catalog.insert_link(Record {
            id: file_base + i,
            parent,
            reason: 0,
            directory: false,
            name: format!("file_{i:07}.dat").encode_utf16().collect(),
            size,
            modified,
        });
    }
    for i in 0..500u64 {
        catalog.insert_link(Record {
            id: file_base + 100 + i,
            parent: dir_ids[(i as usize * 7) % dir_ids.len()],
            reason: 0,
            directory: false,
            name: format!("hardlink_{i:03}.dat").encode_utf16().collect(),
            size: 0,
            modified: 0,
        });
    }
    catalog.remove_unreachable();
    let index = catalog.search_index();
    let build_ms = build_start.elapsed().as_millis();
    let (_, after_priv) = current_mem_mb();
    let (files, dirs) = catalog.counts();
    assert!(files >= 1_000_000 && dirs >= 100_000);

    let t_fs = Instant::now();
    let fsizes = catalog.folder_sizes(None, &[]);
    let fs_us = t_fs.elapsed().as_micros();
    assert_eq!(
        fsizes.get(catalog.slot_of_id(25).unwrap()),
        expected_temp_bytes
    );

    let t_d1 = Instant::now();
    let d1 = index.query_filtered(
        &catalog,
        "",
        20,
        &QueryFilter {
            kind: EntryKind::Folders,
            max_depth: Some(1),
            sort: SortBy::Size,
            ..Default::default()
        },
        Some(&fsizes),
    );
    let d1_us = t_d1.elapsed().as_micros();
    assert_eq!(d1.len(), 10);

    let t_d2 = Instant::now();
    let d2 = index.query_filtered(
        &catalog,
        "",
        20,
        &QueryFilter {
            kind: EntryKind::Folders,
            max_depth: Some(2),
            sort: SortBy::Size,
            ..Default::default()
        },
        Some(&fsizes),
    );
    let d2_us = t_d2.elapsed().as_micros();
    assert_eq!(d2.len(), 20);

    let t_top50 = Instant::now();
    let top50 = index.query_filtered(
        &catalog,
        "",
        50,
        &QueryFilter {
            kind: EntryKind::Files,
            sort: SortBy::Size,
            ..Default::default()
        },
        None,
    );
    let top50_us = t_top50.elapsed().as_micros();
    assert_eq!(top50.len(), 50);
    assert_eq!(catalog.entry_meta(top50[0]).unwrap().1, 24 * GIB);

    let t_mod = Instant::now();
    let newest50 = index.query_filtered(
        &catalog,
        "",
        50,
        &QueryFilter {
            kind: EntryKind::Any,
            sort: SortBy::Modified,
            ..Default::default()
        },
        None,
    );
    let mod_us = t_mod.elapsed().as_micros();
    assert_eq!(newest50.len(), 50);

    let t_temp = Instant::now();
    let temp_old = index.query_filtered(
        &catalog,
        "",
        20,
        &QueryFilter {
            kind: EntryKind::Files,
            under: Some(25),
            modified_before: Some(1_750_000_000),
            sort: SortBy::Size,
            ..Default::default()
        },
        None,
    );
    let temp_us = t_temp.elapsed().as_micros();
    assert_eq!(temp_old.len(), 20);
    assert_eq!(catalog.entry_meta(temp_old[0]).unwrap().1, 150 * 100_000);

    let t_ex = Instant::now();
    let ex_top50 = index.query_filtered(
        &catalog,
        "",
        50,
        &QueryFilter {
            kind: EntryKind::Files,
            exclude: vec![24],
            sort: SortBy::Size,
            ..Default::default()
        },
        None,
    );
    let ex_us = t_ex.elapsed().as_micros();
    assert_eq!(ex_top50.len(), 50);

    let t_nm = Instant::now();
    let nm = index.query_filtered(
        &catalog,
        "node_modules",
        50,
        &QueryFilter {
            kind: EntryKind::Folders,
            exact: true,
            no_nested: true,
            sort: SortBy::Size,
            ..Default::default()
        },
        Some(&fsizes),
    );
    let nm_us = t_nm.elapsed().as_micros();
    assert!(!nm.is_empty());

    let delta_priv = (after_priv - base_priv).max(0.0);
    let total = files + dirs;
    eprintln!(
        "[REALISTIC 1M+100kD] items={} (files={}, dirs={}) build={}ms delta_priv={:.1}MB (~{:.0}B/item) | fs={}us d1={}us d2={}us top50={}us newest50={}us temp_old={}us excl_top50={}us nm_exact={}us",
        total,
        files,
        dirs,
        build_ms,
        delta_priv,
        (delta_priv * 1024.0 * 1024.0) / total as f64,
        fs_us,
        d1_us,
        d2_us,
        top50_us,
        mod_us,
        temp_us,
        ex_us,
        nm_us
    );
}

#[test]
#[ignore]
fn bench_steady_state_incremental_updates_and_fuzzy_1m() {
    let mut catalog = build_synthetic_catalog(1_000_000);
    let mut index = catalog.search_index();

    for i in 0..15_000u64 {
        catalog.apply(make_record(
            3_000_000 + i,
            24,
            false,
            &format!("uptime_file_{i}.log"),
            FILE_CREATE,
        ));
    }
    index.update(&mut catalog);

    let inc_start = Instant::now();
    for i in 0..500u64 {
        catalog.apply(make_record(
            3_100_000 + i,
            24,
            false,
            &format!("single_tick_{i}.txt"),
            FILE_CREATE,
        ));
        index.update(&mut catalog);
    }
    let inc_us = inc_start.elapsed().as_micros();
    assert_eq!(index.ranked_ids(&catalog, "single_tick_499", 5).len(), 1);

    let fuzzy_queries = ["bctk", "hbfp", "zzznomatch99999", "azqx999", "bcq4", "tlpx"];
    let mut fuzzy_us = Vec::with_capacity(fuzzy_queries.len() * 5);
    for _ in 0..5 {
        for &q in &fuzzy_queries {
            let t = Instant::now();
            let _ = index.fuzzy_ids(&catalog, q, 80);
            fuzzy_us.push(t.elapsed().as_micros());
        }
    }
    fuzzy_us.sort_unstable();
    eprintln!(
        "[STEADY DELTA & FUZZY 1M] 500x1_update_at_15k_delta={}us ({:.1}us/update) | fuzzy p50={}us p95={}us max={}us",
        inc_us,
        inc_us as f64 / 500.0,
        percentile(&fuzzy_us, 50),
        percentile(&fuzzy_us, 95),
        fuzzy_us.last().copied().unwrap_or(0)
    );
    assert!(
        inc_us < 100_000,
        "500 incremental single-file updates at 15k delta took too long: {inc_us}us"
    );
}
