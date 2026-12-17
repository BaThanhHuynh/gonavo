use gonavo::catalog::Catalog;
use gonavo::cli::{self, say};
use gonavo::ntfs::Volume;
use gonavo::{broker, launcher, launcher_window, service, update};
use std::env;
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

const VERSION: &str = concat!("Gonavo ", env!("CARGO_PKG_VERSION"));
fn main() -> ExitCode {
    let mut args = env::args_os().skip(1);
    let Some(command) = args.next() else {
        println!("{}", cli::help());
        return ExitCode::SUCCESS;
    };
    let rest: Vec<_> = args.collect();
    if matches!(command.to_str(), Some("--help" | "-h" | "help" | "/?")) {
        println!("{}", cli::help());
        return ExitCode::SUCCESS;
    }
    if command == "--version" && rest.is_empty() {
        println!("{VERSION}");
        return ExitCode::SUCCESS;
    }
    let Some(command) = command.to_str() else {
        return usage();
    };
    if matches!(command, "query" | "q") {
        return cli::query(&rest);
    }
    let outcome = match (command, rest.len()) {
        ("install", 0) => service::install(),
        ("install", 1) if rest[0] == "--service-only" => service::install_service_only(),
        ("uninstall", 0) => service::uninstall(),
        ("uninstall", 1) if rest[0] == "--service-only" => service::uninstall_service_only(),
        ("update", 0) => match update::check() {
            Ok(update::CheckOutcome::UpToDate { latest }) => {
                println!(
                    "Gonavo {} is up to date (latest: v{}).",
                    update::CURRENT_VERSION,
                    latest
                );
                Ok(())
            }
            Ok(update::CheckOutcome::Available(release)) => {
                println!(
                    "Updating Gonavo {} -> v{}...",
                    update::CURRENT_VERSION,
                    release.version
                );
                let lang = gonavo::settings::Settings::load().resolved_language();
                let notes = gonavo::notes::for_language(&release.notes, lang);
                if !notes.summary.is_empty() {
                    println!("\n{}", notes.summary);
                }
                for detail in &notes.details {
                    println!("  - {detail}");
                }
                update::install_release(&release)
            }
            Err(error) => Err(error),
        },
        ("enable" | "disable", 1..) => {
            let mut settings = gonavo::settings::Settings::load();
            for name in &rest {
                let known = name
                    .to_str()
                    .is_some_and(|name| settings.set_feature(name, command == "enable"));
                if !known {
                    eprintln!(
                        "{} {}. {}",
                        say("Không có tính năng", "Unknown feature"),
                        name.to_string_lossy(),
                        say(
                            "Dùng web-suggestions, dictionary, dialog-switch hoặc update-check.",
                            "Use web-suggestions, dictionary, dialog-switch or update-check.",
                        )
                    );
                    return ExitCode::from(2);
                }
            }
            settings
                .save()
                .map(|()| launcher_window::notify_settings_changed())
        }
        ("service", 0) => service::run(),
        ("broker", 0) => broker::serve(true),
        ("launch", 0 | 1) => {
            let hotkey = match rest.first() {
                Some(argument) => match argument.to_str().and_then(launcher::Hotkey::parse) {
                    Some(hotkey) => Some(hotkey),
                    None => {
                        eprintln!(
                            "{}",
                            say(
                                "Phím tắt cần Ctrl hoặc Alt, có thể thêm Shift, và một chữ cái, chữ số hoặc Space.",
                                "A shortcut needs Ctrl or Alt, optionally Shift, and a letter, a digit or Space."
                            )
                        );
                        return ExitCode::from(2);
                    }
                },
                None => None,
            };
            launcher_window::run(hotkey, true)
        }
        ("index" | "measure", 1) | ("search", 2) => {
            let Some(drive) = rest[0].to_str().and_then(parse_drive) else {
                eprintln!(
                    "{}",
                    say(
                        "Chỉ định ổ đĩa bằng một ký tự ổ và dấu hai chấm, ví dụ D:.",
                        "Name a drive by its letter and a colon, for example D:."
                    )
                );
                return ExitCode::from(2);
            };
            let query = if command == "search" {
                let Some(query) = rest[1].to_str().filter(|term| !term.trim().is_empty()) else {
                    eprintln!(
                        "{}",
                        say(
                            "Nhập tên tệp hoặc thư mục cần tìm.",
                            "Type a file or folder name to find."
                        )
                    );
                    return ExitCode::from(2);
                };
                query
            } else {
                ""
            };
            return match run(command, &drive, query) {
                Ok(()) => ExitCode::SUCCESS,
                Err(error) => {
                    match error.raw_os_error() {
                        Some(5) => eprintln!(
                            "{} {error}",
                            say(
                                "Không có quyền truy cập. Hãy chạy PowerShell bằng quyền quản trị.",
                                "Access denied. Run PowerShell as administrator."
                            )
                        ),
                        Some(1178 | 1179) => {
                            eprintln!(
                                "{} {drive}. {error}",
                                say(
                                    "Không đọc được nhật ký thay đổi NTFS trên ổ",
                                    "Cannot read the NTFS change journal on drive"
                                )
                            )
                        }
                        _ => eprintln!("{} {drive}. {error}", say("Lỗi trên ổ", "Error on drive")),
                    }
                    ExitCode::FAILURE
                }
            };
        }
        _ => return usage(),
    };
    match outcome {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn usage() -> ExitCode {
    eprintln!(
        "{}",
        say(
            "Lệnh hoặc số đối số không hợp lệ. Dùng gonavo --help để xem cách sử dụng.",
            "Unknown command or wrong number of arguments. Run gonavo --help for usage."
        )
    );
    ExitCode::from(2)
}

fn parse_drive(input: &str) -> Option<String> {
    let [letter, b':'] = input.as_bytes() else {
        return None;
    };
    letter
        .is_ascii_alphabetic()
        .then(|| input.to_ascii_uppercase())
}

fn run(command: &str, drive: &str, query: &str) -> io::Result<()> {
    let volume = Volume::open(drive)?;
    let mut catalog = sync_catalog(&volume)?;
    let root = format!("{drive}\\");
    if command == "index" {
        let (files, folders) = catalog.counts();
        if cli::vietnamese() {
            println!("Đã lập chỉ mục {files} tệp và {folders} thư mục trên ổ {drive}.");
        } else {
            println!("Indexed {files} files and {folders} folders on drive {drive}.");
        }
    } else if command == "search" {
        let search = catalog.search_index();
        let results = search.search(&catalog, &root, query, 20);
        let mut output = io::stdout().lock();
        for path in results.paths {
            writeln!(output, "{}", path.display())?;
        }
        eprintln!("{} {}", say("Số kết quả:", "Results:"), results.total);
    } else {
        let search = catalog.search_index();
        let mut output = io::stdout().lock();
        let (files, directories) = catalog.counts();
        writeln!(output, "READY\t{files}\t{directories}")?;
        output.flush()?;
        for query in io::stdin().lock().lines() {
            let query = query?;
            let start = Instant::now();
            let results = search.search(&catalog, &root, &query, 20);
            std::hint::black_box(&results.paths);
            writeln!(output, "{}\t{}", results.total, start.elapsed().as_nanos())?;
            output.flush()?;
        }
    }
    Ok(())
}

fn sync_catalog(volume: &Volume) -> io::Result<Catalog> {
    let local = env::var_os("LOCALAPPDATA")
        .filter(|value| !value.is_empty())
        .ok_or_else(|| {
            io::Error::other(say(
                "Thiếu đường dẫn LOCALAPPDATA",
                "LOCALAPPDATA is not set",
            ))
        })?;
    let directory = PathBuf::from(local).join("Gonavo").join("index");
    fs::create_dir_all(&directory)?;
    let lock = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(directory.join(format!("{}.lock", volume.key)))?;
    lock.lock()?;
    let path = directory.join(format!("{}.bin", volume.key));
    let state = File::open(&path).and_then(Catalog::read);
    match state {
        Ok(mut catalog) => {
            let cursor = catalog.cursor;
            if volume.refresh(&mut catalog, volume.journal()?)?.is_some() {
                catalog.remove_unreachable();
                if cursor != catalog.cursor {
                    store_catalog(&path, &catalog)?;
                }
                return Ok(catalog);
            }
        }
        Err(error)
            if matches!(
                error.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::UnexpectedEof | io::ErrorKind::InvalidData
            ) => {}
        Err(error) => return Err(error),
    }

    for _ in 0..3 {
        let mut catalog = volume.build(volume.journal()?)?;
        if volume.refresh(&mut catalog, volume.journal()?)?.is_some() {
            catalog.remove_unreachable();
            store_catalog(&path, &catalog)?;
            return Ok(catalog);
        }
    }
    Err(io::Error::other(say(
        "Nhật ký NTFS thay đổi trong lúc lập chỉ mục. Hãy thử lại.",
        "The NTFS change journal moved while indexing. Try again.",
    )))
}

fn store_catalog(path: &Path, catalog: &Catalog) -> io::Result<()> {
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(io::Error::other)?;
    let temporary = path.with_extension(format!(
        "{}-{}.tmp",
        std::process::id(),
        timestamp.as_nanos()
    ));
    let file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)?;
    let result = catalog.write(&file);
    drop(file);
    let result = result.and_then(|()| fs::rename(&temporary, path));
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}
