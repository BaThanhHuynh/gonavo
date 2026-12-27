<p align="center">
  <img src="assets/logo.png" width="128" height="128" alt="Gonavo logo">
</p>

<h1 align="center">Gonavo</h1>

<p align="center">
  Find and open any app, file or folder on Windows in a few keystrokes.<br>
  A fast keyboard launcher with live NTFS search and support for USB drives, written in Rust.
</p>

<p align="center">
  <a href="https://github.com/qivarnq3g/gonavo/actions/workflows/ci.yml"><img src="https://github.com/qivarnq3g/gonavo/actions/workflows/ci.yml/badge.svg" alt="CI status"></a>
  <a href="https://github.com/qivarnq3g/gonavo/releases/latest"><img src="https://img.shields.io/github/v/release/qivarnq3g/gonavo" alt="Latest release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0-blue" alt="License: GPL-3.0"></a>
  <a href="#install"><img src="https://img.shields.io/badge/platform-Windows%2010%20%7C%2011%20x64-0078D6" alt="Platform: Windows 10 and 11, x64"></a>
</p>

<p align="center">
  <a href="https://github.com/qivarnq3g/gonavo/releases/latest">Download</a> ·
  <a href="#using-gonavo">Usage</a> ·
  <a href="#command-line">Command line</a> ·
  <a href="#keyboard-shortcuts">Shortcuts</a> ·
  <a href="#privacy">Privacy</a> ·
  <a href="docs/benchmarks.md">Benchmarks</a> ·
  <a href="CHANGELOG.md">Release notes</a>
</p>

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="https://raw.githubusercontent.com/qivarnq3g/gonavo/main/assets/modes.png">
    <img src="assets/demo.webp" width="620" alt="Animated demo: Alt+Space opens Gonavo, typing japan lists matching files, 200 * 15% returns 30, and Enter on yt lofi hip hop opens the YouTube search in the browser">
  </picture>
</p>

Press `Alt+Space` anywhere in Windows, type a few letters and press `Enter`. Gonavo searches your installed apps, files and folders on local and attached drives, your browser bookmarks and Windows settings from one box, and answers most searches in a few milliseconds.

## Highlights

- Fast file search on internal NTFS drives. A small Windows service reads the NTFS Master File Table directly and follows the USN change journal, so new, renamed and deleted files show up within a fraction of a second, with no slow rescans.
- Search USB drives, memory cards and external disks formatted as NTFS, exFAT, FAT32 or FAT. Gonavo detects mounted drives and builds a separate in-memory index in the background. Internal results can appear while a new drive is being scanned.
- Quick Switch. Press `Alt+Space` in standard Windows or WacOS Finder Open, Save or Select Folder dialogs to jump to a folder open in File Explorer or WacOS Finder, or search your indexed drives. Save dialogs keep the filename you typed.
- Forgiving search. Initials and fragments work (`vsc` finds Visual Studio Code, `ae` finds Adobe After Effects), accents are optional (`bao cao` finds "Báo cáo"), a dotted extension filters by file type (`report .pdf`), and Gonavo remembers which result you chose for each search.
- One box for everyday tasks. Calculate, convert units and number bases, look up and translate words (`dict`, `ev`, `ve`, `tr`, with offline StarDict support), open websites and folders, search YouTube, Google Maps, Wikipedia or GitHub, lock or restart the PC, drag files out, and search inside documents.
- Works from the terminal. `gonavo q` searches the same live index in about 20 to 35 ms from any terminal, with `--in <dir>` folder scoping, up to 1,000 results per drive, ASCII-safe JSON output and grep-style exit codes for scripts and automation.
- Respects Windows permissions. The service checks that your account can access each result before showing it.
- Native and light. Built with Rust on Win32, Direct2D and Windows.UI.Composition: two executables of 2.9 to 3.5 MiB (3.0 to 3.7 MB, with a 3.7 MiB installer or 1.2 MiB portable zip), no .NET or Visual C++ runtime to install, and a Liquid Glass look that falls back to plain colors and software rendering on machines without blur or a GPU.
- Speaks your language. English, Tiếng Việt, 简体中文, 日本語, Русский, 한국어, Español, Français and Deutsch, following the Windows display language by default.

## Install

Gonavo runs on 64-bit (x64) Windows 11 and Windows 10 version 1809 or later; development and testing happen on Windows 11. File search covers local volumes with a Windows drive letter formatted as NTFS, exFAT, FAT32 or FAT, and mapped network drives.

