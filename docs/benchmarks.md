# Gonavo benchmarks

This page holds the measurements behind the [performance summary](../README.md#performance) in the README. Each section states its scope, the Gonavo version and the sample size. Compare numbers only within one table, because the sections used different builds, workloads and machine load.

## Test machine

Windows 11 Pro x64 (build 26300), Intel Core i5-12450HX, 11.8 GB RAM, NVIDIA GeForce RTX 3050 Laptop GPU, and two NVMe SSDs formatted as NTFS (`C:` with 225.6 GB used, `D:` with 192.9 GB used).

Release builds use `lto = "thin"`, `codegen-units = 1`, `strip = "symbols"` and a statically linked C runtime (`+crt-static`).

## 1. Gonavo and Everything on the same drive

Measured on 2026-12-04 and published with v0.2.10; not repeated since. Both tools ran at the same time against the same live NTFS volume (`D:`, about 1.04 million items), in 3 runs of 300 interleaved paired queries (`n = 900`, 15 query patterns shuffled in each round). Timing covers the client request through result retrieval, with no process start and no drawing. Everything 1.4.1.1032 was queried through its official SDK with size and date indexing turned off. Gonavo applied its per-user NTFS permission check to every query. Percentiles use the nearest-rank method `sorted[ceil(p * n) - 1]`.

![Paired benchmark of Gonavo and Everything 1.4](../assets/bench-everything.svg)

| Metric | Scope and sample | Gonavo | Everything 1.4.1.1032 | Notes |
|---|---|---|---|---|
| Query latency, median | Median of 3 runs, `n = 900` paired queries | 2.90 ms | 11.82 ms | Same paths in the same order on 900 of 900 pairs |
| Query latency, 95th percentile | Median of 3 runs, `n = 900` paired queries | 4.85 ms | 15.89 ms | Gonavo faster on 899 of 900 pairs |
| Initial index ready | One observation (`n = 1`), warm OS cache | 1.99 s | 7.47 s | Fresh MFT scan of about 1.04 million items |
| Process memory (working set) | Median of 10 idle samples | 94.7 MiB | 61.9 MiB | The Everything figure counts its client process only, not its shared service |

## 2. Search engine scaling and stress

In-process `Catalog` and `SearchIndex` benchmarks from [`tests/extreme_bench.rs`](../tests/extreme_bench.rs), on synthetic corpora that include realistic system and build noise folders (`WinSxS`, `node_modules`, `.cargo`, `target/.fingerprint`). They exclude IPC and permission checks. Percentiles use the nearest-rank method `sorted[floor(p * n)]`.

### v0.2.50 (2026-12-17)

Single release run (`cargo test --release --locked --test extreme_bench -- --ignored --nocapture --test-threads=1`). Compared with the pre-v0.2.27 baseline below, v0.2.50 stores per-file size (`u32` + overflow table for files >= 4 GiB), modification timestamp (`u32`), 1,024-bit block trigram masks (`grams`), 64-bit block character masks (`chars`), and runs queries on a fixed worker pool (`src/pool.rs`).

![Memory scaling and query latency on one million items](../assets/bench-scale.svg)

| Benchmark | Sample or workload | Result |
|---|---|---|
| Memory scaling | 100k, 300k, 600k and 1.0M items | 5.4 MiB (217 ms, ~57 B/item), 16.6 MiB (688 ms, ~58 B/item), 34.6 MiB (1,575 ms, ~61 B/item), 56.9 MiB (2,557 ms, ~60 B/item); OLS fit 60.2 B/item (`R^2 = 0.9998`) |
| Query latency on 1,000,016 items | `n = 300` (20 rounds of 15 patterns) | p50 0.11 ms (107 us), p95 3.06 ms, p99 3.49 ms, max 4.01 ms, all below one 144 Hz frame (6.94 ms) |
| USN update storm | 20,000 events (8k create, 6k rename, 6k delete) | 30 ms including `SearchIndex::update` |
| Disk cleanup queries (1M items) | Top 50 files by size, recursive folder sizes, depth-1 folders, exact `--no-nested` | `top50_files` 3.17 ms, `folder_sizes` 10.08 ms, `top_dirs_d1` 0.02 ms (20 us), `exact_no_nested` 0.08 ms (76 us) |
| Realistic tree (1.1M items: 1,000,700 files + 100,020 dirs) | Build, private memory and cleanup queries | Build 1,861 ms, delta private 59.6 MiB (~57 B/item); `folder_sizes` 22.28 ms, `d1` 1.92 ms, `d2` 1.21 ms, `top50` 1.83 ms, `newest50` 6.13 ms, `temp_old` 14.10 ms, `excl_top50` 2.85 ms, `nm_exact` 0.38 ms |
| Steady-state incremental updates and fuzzy (1M items) | 500 single-file updates at 15k dirty delta; fuzzy queries | 784 us total (1.6 us/update); fuzzy p50 0.47 ms, p95 10.77 ms, max 11.68 ms |
| Parallel reads, 16 threads | `n = 1,600` concurrent queries on 250k items | 164 ms wall time (9,756 queries per second); p50 0.56 ms, p95 8.00 ms, p99 10.04 ms |
| Index snapshot on disk (`GONAVO03`, with size and modified) | 250,000 items written, read back and counted | 16.0 MiB (about 67 bytes per item); write 197 ms, read 114 ms |
| Input fuzzing | 10,000 random inputs for each of 7 parsers (about 70k calls) | 106 ms in total, no panics, no hangs |
| Leak check under churn | 50 cycles of 3,000 USN operations (150,000 changes) | 148 ms in total; baseline `(50004, 12)` preserved exactly, no leaked slots |

### Historical pre-v0.2.27 baseline

Before size/date metadata and block masks were added, the median of three release runs gave 49.8 bytes per item (`R^2 = 0.9995`, 47.3 MB at 1.0M items) and `p50` 1.16 ms / `p95` 5.53 ms / `max` 6.81 ms on 1,000,016 items. Adding the 2-byte-per-item `grams` mask in v0.2.27 brought the alternating 3-run OLS fit from 49.1 B/item (v0.2.26) to 52.4 B/item (v0.2.27).

## 3. Installed service on live drives

### v0.2.27

Measured on 2026-12-07 on the same machine against the installed `Gonavo` Windows service indexing `C:` and `D:` live, with the client and patterns of the v0.2.18 test below: a persistent named pipe client (no process start), the per-user NTFS permission check included, 24 query patterns shuffled in each round, and nearest-rank percentiles `sorted[ceil(p * n) - 1]`. v0.2.26 was measured the same day, just before the in-app update to v0.2.27. Each pattern returned the same number of results in both versions.

| Test | Sample | v0.2.26 | v0.2.27 |
|---|---|---|---|
| Service query latency, median | `n = 1,440` (3 runs of 20 rounds of 24 patterns), all succeeded | 9.6 ms | 3.2 ms |
| Service query latency, 95th percentile | Same queries | 30.1 ms | 10.3 ms |
| One letter (`a`, `e`, `s`, `m`), median | `n = 240` | 8.1 ms | 3.4 ms |
| Short words (`co`, `src`, `lib`, `doc`), median | `n = 240` | 12.1 ms | 3.5 ms |
| Whole names (`cargo.toml`, `readme`, `config`, `main`, `notepad`, `explorer.exe`), median | `n = 360` | 9.1 ms | 2.6 ms |
| Extension filters (`*.pdf`, `*.rs`, `report *.docx`, `.png icon`), median | `n = 240` | 10.0 ms | 2.9 ms |
| Vietnamese (`báo cáo`, `tài liệu`, `hình ảnh`), median | `n = 180` | 5.6 ms | 1.4 ms |
| Fuzzy fallback (`crgotml`, `gnvsrvc`, `zzqxv`), median | `n = 180` | 27.0 ms | 9.8 ms |

v0.2.27 closes the directory handles used by the permission check after it sends the answer, so a client that connects again at once waits for that cleanup. In these back-to-back runs, the median time to open the pipe was about 0.14 ms after every pattern in v0.2.26, and between 0.16 ms (after Vietnamese patterns) and 0.49 ms (after short words) in v0.2.27; the latencies above include it. With pauses of 30 to 600 ms between queries, as between keystrokes, the median connection time in v0.2.27 was 0.12 to 0.18 ms (two patterns, `n = 10` for each pause and pattern). Read ten times at one-second intervals while the service was idle after these runs, its working set was 88.2 MiB and its private memory 110.2 MiB in every sample. The number of indexed items was not recorded, so these figures are not comparable with the v0.2.18 row below, which was read right after the index build.

### v0.2.18

Measured against the installed `Gonavo` Windows service indexing `C:` and `D:` live (1.64 million items). Query timing uses a persistent named pipe client (no process start) and includes the per-user NTFS permission check. 24 query patterns are shuffled in each round, and percentiles use the nearest-rank method `sorted[ceil(p * n) - 1]`.

| Test | Sample or condition | Result |
|---|---|---|
| Service query latency | `n = 1,440` (3 runs of 20 rounds of 24 patterns) | 1,440 of 1,440 succeeded; p50 5.0 ms, p95 14.9 ms |
| Same index build before the scheduling fix | `n = 1,440`, same day and machine | p50 17.6 ms, p95 55.6 ms; Windows ran the service threads on efficiency cores until the service requested high quality of service (HighQoS) |
| Service memory after the index build | Idle service after startup | Private 100.5 MiB (v0.2.17: 190.6 MiB), working set 68.5 MiB |
| Executable sizes | Release builds with `+crt-static` | `gonavo.exe` 2.15 MB, `gonavo-launcher.exe` 2.03 MB |

### v0.2.9

End-to-end tests in which each command-line query timing includes starting `gonavo.exe`, the named pipe round trip and the per-user NTFS permission check.

![Live stress test and 97 percent RAM pressure test](../assets/bench-stress.svg)

| Test | Sample or condition | Result |
|---|---|---|
| Executable sizes | Release builds with `+crt-static` | `gonavo.exe` 1.61 MB, `gonavo-launcher.exe` 1.37 MB, no `VCRUNTIME140.dll` imports |
| Baseline query latency | `n = 30`, normal load (about 86% RAM in use) | 30 of 30 succeeded; p50 39 ms, p95 87 ms, max 88 ms |
| Sustained sequential burst | `n = 300`, 20 mixed patterns | 300 of 300 succeeded; p50 41 ms, p95 86 ms, p99 119 ms, max 218 ms |
| Concurrent clients | 20 parallel workers with 10 queries each (`n = 200`) | 200 of 200 succeeded, no broken pipes |
| 97% RAM in use and 4 threads of CPU load | `n = 50` with 356 MB of physical memory free | 50 of 50 succeeded; p50 75 ms, p95 134 ms, max 155 ms |
| Memory after a repeated burst | Second `n = 100` burst on a warm service | Working set 142.8 MB before and after, private 208.6 MB before and after, 135 handles before and after |
| Hard memory cap (Windows job object) | `JOB_OBJECT_LIMIT_PROCESS_MEMORY` | `gonavo query` passes with a 4 MB cap (40 ms); the 100k stress suite passes with a 16 MB cap (167 ms) |
| Live USN propagation on `D:` | One probe each for create, rename and delete, then a command-line query | Delete 48 ms, create 54 ms, rename 71 ms |

## 4. Command-line search vs disk walkers

Measured on 2026-12-08 on the same laptop (`C:` and `D:`, 1,484,913 files listed by `rg --files --hidden --no-ignore C:\ D:\` in a 204.5 s warmup pass). All timings are end-to-end wall clock from Python `subprocess.run` (or PowerShell `Stopwatch` for `Get-ChildItem`), including process startup and, for Gonavo, per-user NTFS permission checks.

### Same-pass disk-walker baseline (v0.2.30)

Captured sequentially right after the warmup pass. Free physical memory dropped from 4.08 GB before the run to 0.77 GB after the full-drive scans warmed the OS file cache. In v0.2.30, `gonavo q` still shared the search window's ranking caps (max 2 duplicate names and 20 results total).

| Scenario | Method | Sample | Median | Matches |
|---|---|---|---|---|
| Whole PC: `operator-contract.md` (3 copies on disk) | `gonavo q` (v0.2.30) | `n = 5` | 26.6 ms | 2 |
| Same | `rg --files --hidden --no-ignore -g` | `n = 1` | 10,922.9 ms | 3 |
| Same | `rg --files -g` (default ignore/hidden rules) | `n = 1` | 31,943.2 ms | 1 |
| Same | `cmd /c dir /s /b /a` | `n = 1` | 63,137.8 ms | 3 |
| Same | GNU `find /c /d -iname` | `n = 1` | 99,833.1 ms | 2 (re-run: 98.0 s, 3) |
| Same | PowerShell `Get-ChildItem -Recurse -Force -Filter` | `n = 1` | 161,471.6 ms | 3 |
| Single repo (`D:\Projects\gonavo`): `launcher_window.rs` | `gonavo q` (v0.2.30) | `n = 5` | 26.3 ms | 1 |
| Same | `rg --files -g` | `n = 5` | 35.7 ms | 1 |
| Same | `cmd /c dir /s /b /a` | `n = 3` | 274.7 ms | 1 |
| Same | PowerShell `Get-ChildItem -Recurse -Force -Filter` | `n = 3` | 596.6 ms | 1 |
| Same | GNU `find` | `n = 3` | 715.3 ms | 1 |
| Whole PC: `*.mp4` | `gonavo q .mp4 -n 1000` (v0.2.30) | `n = 3` | 33.3 ms | 20 |
| Same | `rg --files --hidden --no-ignore -g *.mp4` | `n = 1` | 44,446.9 ms | 636 |

An empty `powershell -NoProfile -ExecutionPolicy Bypass -File` invocation alone took a median of 171.6 ms (`n = 5`).

### v0.2.31 live CLI measurements

Measured on the same day after installing v0.2.31 (which decoupled CLI ranking from the search window, raised the limit to 1,000 per drive and added server-side `--in` and `--files`/`--folders` filtering):

| Command | Sample | Median | Matches |
|---|---|---|---|
| `gonavo q operator-contract.md -n 50` | `n = 5` | 20.2 ms | 3 (all copies) |
| `gonavo q --folders agentconfig -n 50` | `n = 5` | 24.1 ms | 50 |
| `gonavo q .mp4 -n 1000` | `n = 5` | 63.9 ms | 633 across `C:` and `D:` |
| `gonavo q --in . HEAD` (in `D:\Projects\gonavo`) | `n = 5` | 30.1 ms | 20 (`.git\HEAD` first) |
| `gonavo q --in . in: ranked_with .rs` | `n = 3` | 40.1 ms | 6 |
| `gonavo q bao cao .pdf --json` | `n = 5` | 19.3 ms | 2 (accent-insensitive, ASCII JSON) |

Same-minute paired comparison inside `D:\Projects\gonavo` (`n = 5` each, v0.2.31 vs `ripgrep`):

| Query | `gonavo q --in .` | `ripgrep --files` | Notes |
|---|---|---|---|
| `launcher_window.rs` | 16.9 ms (1) | 21.3 ms (1) | Same file |
| `main.rs` | 19.0 ms (4) | 30.1 ms (1) | `gonavo` includes gitignored `target/` paths ranked after `src\main.rs` |
| `.rs` (`-n 100` / `-g *.rs`) | 16.8 ms (44) | 24.3 ms (37) | `gonavo` includes gitignored `.rs` files |

## 5. v0.2.50 live CLI, release sizes and idle resources

Measured on 2026-12-17 on the same Windows 11 laptop against the installed `v0.2.50` release (`Gonavo` service indexing `C:` and `D:` live).

### Release sizes

| Artifact | Exact size | Human size |
|---|---:|---:|
| `gonavo.exe` (CLI and service, `+crt-static`) | 3,691,520 bytes | 3.52 MiB (3.69 MB) |
| `gonavo-launcher.exe` (search window, `+crt-static`) | 3,041,792 bytes | 2.90 MiB (3.04 MB) |
| `Gonavo-Setup-v0.2.50-x64.exe` (Inno Setup installer) | 3,886,749 bytes | 3.71 MiB (3.89 MB) |
| `Gonavo-Portable-v0.2.50-x64.zip` (portable archive) | 1,301,217 bytes | 1.24 MiB (1.30 MB) |

### Live CLI queries (`n = 5` after 1 warmup, end-to-end wall clock)

| Command | Median | Min / Max | Output |
|---|---:|---:|---|
| `gonavo q operator-contract.md -n 50` | 32.2 ms | 28.2 / 41.3 ms | 3 copies across `C:` and `D:` |
| `gonavo q .mp4 -n 1000` | 84.8 ms | 74.8 / 90.3 ms | 585 files across `C:` and `D:` |
| `gonavo q --in . launcher_window.rs` | 33.9 ms | 31.5 / 40.6 ms | 1 file |
| `gonavo q --in . .rs -n 100` | 32.9 ms | 31.0 / 42.4 ms | 49 files |
| `gonavo q bao cao .pdf --json` | 33.5 ms | 27.5 / 35.8 ms | 2 accented matches in ASCII JSON |
| `gonavo q --in D:\ --files --sort size -n 50` | 33.7 ms | 25.5 / 35.8 ms | 50 largest files on `D:` |
| `gonavo q --in D:\ --folders --max-depth 1 --sort size` | 37.7 ms | 34.9 / 43.0 ms | 18 top-level folders (recursive hard-link-deduplicated sizes) |
| `gonavo q --in . in: Liquid Glass` | 57.5 ms | 53.6 / 63.2 ms | 8 files inside the repository |
| `gonavo q in: liquid glass` (unscoped global) | 537.4 ms | 470.2 / 544.7 ms | 20 files across `C:` and `D:` |

### Idle process resources

Measured on 2026-12-17 (3-second CPU delta) for the installed `v0.2.50` processes, together with the paired `v0.2.48` vs `v0.2.49` 18-second idle-trim check captured earlier the same day after opening and hiding the search window. Windows Task Manager's Memory column reports active private working set (`Working Set - Private`), which drops sharply when `compact_heap()` (service) or `trim_idle_memory()` (launcher) trims unused pages to Windows standby memory, while `Private Commit` reflects the full reserved index and process memory:

| Process and condition | Idle CPU (3 s) | Task Manager Memory (`WS - Private`) | Total Working Set | Private Commit | Shared GPU | Dedicated GPU | Handles |
|---|---:|---:|---:|---:|---:|---:|---:|
| `gonavo.exe` (`v0.2.50` service, after `compact_heap` idle trim / light queries) | 0.0% | 0.1 to 13.5 MB | - | ~107 MiB | 0 B | 0 B | 148 |
| `gonavo.exe` (`v0.2.50` service, warm right after full CLI pass) | 0.0% | 72.9 to 80.6 MiB | 75.1 to 91.6 MiB | 107.0 to 108.0 MiB | 0 B | 0 B | 148 |
| `gonavo.exe` (`v0.2.50` service, settled idle without re-trim) | 0.0% | - | 65.7 MiB | 107.6 MiB | 0 B | 0 B | 148 |
| `gonavo-launcher.exe` (`v0.2.50`, hidden settled idle) | 0.0% | 5.9 MiB (30.4 to 40.2 MiB right after open/hide) | 11.4 to 12.4 MiB | 101.8 to 107.4 MiB | 0.7 MiB | 25.6 MiB | 958 |
| `gonavo-launcher.exe` (`v0.2.48`, 18 s after hide, before lazy surfaces) | 0.0% | - | 162.4 MiB peak | 106.7 MiB | 41.7 MiB | - | 789 |
| `gonavo-launcher.exe` (`v0.2.49`, 18 s after hide, after lazy surfaces and idle release) | 0.0% | - | 75.5 MiB peak | 74.7 MiB | 3.1 MiB | 17.9 MiB | 556 |

## 6. Launcher UI at 144 Hz (v0.2.42 vs v0.2.43/v0.2.44)

Measured on 2026-12-16 on the same Windows 11 laptop (96 DPI, `568x615` window, 144 Hz display, Light Liquid Glass on hardware GPU) comparing `gonavo-launcher.exe` before and after dirty-rect partial redraws and Direct2D/DirectWrite caching. CPU is summed across all process threads and expressed as a percentage of one CPU core.

| Scenario | v0.2.42 | v0.2.43 / v0.2.44 | Reduction |
|---|---:|---:|---:|
| Hidden idle (2 s) | 0.0% (WS 64.1 MiB) | 0.0% (WS 65.1 MiB) | Kept at 0.0% |
| Open and settle (1 s) | 71.8% (WS 174.7 MiB) | 30.4% (WS 91.8 MiB) | -57% CPU, -47% WS |
| Static open with caret blink (2 s) | 3.1% to 56.7% | 0.0% | Near 0% |
| Typing `Cargo.toml` (1.5 s) | 112.7% (WS 211.0 MiB) | 40.8% (WS 116.9 MiB) | -63% CPU, -45% WS |
| Static open with results (2 s) | 1.6% to 20.2% | 0.0% | -100% |
| Continuous hover across rows (2 s) | 81.0% to 106.5% | 20.5% | -75% to -80% |
| Settle after hover (2 s) | 13.3% | 0.8% | -94% |
| Scrolling list (1.5 s) | 34.0% | 4.0% | -89% |

## 7. Gonavo v0.2.52 and Listary 6.3.5.94 on the same machine

Measured on 2026-12-17 on the same Windows 11 laptop (`C:` and `D:` NTFS drives) with both tools installed and indexing the same drives concurrently. Listary `6.3.5.94` (Free edition, official installer `Listary.exe`, SHA-256 `c62249e0d4d49bd3f062d55635cf6a3ab089ea8ee7f6c03947f6febfafaa0288`) was allowed to finish its full initial NTFS index and settle before taking two idle snapshots 15 seconds apart, then both launchers were opened and queried with the same live test queries (`README.md`, `bao cao`, `de cuong`, `tieu luan`, `200 * 15%`, `2.5 gb to mb`) to capture active metrics. Memory figures come from Windows Performance Counters (`Working Set - Private`, which matches Task Manager's Memory column, plus `GPU Process Memory`) and `Get-Process` (`WorkingSet64`, `PrivateMemorySize64`), divided by `1,048,576` (`MiB`).

### Footprint and memory (idle vs active)

| Metric | Gonavo v0.2.52 | Listary 6.3.5.94 (Free) | Notes |
|---|---|---|---|
| Architecture and UI stack | Pure Rust, Win32, Direct2D, Direct3D 11 | .NET Framework 4 (WPF) UI + Rust engine (`listary_engine.DLL`) | Verified from loaded process modules |
| Background processes | 2 (`gonavo`, `gonavo-launcher`) | 4 (`Listary`, `Listary.Service`, `ListaryHookHost32`, `ListaryHookHost64`) | Listary runs 32-bit and 64-bit hook hosts for dialog integration |
| Installer size | 3.73 MiB (3,906,754 bytes) | 12.32 MiB (12,914,736 bytes) | Both use Inno Setup |
| Installed folder (`Program Files`) | 11.70 MiB (7 files; 2 main EXEs are 6.54 MiB) | 42.46 MiB (190 files) | Both totals include `unins000.exe` |
| User-profile index on disk | Stored in service cache (`LocalSystem`) | 103.06 MiB (`%APPDATA%\Listary`, RocksDB) | Measured right after initial index completed |
| Idle Task Manager Memory (`WS - Private`) | 0.99 to 1.45 MiB | 56.09 to 66.44 MiB | Two settled idle snapshots 15 s apart (`gonavo` trimmed to 0.00 MiB) |
| Idle Total Working Set | 8.77 to 9.23 MiB | 220.15 to 224.69 MiB | Sum across all processes of each app |
| Idle Private Commit | 222.50 to 222.53 MiB | 403.63 to 403.71 MiB | Full reserved private memory across all processes |
| Active Task Manager Memory (`WS - Private`) | 65.21 MiB (`gonavo` 34.50 + `launcher` 30.71) | 301.00 MiB (`Listary` 299.26 + service/hooks 1.74) | Captured while launcher window was open right after live queries |
| Active Total Working Set | 88.02 MiB | 487.06 MiB | Same active snapshot |
| Active Private Commit | 232.38 MiB | 452.64 MiB | Same active snapshot |
| Active Shared GPU Memory | 54.37 MiB (Liquid Glass D3D11) | 109.70 MiB (WPF) | 0 B Dedicated GPU reported on both in this run |
| Active Handles / Threads | 1,137 handles / 26 threads | 2,579 handles / 84+ threads | Sum across all processes |

### Feature comparison (directly tested)

| Area | Gonavo v0.2.52 | Listary 6.3.5.94 (Free) |
|---|---|---|
| Open/Save file dialog integration (Quick Switch) | Not implemented in v0.2.52 (added in v0.2.53 via on-demand Win32/COM, with zero DLL injection or hook hosts) | Built-in via 32/64-bit hooks, plus plugins for Files, OneCommander, WinRAR and WPS |
| Dedicated file search window with date filters | Not implemented (results stay in the launcher bar) | Built-in `File Search` window with category tabs and date ranges (`Last 1/7/30/365 days`) |
| Vietnamese accent-insensitive search | Matches both regular diacritics and `đ`/`Đ` (`de cuong` finds `Đề cương`, including NFD filenames) | Matches regular diacritics (`tieu luan` finds `tiểu luận`), but missed `đ`/`Đ` (`de cuong` did not match `Đề cương` files) |
| Built-in calculator and conversions | Arithmetic, percentages (`200 * 15% = 30`), unit conversions (`2.5 gb to mb`) and base conversions (`0xff`) | Basic arithmetic (`200*0.15 = 30`); `200 * 15%` and `2.5 gb to mb` returned no results |
| Dictionary, content search and CLI | Built-in dictionary (`dict`/`ev`/`ve` + offline StarDict), on-demand file content search (`in:`) and `gonavo q` CLI | No built-in dictionary; `Listary.exe --help` exposes startup/logging flags only, with no CLI search |
| License, Dark theme and commercial use | Open source (`GPL-3.0-only`), free for personal and commercial use, Auto/Light/Dark themes included | Proprietary; Free edition is personal-use only, while Dark theme, commercial use, network drive indexing, custom filters and custom actions require Listary Pro (`$19.95`) |

## Reproduce

Run the engine stress suite and regenerate the charts from a PowerShell prompt in the repository root:

```powershell
cargo test --release --test extreme_bench -- --ignored --nocapture --test-threads=1
python scripts/plot_benchmarks.py
```