Download one edition from the [latest release](https://github.com/qivarnq3g/gonavo/releases/latest):

| Method | Edition / Source | Best for |
|---|---|---|
| Setup installer (recommended) | `Gonavo-Setup-<version>-x64.exe` | Everyday use, with instant file search running in the background from sign-in |
| PowerShell script | `install.ps1` | One-line silent install with SHA-256 verification |
| WinGet (pending final merge) | `qivarnq3g.Gonavo` ([PR #509281](https://github.com/microsoft/winget-pkgs/pull/509281)) | Standard Windows Package Manager install once the validated PR is merged |
| Scoop | `bucket/gonavo.json` (Portable) | Portable install with automatic updates and persisted `data` folder |
| Portable zip | `Gonavo-Portable-<version>-x64.zip` | Trying Gonavo, or PCs where you cannot install software |

### Installer

1. Run `Gonavo-Setup-<version>-x64.exe` and approve the administrator prompt, which Setup needs to register the indexing service.
2. Press `Alt+Space` and start typing.

Setup installs Gonavo in `C:\Program Files\Gonavo`, registers the `Gonavo` service that indexes your local drives, adds a Start menu shortcut, adds its folder to `PATH` for the [`gonavo` command](#command-line) and, unless you untick the option, starts Gonavo when you sign in to Windows. The search window itself runs without administrator rights.

To install from PowerShell instead, run the [install script](install.ps1). It downloads the latest Setup, checks its SHA-256 hash against the release's `SHA256SUMS.txt`, and runs it silently after the administrator prompt:

```powershell
irm https://raw.githubusercontent.com/qivarnq3g/gonavo/main/install.ps1 | iex
```

WinGet support (`qivarnq3g.Gonavo`) has passed Microsoft's automated validation and is awaiting final moderator merge in [`microsoft/winget-pkgs#509281`](https://github.com/microsoft/winget-pkgs/pull/509281). Once published, install with:

```powershell
winget install qivarnq3g.Gonavo
```

### Portable

Extract the zip anywhere and run `Gonavo.exe`. Settings and history stay in a `data` folder next to it, and nothing is written to `%APPDATA%`. Apps, actions, the calculator, the clipboard and web search work as a standard user. To search files without installing the service, right-click `Gonavo.exe` and choose Run as administrator.

Or install the portable edition with [Scoop](https://scoop.sh) (persisting the `data` folder across updates):

```powershell
scoop bucket add gonavo https://github.com/qivarnq3g/gonavo
scoop install gonavo/gonavo
```

### Updates

Gonavo checks GitHub Releases once a day, tells you when a new version is ready, and shows what changed in your language. Install the update from Settings > Updates or with the [`update` command](#command-line). Every download is checked against the release's `SHA256SUMS.txt` before it runs.

### Uninstall

- Installer edition: open Windows Settings > Apps > Installed apps, choose Gonavo and select Uninstall. This removes the service, the program files, the `PATH` entry and the sign-in startup entry.
- Portable edition: quit Gonavo from its tray icon and delete the folder.

## Using Gonavo

Press `Alt+Space`, type, and press `Enter` to open the top result. With an empty search box, Gonavo shows four modes:

| Mode | Shortcut | Shows |
|---|---|---|
| Applications | `Ctrl+1` | A grid of your installed apps, including Microsoft Store apps |
| Files | `Ctrl+2` | Your recently used files |
| Actions | `Ctrl+3` | Lock, sleep, restart, shut down, sign out, screenshot, Recycle Bin, Windows Settings pages and admin tools |
| Clipboard | `Ctrl+4` | Windows clipboard history, the same list as `Win+V` |

Restart, shut down, sign out and Empty Recycle Bin ask for confirmation by default (configurable in Settings > General); lock and sleep run immediately. Actions also appear in normal search results.

### What you can type

| Type | Gonavo shows |
|---|---|
| `vsc`, `chrome`, `excel` | Apps, matched by name or initials |
| `invoice`, `report .pdf`, `.docx .xlsx` | Files and folders. A dotted extension keeps only that type, and several extensions mean any of them |
| `bao cao` | Names with or without Vietnamese accents, such as "Báo cáo" |
| `in: quarterly budget` | Text inside documents, source code and Office files (`.docx`, `.xlsx`, `.pptx`). `content:`, `text:` and `nd:` work too |
| `in:D:\Projects report`, `in:"D:\My Docs"`, `in:~\Downloads` | Files and folders inside that folder only. On its own, `in:<folder>` lists the most recently modified items there. Add it to a content search (`in: budget in:D:\Docs`) to read only that folder |
| `folder:invoice`, `file: notes` | Only folders, or only files |
| `size:>100mb`, `size:<1kb`, `size:>=1gb size:<2gb` | Files by size (`1KB=1024`) |
| `modified:7d`, `modified:>30d`, `date:2026-01-05`, `modified:<2026-01-01` | Changed within the last 7 days, more than 30 days ago, on that day, or before that date |
| `200 * 15%`, `sqrt(144)`, `2 ^ 10` | The calculated result. `Enter` copies it |
| `2.5 gb to mb`, `37 c to f`, `10 km to mi` | A unit conversion |
| `0xff`, `255 to hex`, `42 to bin` | A number base conversion |
| `https://...`, `www.example.com` | The website, ready to open |
| `D:\Projects`, `%appdata%`, `~\Downloads` | The folder or file at that path |
| `yt`, `maps`, `wiki` or `gh`, then your text | A search on YouTube, Google Maps, Wikipedia (in your interface language) or GitHub, plus custom keywords configured in `sites.ini` |
| `dict`, `td`, `tr`, `define`, `ev`, `ve`, `en` or `vi`, then your text | Built-in bidirectional dictionary and translation (English <-> Vietnamese and interface language), plus offline StarDict dictionaries placed in the `dictionaries` folder. `Enter` copies the result |
| Part of a bookmark's title or address | Bookmarks from Microsoft Edge, Google Chrome, Cốc Cốc, Brave and Vivaldi, in every profile |

Searching inside files reads them only when you ask, skips Windows, program and build folders, scans recently modified files in parallel across up to 4 threads (reserving quota for personal notes and Office documents and scanning fast plain-text files before compressed Office archives), and stops at 20 matches or 2.5 seconds, so it keeps no content index in memory.

<p align="center">
  <img src="assets/calculator.png" width="32%" alt="Gonavo calculating 200 * 15% = 30">
  <img src="assets/units.png" width="32%" alt="Gonavo converting 2.5 GB to 2560 MB">
  <img src="assets/web.png" width="32%" alt="Gonavo offering a YouTube search for lofi hip hop">
</p>

Rest the mouse on a file result for a moment to preview it beside Gonavo: images and videos show their thumbnail, PDFs their first page, Word and Markdown files a picture of their first page, Excel and CSV files their first sheet as a grid, PowerPoint files their first slide, and text or source code a page with line numbers. The preview grows out of the row with the same spring motion as the rest of Gonavo, morphs to the next file as you move down the list, and follows Windows' reduced-motion and high-contrast settings.

Right-click a result, or press `Shift+F10`, for Open file location, Copy, Copy path, Run as administrator, Pin to Quick Access and Properties. Drag any file or folder result out of Gonavo to copy or attach it into File Explorer, a browser or a chat app; Gonavo hides automatically once the drag begins.

## Keyboard shortcuts

| Shortcut | Action |
|---|---|
| `Alt+Space` | Show or hide Gonavo. Change it in Settings > General |
| `Up` / `Down` | Move the selection. `Left` and `Right` also move through the app grid |
| `Enter` | Open the selected result, copy a calculator or dictionary result, or pick a file / jump to a folder in an active Open or Save dialog |
| `Ctrl+Enter` | Show the selected file, folder or app in File Explorer (or jump an active Open/Save dialog to the file's parent folder) |
| `Ctrl+Shift+Enter` | Run the selected app as administrator |
| `Ctrl+C` | Copy the selected file or folder, ready to paste into File Explorer, email or chat. Web results copy the address, and calculator or dictionary results copy the value. With text selected in the search box, copies that text |
| `Ctrl+Shift+C` | Copy the full path or web address |
| `Shift+F10` or `Menu` | Open the action menu, same as right-click |
| `Tab` | Accept the inline completion |
| `Ctrl+Backspace` | Delete the previous word |
| `Ctrl+1` to `Ctrl+4` | Switch to Applications, Files, Actions or Clipboard |
| `Ctrl+,` | Open Settings |
| `Esc` | Clear the search, go back to the modes, or hide Gonavo |

## Settings

Open Settings with `Ctrl+,` or from the tray icon.

- General: the shortcut that opens Gonavo, the interface language, the theme (Auto following Windows, Dark, or Light), the glass appearance, a continuous Glass tint slider from Clear (0%) to Tinted (100%), an optional live glass background switch for Liquid Glass (off by default), starting at Windows sign-in, and whether system actions ask for confirmation. The appearance can be Liquid Glass (the default, with convex Snell optical refraction in both Light and Dark modes), Standard Glass, or Lite, which turns blur off for longer battery life and low-end graphics.
- Search: the drives to search, web search suggestions, custom web keywords (`sites.ini`), built-in extensions (Dictionary & Translate), Quick Switch for Open & Save dialogs, and the status of the indexing service.
- Updates: automatic update checks, the newest release and its release notes.

Settings are stored in `%APPDATA%\Gonavo`, or in the `data` folder of the portable edition; custom web keywords live in `sites.ini` and offline StarDict dictionaries (`.ifo`, `.idx`, `.dict` or `.dict.dz`) go in the `dictionaries` folder next to `settings.ini`. Gonavo also adapts to Windows high-contrast themes and to every display scale.

## Privacy

Gonavo has no accounts, telemetry, analytics or crash reporting. Your file index, search history, learned choices and settings stay on your PC.

The installed service keeps a local index snapshot for each internal NTFS volume using the change journal. It contains names, file and parent IDs, sizes and modification times. File contents and search queries stay out of these snapshots. The service creates the snapshot folder under the Windows system profile with access restricted to LocalSystem and administrators. Uninstalling the service removes its snapshots.

Gonavo connects to the internet only in these cases:

| When | What is sent, and where | How to turn it off |
|---|---|---|
| Web search suggestions, on by default | After a short pause in typing, the text of a plain search is sent to Google's suggestion service (`suggestqueries.google.com`). Calculations, paths, extension filters, `in:` searches, dictionary lookups and site keywords are never sent | Settings > Search > Web search suggestions |
| Dictionary & Translate, on by default | Only when you type a dictionary prefix (`dict`, `td`, `tr`, `define`, `ev`, `ve`, `en`, `vi`) and no offline StarDict match is found in the `dictionaries` folder, the word or phrase is sent to `translate.googleapis.com` | Settings > Search > Dictionary & Translate |
| Update checks, on by default | Once a day, and when you click Check for Updates, Gonavo asks the GitHub API (`api.github.com`) for the latest release | Settings > Updates > Check for updates automatically |
| Actions you choose | Opening a web result passes its address to your default browser. Installing an update downloads it from GitHub Releases | Not needed |

Setup shows this notice before it installs and lets you turn off web suggestions, update checks or both for your Windows account. Silent installs, the PowerShell installer and built-in updates keep your current settings. You can also toggle network features from any terminal with `gonavo disable web-suggestions dictionary update-check`, and `enable` turns them back on.

Browser bookmarks are read from the local browser profile folders when the search window opens, are never sent anywhere, and both bookmarks and dictionary lookup caches are dropped from memory 15 seconds after the window closes. Update status (the last check time, the newest release found and its notes) is kept in `update.ini` next to `settings.ini`.

## Performance

Measured on one Windows 11 laptop with two NVMe SSDs (`C:` and `D:`, about 1.5 million items) in v0.2.50 (2026-12-17):

| Metric | Measurement (v0.2.50) | Scope |
|---|---|---|
| Core search latency (1,000,016 synthetic items) | `p50` 0.11 ms, `p95` 3.06 ms, `max` 4.01 ms | `tests/extreme_bench.rs` release (`n = 300`, no IPC/ACL), all below one 144 Hz frame (6.94 ms) |
| Index memory scaling | 60.2 B/item (`R^2 = 0.9998`), 56.9 MiB at 1.0M items | Includes per-file size and modification time metadata (59.6 MiB for 1.1M items with 100k folders) |
| Live service (`gonavo.exe`, `C:` + `D:`) | `0.0%` CPU, `0 B` GPU; Task Manager Memory `0.1` to `13.5 MB` after working-set trim, `65.7` to `91.6 MiB` warm working set (`107.0` to `108.0 MiB` private commit) | Trims working set (`compact_heap`) after index builds; unused index pages move to Windows standby/commit until queried |
| Search window (`gonavo-launcher.exe`, hidden idle) | `0.0%` CPU, Task Manager Memory `5.9 MiB` (`11.4` to `12.4 MiB` total working set), `0.7 MiB` shared GPU | Releases drawing surfaces, caches and GPU icons after 15 s hidden (`v0.2.49` cut post-use private commit from `106.7` to `74.7 MiB` and shared GPU from `41.7` to `3.1 MiB`) |
| Live CLI (`gonavo q`, `n = 5` median) | 32.2 ms whole-PC filename lookup, 33.7 ms top 50 largest files on `D:`, 37.7 ms recursive folder sizes on `D:`, 57.5 ms scoped `in:` content search | Includes cold process startup, named pipe IPC and per-user NTFS permission checks |

Dirty-rect partial redraws at 144 Hz (`v0.2.43` to `v0.2.44`) also cut launcher hover CPU by 75 to 80% and scroll CPU by 89% compared to `v0.2.42`.

![Core engine memory scaling and 1M-item query latency in v0.2.50](assets/bench-scale.svg)

### Historical paired comparison with Everything 1.4 (v0.2.10)

Measured earlier on 2026-12-04 on the same laptop before working-set trimming (`compact_heap`), memory compression (`v0.2.18`, `v0.2.34`) and `v0.2.49` idle surface release:

| Test | Gonavo (v0.2.10) | Everything 1.4.1.1032 |
|---|---|---|
| Search latency on the same 1.04 million item drive, median of 900 paired queries | 2.90 ms | 11.82 ms |
| Search latency, 95th percentile | 4.85 ms | 15.89 ms |
| Initial index of that drive | 1.99 s | 7.47 s |
| Warm working set right after the 900-query run | 94.7 MiB | 61.9 MiB |

![Gonavo and Everything 1.4 on the same drive: query latency, initial index time and memory](assets/bench-everything.svg)

In that v0.2.10 run, Gonavo was faster on 899 of the 900 paired queries and returned the same paths in the same order as Everything, while Everything's client process held a smaller warm working set (excluding its shared Windows service).

### Command-line search vs disk walkers

Measured on the same two-drive laptop (`C:` and `D:`, about 1.48 million files, warm OS file cache), including process startup and per-user NTFS permission checks:

| Workload | `gonavo q` (v0.2.31) | `ripgrep` | `cmd dir /s` | PowerShell `Get-ChildItem` |
|---|---|---|---|---|
| Find one file anywhere on `C:` and `D:` (`operator-contract.md`, 3 copies) | 20.2 ms (3/3) | 10.9 s (`--hidden --no-ignore`, 3/3) | 63.1 s (3/3) | 161.5 s (3/3) |
| List all `.mp4` files across `C:` and `D:` | 63.9 ms (633 files) | 44.4 s (`--hidden --no-ignore`, 636 files) | - | - |
| Find one file inside one repo (`launcher_window.rs`) | 16.9 ms (`--in .`) | 21.3 ms (same-minute pair) | 274.7 ms | 596.6 ms |

Full-disk walks also pushed free physical RAM from 4.08 GB down to 0.77 GB during the run, while `gonavo q` queries the existing in-memory index without touching the disk. The cross-drive v0.2.31 rows and the disk-walker rows were captured in separate passes on the same day, so treat cross-drive ratios as order-of-magnitude. Methods, sample sizes, same-pass baselines, the [side-by-side comparison with Listary 6.3.5](docs/benchmarks.md#7-gonavo-v0252-and-listary-63594-on-the-same-machine) and the full results are in [docs/benchmarks.md](docs/benchmarks.md).

## How it works

```mermaid
flowchart LR
    subgraph user["Your account"]
        window["Search window"]
        cli["gonavo query"]
    end
    subgraph service["Gonavo service (LocalSystem)"]
        acl["Permission check<br>as the caller"]
        mft[("NTFS Master<br>File Table")]
        usn[("USN change<br>journal")]
        index["In-memory index"]
        saved[("Local index snapshot")]
    end
    window -- "named pipe" --> acl
    cli -- "named pipe" --> acl
    acl --> index
    mft -->|first scan or rebuild| index
    saved -->|restore at startup| index
    usn -- "live changes" --> index
```

- On the first run, the service scans the Master File Table of each internal NTFS volume that has a readable change journal. On later starts it checks the saved index and replays changes from the NTFS change journal. If the snapshot is damaged or the journal no longer covers the saved position, Gonavo rescans that volume. A file with several hard links is listed under each of its names.
- Attached drives use a separate query channel and low-priority directory scans. The first scan has to finish before files appear. Gonavo refreshes the index after a batch of changes and releases it on removal. This index stays in memory. Drives connected after startup and local volumes without a readable NTFS journal use the same path. Reparse points are skipped.
- The search window and the `gonavo query` command run under your own account and send queries to the service over a named pipe. The service impersonates the caller and returns only the files that account is allowed to see.
- Mapped network drives are read by the search window under your own account with four parallel folder readers, into the same kind of in-memory index, so search, filters and ranking behave the same.
- Gonavo loads the Start menu and Windows apps folder separately from file search. Apps and calculator results can appear while the service prepares the file index. When started in the background, the launcher waits until the first time you open the search window to initialize its graphics device.
- The interface is drawn with Direct2D and DirectWrite over a Windows.UI.Composition backdrop, with a Direct3D 11 refracting glass lens for Liquid Glass on hardware GPUs. Without backdrop blur or a hardware GPU, it falls back to Composition blur, plain translucent colors and software rendering (WARP). Release builds link the C runtime statically, so no runtime needs to be installed.

Source layout, all under `src/`:

| Area | Files |
|---|---|
| File index | `ntfs.rs` (Master File Table and USN journal), `media.rs` (volume detection and background directory scans), `catalog.rs` (index, scoping, cleanup filters and name search), `fuzzy.rs` (fzf-style scoring), `pool.rs` (fixed worker pool) |
| Service and command line | `service.rs`, `broker.rs`, `pipe.rs`, `visibility.rs` (permission check), `cli.rs` (`gonavo query`) |
| Search window | `launcher_window.rs`, `launcher.rs`, `dialog.rs` (Open/Save Quick Switch), `drag.rs`, `usage.rs`, `menu.rs`, `shell.rs`, `icons.rs` |
| Built-in tools | `calc.rs`, `content.rs`, `dict.rs` (online and offline StarDict dictionary), `web.rs`, `bookmarks.rs`, `actions.rs` |
| Look | `glass.rs`, `lens.rs`, `lens.hlsl`, `frost.hlsl`, `motion.rs`, `symbols.rs`, `icon_art.rs`, `logo.rs` |
| Settings, updates and languages | `settings.rs`, `settings_window.rs`, `update.rs`, `notes.rs`, `json.rs`, `i18n.rs` |
| Entry points | `lib.rs`, `main.rs` (command line and service), `bin/gonavo-launcher.rs` (search window without a console) |

## Command line

Setup adds `C:\Program Files\Gonavo` to `PATH`, so `gonavo` works in any terminal opened after installing. Searching needs no administrator rights: the command asks the running service, which checks every result against your account's permissions, just like the search window.

### Find files from a terminal

| Command | Prints |
|---|---|
| `gonavo q report .pdf` | The best matching PDF files across all indexed drives, one path per line |
| `gonavo q --in . main.rs` | Files named `main.rs` inside the current folder |
| `gonavo q .mp4 -n 1000` | Up to 1,000 `.mp4` files per drive across the PC |
| `gonavo q --in D:\ --files --sort size -n 50 --json` | The 50 largest files on `D:` (no filename or extension needed) |
| `gonavo q --in D:\ --folders --max-depth 1 --sort size --json` | Top-level folders on `D:` ranked by recursive total size |
| `gonavo q --folders --exact node_modules --no-nested --sort size --json` | Outermost `node_modules` folders ranked by total size, skipping nested duplicates |
| `gonavo q --in D:\ --files --exclude "D:\Games" --min-size 100MB --older-than 30d --sort size` | Large files older than 30 days on `D:`, excluding `D:\Games` |
| `gonavo q --in . in: invoice .docx` | Word documents inside the current folder that contain the text |
| `gonavo q report .pdf --json` | A JSON array with size and modification time for scripts |

`q` is short for `query`. Search words need no quotes, options can go before or after them, and search words can be omitted when using `--in`, `--exclude`, `--files`, `--folders`, `--sort`, `--max-depth`, size or date filters.

| Option | Effect |
|---|---|
| `.pdf .docx` | Keep only these extensions. Several extensions mean any of them |
| `in: <text>` | Look inside documents (Office, text and source code). Best effort: scans up to 6,144 recently modified candidates across drives (with a dedicated quota for personal notes/Office and plain text scanned before compressed Office archives) or up to 4,096 files under `--in`, in parallel across up to 4 threads for up to 2.5 seconds |
| `--in <dir>` | Limit search to one local folder (supports relative paths such as `.`; filtered inside the service before applying `-n`) |
| `--exclude <dir>` | Skip a local folder and everything inside it (repeatable; excluded folders are also omitted from parent folder size totals) |
| `-n`, `--limit <N>` | Print at most N results. The default is 20 (up to 1,000 per drive) |
| `--files`, `--folders` | Print only files, or only folders (filtered inside the service) |
| `--exact` | Match the full file or folder name exactly (case- and accent-insensitive; no substring or fuzzy fallback) |
| `--no-nested` | Skip matches nested inside another matched folder (useful for `node_modules`, `target` and cache folders) |
| `--max-depth <N>` | Limit folder depth relative to `--in` (or the drive root); `1` means direct children only |
| `--min-size <size>`, `--max-size <size>` | Filter by byte size (`1KB = 1024`, e.g. `500KB`, `50MB`, `1.5GB`; applies to recursive total size for folders) |
| `--older-than <age\|date>`, `--newer-than <age\|date>` | Filter by last modification time (`12h`, `30d`, `4w`, `6mo`, `1y` or UTC `YYYY-MM-DD`) |
| `--sort <name\|size\|modified>` | Sort by relevance (`name`, default), `size` (largest first) or `modified` (newest first) |
| `--reverse` | Reverse the sort order (smallest first, oldest first, or Z-A) |
| `--json` | Print a JSON array of objects with `path`, `name`, `type` (`file` or `folder`), `size` in bytes (recursive total for folders, hard-link deduplicated), `modified` in UTC (ISO 8601) and, for `in:`, `snippet`. Characters outside ASCII are written as `\uXXXX`, so every JSON reader gets the names right |
| `--` | Treat everything after it as search words, for names that start with `-` |

Results come best match first, up to 1,000 per drive, keeping duplicate filenames and ranking cleaner paths ahead of build or cache folders. Drives excluded in Settings are skipped unless `--in` points to a folder on them. The exit status is `0` when something was found, `1` when nothing matched and `2` on an error, such as the service not running. `gonavo --help` lists everything, in English or Vietnamese to match the interface language.

Example `--json` output (non-ASCII characters escaped as `\uXXXX`):

```json
[
{"path":"D:\\reports\\B\u00e1o c\u00e1o.pdf","name":"B\u00e1o c\u00e1o.pdf","type":"file","size":482910,"modified":"2026-12-08T04:46:05Z"}
]
```

Plain output is UTF-8. PowerShell decodes the output of other programs with `[Console]::OutputEncoding`, which is a legacy code page on many PCs, so names with accents or other scripts can come out garbled when stored in a variable. Use `--json` with `ConvertFrom-Json` (`gonavo q bao cao .pdf --json | ConvertFrom-Json`), or run `[Console]::OutputEncoding = [Text.Encoding]::UTF8` first.

### Scripting and automation

`gonavo q` is built to complement, not replace, repository search tools:

- Use `gonavo q` to locate files or folders across drives, search large directory trees, list files by extension, inspect disk usage (`--sort size`, `--max-depth 1`, `--min-size`, `--older-than`, `--exclude`, `--exact --no-nested`), match Vietnamese names without accents, or look inside Office documents (`--in <dir> in: <text> .docx`).
- Keep using `ripgrep` or built-in glob and grep tools for `.gitignore`-aware path globs inside small repositories and regex content search inside source code.

The following example summarizes when to use the command in a project.

```text
To find files or folders by name, size or date across drives or large directory trees (or audit disk usage without walking the disk), run `gonavo q [words] [.ext] [--in <dir>] [--exclude <dir>] [-n N] [--files | --folders] [--exact] [--no-nested] [--max-depth N] [--min-size <size>] [--older-than <age|date>] [--sort name|size|modified] [--reverse] [--json]` instead of Get-ChildItem, dir /s, robocopy or find. It queries local file indexes, computes recursive folder sizes in `--json`, and returns up to 1,000 matches per drive; exit status 1 means nothing matched. Use built-in glob and grep tools for .gitignore-aware globs and source-code content search inside a small repository.
```

### All commands

| Command | What it does | Administrator |
|---|---|---|
| `query [words]...`, `q` | Searches through the running service as the current user by name, size or date | No |
| `launch [shortcut]` | Starts the search window, optionally with a shortcut for this run, such as `Ctrl+Shift+J` | No |
| `update` | Checks GitHub Releases, shows the release notes and installs a newer version | Setup asks when needed |
| `disable <feature>...` | Turns off `web-suggestions`, `dictionary`, `dialog-switch`, `update-check` or any combination for your account. A running search window applies the change at once | No |
| `enable <feature>...` | Turns the same features back on | No |
| `install` | Installs the service and the search window in Program Files and starts them | Yes |
| `uninstall` | Removes the service, the program files and the sign-in startup entry | Yes |
| `index D:` | Builds or refreshes the index cache of one drive | Yes |
| `search D: "<text>"` | Searches one drive directly and prints up to 20 paths | Yes |
| `--help` | Lists the commands and options | No |
| `--version` | Prints the installed version | No |

## Building from source

You need Windows 10 or 11 (x64), the current stable Rust toolchain for MSVC (`x86_64-pc-windows-msvc`), and Visual Studio Build Tools with the "Desktop development with C++" workload for the linker and the Windows SDK.

```powershell
git clone https://github.com/qivarnq3g/gonavo.git
cd gonavo
cargo build --release
```

The build produces `target\release\gonavo.exe` (command line and service) and `target\release\gonavo-launcher.exe` (the search window). Run `cargo build --release` in a regular (non-administrator) terminal first so build outputs in `target\` stay owned by your account, then run `.\target\release\gonavo.exe install` in PowerShell as administrator. To try the search window without installing, run `cargo run --release -- launch`.

Before you open a pull request, run the same checks as CI:

```powershell
cargo fmt --all -- --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
```

Pushing a version tag starts the [release workflow](.github/workflows/release.yml). It runs the tests, builds the Inno Setup installer and the portable zip, writes `SHA256SUMS.txt`, and publishes the notes for that version from [CHANGELOG.md](CHANGELOG.md), which is written in all nine interface languages.

## Troubleshooting

### Windows says "Windows protected your PC"

Releases are not code-signed yet (see [Code signing policy](#code-signing-policy)), so Microsoft Defender SmartScreen may warn about an unknown publisher. Compare the file's hash with the line for that file in `SHA256SUMS.txt` from the same release:

```powershell
Get-FileHash .\Gonavo-Setup-*-x64.exe -Algorithm SHA256
```

If the hashes match, select More info, then Run anyway.

### `Alt+Space` does not open Gonavo

Another app already uses the shortcut; PowerToys Run, for example, uses `Alt+Space` by default. Gonavo then shows a message and opens Settings, where you can pick another shortcut under General.

### A file does not show up

- The installer edition finds files through the `Gonavo` service. Settings > Search shows whether it is running; if it is stopped, start Gonavo in the Services app.
- Check that the drive is unlocked, has a drive letter, uses NTFS, exFAT, FAT32 or FAT, and is enabled in Settings > Search. Allow time for the first scan after plugging it in. Phones connected through MTP are unsupported.
- Mapped network drives are read by the search window after its first search and refreshed at most every 5 minutes. Only the first 400,000 items of each network drive are searched. Network shares without a drive letter are not searched.
- The portable edition searches files only while `Gonavo.exe` runs as administrator.
- Files that your account is not allowed to see are left out on purpose.

## Code signing policy

Free code signing provided by [SignPath.io](https://about.signpath.io), certificate by [SignPath Foundation](https://signpath.org).

- Committers and reviewers: [Hoàng Việt Quang](https://github.com/qivarnq3g)
- Approvers: [Hoàng Việt Quang](https://github.com/qivarnq3g)
- Privacy policy: see [Privacy](#privacy)

Release binaries are built only by the [release workflow](.github/workflows/release.yml) from this public repository, and every release is published with SHA-256 checksums. Once signing is active, each release is signed only after manual approval. Current releases are not code-signed yet; we plan to reapply to SignPath Foundation once the project meets its public visibility threshold.

## Support

- Report bugs and request features in [GitHub Issues](https://github.com/qivarnq3g/gonavo/issues).
- Without a GitHub account, send feedback on [Facebook](https://www.facebook.com/qivarn) or by email to [qivarnq3g@gmail.com](mailto:qivarnq3g@gmail.com).
- Gonavo is made by [Hoàng Việt Quang (@qivarnq3g)](https://github.com/qivarnq3g).

## License

Gonavo is free software under the [GNU General Public License v3.0](LICENSE) (`GPL-3.0-only`). You may use, study, change and share it. If you distribute a modified version, it must stay under GPL-3.0 and keep the copyright notice: Copyright (c) 2026 Hoàng Việt Quang (qivarnq3g).

The Liquid Glass shader optics in `src/lens.rs` and `src/lens.hlsl` are adapted from [bilalgursen/liquid-glass](https://github.com/bilalgursen/liquid-glass) (MIT License, Copyright (c) 2026 Bilal Abdullah Gürşen).
