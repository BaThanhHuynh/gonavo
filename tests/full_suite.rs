use flate2::Compression;
use flate2::write::DeflateEncoder;
use gonavo::actions;
use gonavo::calc;
use gonavo::catalog::{Catalog, Record};
use gonavo::content::{self, ContentQuery};
use gonavo::fuzzy;
use gonavo::i18n::{
    ALL_SETTINGS, Language, LanguageSetting, Strings, format_content_action, format_drive,
    format_hotkey_busy_keep, format_hotkey_busy_start, format_site_search, format_tray_update,
    format_update_available, format_update_done, format_update_done_notice, format_web_search,
    format_whats_new, strings,
};
use gonavo::launcher::Hotkey;
use gonavo::menu::Entry;
use gonavo::settings::{ALL_GLASS_STYLES, ALL_THEME_MODES, HOTKEYS, Settings};
use gonavo::update;
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::AtomicU64;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

fn make_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    for &(name, data) in entries {
        let local_offset = out.len() as u32;
        let mut encoder = DeflateEncoder::new(Vec::new(), Compression::default());
        encoder.write_all(data).unwrap();
        let compressed = encoder.finish().unwrap();
        out.extend_from_slice(&[0x50, 0x4B, 0x03, 0x04]);
        out.extend_from_slice(&20u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&8u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&(compressed.len() as u32).to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(name.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(&compressed);

        central.extend_from_slice(&[0x50, 0x4B, 0x01, 0x02]);
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&8u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u32.to_le_bytes());
        central.extend_from_slice(&(compressed.len() as u32).to_le_bytes());
        central.extend_from_slice(&(data.len() as u32).to_le_bytes());
        central.extend_from_slice(&(name.len() as u16).to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u32.to_le_bytes());
        central.extend_from_slice(&local_offset.to_le_bytes());
        central.extend_from_slice(name.as_bytes());
    }
    let cd_offset = out.len() as u32;
    out.extend_from_slice(&central);
    out.extend_from_slice(&[0x50, 0x4B, 0x05, 0x06]);
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(central.len() as u32).to_le_bytes());
    out.extend_from_slice(&cd_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

fn temp_dir(label: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "gonavo_full_{label}_{}_{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn rec(id: u64, parent: u64, directory: bool, name: &str) -> Record {
    Record {
        id,
        parent,
        reason: 0,
        directory,
        name: name.encode_utf16().collect(),
        size: 0,
        modified: 0,
    }
}

#[test]
fn full_content_search_formats_vietnamese_cancellation_and_speed() {
    let dir = temp_dir("content");

    let txt = dir.join("notes.txt");
    fs::write(&txt, "Kế hoạch ngân sách quý 4 năm 2026\nChi phí tối ưu").unwrap();

    let utf16le = dir.join("utf16le.txt");
    let mut le = vec![0xFF, 0xFE];
    for u in "Thông báo hội nghị đặc biệt".encode_utf16() {
        le.extend_from_slice(&u.to_le_bytes());
    }
    fs::write(&utf16le, le).unwrap();

    let utf16be = dir.join("utf16be.txt");
    let mut be = vec![0xFE, 0xFF];
    for u in "Quarterly Revenue Summary".encode_utf16() {
        be.extend_from_slice(&u.to_be_bytes());
    }
    fs::write(&utf16be, be).unwrap();

    let docx = dir.join("contract.docx");
    let docx_bytes = make_zip(&[(
        "word/document.xml",
        b"<w:document><w:body><w:p><w:r><w:t>H\xe1\xbb\xa3p \xc4\x91\xe1\xbb\x93ng cung c\xe1\xba\xa5p thi\xe1\xba\xbft b\xe1\xbb\x8b &amp; b\xe1\xba\xa3o h\xc3\xa0nh</w:t></w:r></w:p></w:body></w:document>",
    )]);
    fs::write(&docx, docx_bytes).unwrap();

    let xlsx = dir.join("budget.xlsx");
    let xlsx_bytes = make_zip(&[(
        "xl/sharedStrings.xml",
        b"<sst><si><t>Doanh thu th\xc3\xa1ng 12</t></si><si><t>L\xe1\xbb\xa3i nhu\xe1\xba\xadn r\xc3\xb2ng</t></si></sst>",
    )]);
    fs::write(&xlsx, xlsx_bytes).unwrap();

    let pptx = dir.join("deck.pptx");
    let pptx_bytes = make_zip(&[(
        "ppt/slides/slide1.xml",
        b"<p:sld><p:cSld><a:p><a:r><a:t>Architecture Roadmap Milestone</a:t></a:r></a:p></p:cSld></p:sld>",
    )]);
    fs::write(&pptx, pptx_bytes).unwrap();

    let binary = dir.join("fake.txt");
    let mut bin_data = vec![0u8; 256];
    bin_data[0..4].copy_from_slice(&[0x89, 0x50, 0x4E, 0x47]);
    bin_data.extend_from_slice(b"ngan sach");
    fs::write(&binary, bin_data).unwrap();

    let bomb = dir.join("oversized.docx");
    let huge_xml = vec![b'A'; 7 * 1024 * 1024];
    fs::write(&bomb, make_zip(&[("word/document.xml", &huge_xml)])).unwrap();

    let all_paths = vec![
        txt.clone(),
        utf16le.clone(),
        utf16be.clone(),
        docx.clone(),
        xlsx.clone(),
        pptx.clone(),
        binary.clone(),
        bomb.clone(),
    ];

    let cancel = AtomicU64::new(1);

    let q_txt = ContentQuery::parse("in: ngan sach").unwrap();
    let res = content::search_paths(&all_paths, &q_txt, &cancel, 1);
    assert_eq!(res.len(), 1);
    assert_eq!(res[0].name, "notes.txt");
    assert!(res[0].detail.contains("ngân sách"));

    let q_le = ContentQuery::parse("content: hoi nghi").unwrap();
    let res_le = content::search_paths(&all_paths, &q_le, &cancel, 1);
    assert_eq!(res_le.len(), 1);
    assert_eq!(res_le[0].name, "utf16le.txt");

    let q_be = ContentQuery::parse("text: revenue summary").unwrap();
    let res_be = content::search_paths(&all_paths, &q_be, &cancel, 1);
    assert_eq!(res_be.len(), 1);
    assert_eq!(res_be[0].name, "utf16be.txt");

    let q_docx = ContentQuery::parse("nd: hop dong").unwrap();
    let res_docx = content::search_paths(&all_paths, &q_docx, &cancel, 1);
    assert_eq!(res_docx.len(), 1);
    assert_eq!(res_docx[0].name, "contract.docx");
    assert!(res_docx[0].detail.contains('&'));

    let q_xlsx = ContentQuery::parse("in: .xlsx doanh thu").unwrap();
    assert_eq!(q_xlsx.extensions, vec!["xlsx"]);
    let res_xlsx = content::search_paths(&all_paths, &q_xlsx, &cancel, 1);
    assert_eq!(res_xlsx.len(), 1);
    assert_eq!(res_xlsx[0].name, "budget.xlsx");

    let q_pptx = ContentQuery::parse("in: roadmap milestone").unwrap();
    let res_pptx = content::search_paths(&all_paths, &q_pptx, &cancel, 1);
    assert_eq!(res_pptx.len(), 1);
    assert_eq!(res_pptx[0].name, "deck.pptx");

    let q_bomb = ContentQuery::parse("in: AAAAAA").unwrap();
    let res_bomb = content::search_paths(&[bomb], &q_bomb, &cancel, 1);
    assert!(res_bomb.is_empty());

    let cancelled = content::search_paths(&all_paths, &q_txt, &cancel, 999);
    assert!(cancelled.is_empty());

    assert_eq!(
        content::parse_content_action(&content::content_action_target("  test query  ")),
        Some("test query")
    );

    let mut bulk_paths = Vec::with_capacity(200);
    let filler = "The quick brown fox jumps over the lazy dog.\n".repeat(400);
    for i in 0..200 {
        let p = dir.join(format!("bulk_{i}.txt"));
        if i == 199 {
            fs::write(&p, format!("{filler}\nUniqueGonavoNeedle2026\n")).unwrap();
        } else {
            fs::write(&p, &filler).unwrap();
        }
        bulk_paths.push(p);
    }
    let start = Instant::now();
    let q_bulk = ContentQuery::parse("in: uniquegonavoneedle2026").unwrap();
    let res_bulk = content::search_paths(&bulk_paths, &q_bulk, &cancel, 1);
    let elapsed_ms = start.elapsed().as_millis();
    assert_eq!(res_bulk.len(), 1);
    assert_eq!(res_bulk[0].name, "bulk_199.txt");
    eprintln!("[CONTENT_BENCH] files=200 (~3.6MB total) scan={elapsed_ms}ms");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn full_calculator_and_unit_base_conversions() {
    assert_eq!(calc::evaluate("2 + 3 * 4").as_deref(), Some("14"));
    assert_eq!(calc::evaluate("(10 + 20) / 5").as_deref(), Some("6"));
    assert_eq!(calc::evaluate("2^10").as_deref(), Some("1024"));
    assert_eq!(calc::evaluate("sqrt(144)").as_deref(), Some("12"));
    assert_eq!(calc::evaluate("200 * 15%").as_deref(), Some("30"));
    assert_eq!(calc::evaluate("100 c to f").as_deref(), Some("212 °F"));
    assert_eq!(calc::evaluate("32 f to c").as_deref(), Some("0 °C"));
    assert_eq!(calc::evaluate("0 c to k").as_deref(), Some("273.15 K"));
    assert_eq!(calc::evaluate("2 gb to mb").as_deref(), Some("2048 MB"));
    assert_eq!(calc::evaluate("255 to hex").as_deref(), Some("0xFF"));
    assert_eq!(calc::evaluate("0xff to dec").as_deref(), Some("255"));
    assert_eq!(calc::evaluate("42 to bin").as_deref(), Some("0b101010"));
    assert!(calc::evaluate("10 km to mi").unwrap().contains("mi"));
    assert!(calc::evaluate("5 kg to lb").unwrap().contains("lb"));
    assert!(calc::evaluate("2.5 hours to min").unwrap().contains("150"));
    assert!(calc::candidate("2+2", Language::Vi).is_some());
    assert!(calc::evaluate("2026-12-05").is_none());
    assert!(calc::evaluate("hello world").is_none());
    assert!(calc::evaluate("42").is_none());
}

#[test]
fn full_i18n_all_nine_languages_complete_and_non_empty() {
    let all_langs = [
        Language::En,
        Language::Vi,
        Language::ZhCn,
        Language::Ja,
        Language::Ru,
        Language::Ko,
        Language::Es,
        Language::Fr,
        Language::De,
    ];
    for lang in all_langs {
        let Strings {
            placeholder,
            mode_apps,
            mode_files,
            mode_actions,
            mode_clipboard,
            chip_app,
            chip_action,
            chip_document,
            chip_folder,
            chip_image,
            chip_media,
            chip_other,
            chip_web,
            chip_bookmark,
            chip_calc,
            head_recent,
            head_web,
            searching,
            loading_apps,
            no_apps,
            no_actions,
            loading_recent,
            no_recent,
            no_results,
            service_unavailable,
            open_failed,
            tray_open,
            tray_settings,
            tray_update,
            tray_exit,
            menu_open,
            menu_open_browser,
            menu_copy_result,
            menu_reveal,
            menu_copy_path,
            menu_copy_url,
            menu_copy_file,
            menu_run_admin,
            menu_pin_quick,
            menu_properties,
            footer_open,
            footer_copy,
            footer_reveal,
            footer_menu,
            web_search_prefix,
            site_search_prefix,
            web_search_detail,
            web_suggestion_detail,
            web_direct_detail,
            calc_detail,
            content_action_prefix,
            content_action_detail,
            content_hint,
            hotkey_busy_start,
            hotkey_busy_keep,
            settings_title,
            settings_open_error,
            settings_save_error,
            settings_startup_error,
            version_prefix,
            page_general,
            page_search,
            page_about,
            general_hotkey,
            general_language,
            general_theme,
            theme_dark,
            theme_light,
            general_appearance,
            style_standard,
            style_liquid,
            style_light,
            style_lite,
            general_startup,
            general_note,
            general_actions_title,
            general_actions_note,
            general_confirm_actions,
            general_live_glass,
            general_live_glass_note,
            lang_auto,
            search_drives_title,
            search_drives_note,
            search_no_drives,
            drive_prefix,
            search_web_title,
            search_web_note,
            search_web_toggle,
            search_service_title,
            search_service_status,
            service_running,
            service_stopped,
            service_stopped_note,
            service_missing,
            service_missing_note,
            service_portable,
            service_portable_active,
            service_portable_note,
            about_desc,
            update_section,
            update_idle,
            update_checking,
            update_uptodate,
            update_available,
            update_downloading,
            update_launched,
            update_failed,
            update_install_failed,
            update_last_checked,
            update_checked_today,
            update_checked_yesterday,
            update_auto,
            update_notice_title,
            update_notice,
            update_btn_check,
            update_btn_install,
            update_btn_releases,
            about_author,
            about_feedback,
            about_email,
            whats_new_title,
            whats_new_empty,
            update_done,
            update_done_title,
            update_done_notice,
            about_copy,
            about_copied,
            group_system,
            group_settings,
            group_tools,
            confirm_restart,
            confirm_shutdown,
            confirm_signout,
            search_dict_title,
            search_dict_note,
            search_dict_toggle,
            dict_hint,
            dict_loading,
            dict_disabled,
            general_glass_tint,
            general_glass_clear,
            general_glass_tinted,
            search_custom_sites,
            search_custom_sites_edit,
            head_open_folders,
            dialog_open,
            dialog_save,
            dialog_folder,
            dialog_placeholder,
            search_dialog_title,
            search_dialog_note,
            search_dialog_toggle,
        } = *strings(lang);
        let fields = [
            placeholder,
            mode_apps,
            mode_files,
            mode_actions,
            mode_clipboard,
            chip_app,
            chip_action,
            chip_document,
            chip_folder,
            chip_image,
            chip_media,
            chip_other,
            chip_web,
            chip_bookmark,
            chip_calc,
            head_recent,
            head_web,
            searching,
            loading_apps,
            no_apps,
            no_actions,
            loading_recent,
            no_recent,
            no_results,
            service_unavailable,
            open_failed,
            tray_open,
            tray_settings,
            tray_update,
            tray_exit,
            menu_open,
            menu_open_browser,
            menu_copy_result,
            menu_reveal,
            menu_copy_path,
            menu_copy_url,
            menu_copy_file,
            menu_run_admin,
            menu_pin_quick,
            menu_properties,
            footer_open,
            footer_copy,
            footer_reveal,
            footer_menu,
            web_search_prefix,
            site_search_prefix,
            web_search_detail,
            web_suggestion_detail,
            web_direct_detail,
            calc_detail,
            content_action_prefix,
            content_action_detail,
            content_hint,
            hotkey_busy_start,
            hotkey_busy_keep,
            settings_title,
            settings_open_error,
            settings_save_error,
            settings_startup_error,
            version_prefix,
            page_general,
            page_search,
            page_about,
            general_hotkey,
            general_language,
            general_theme,
            theme_dark,
            theme_light,
            general_appearance,
            style_standard,
            style_liquid,
            style_light,
            style_lite,
            general_startup,
            general_note,
            general_actions_title,
            general_actions_note,
            general_confirm_actions,
            general_live_glass,
            general_live_glass_note,
            lang_auto,
            search_drives_title,
            search_drives_note,
            search_no_drives,
            drive_prefix,
            search_web_title,
            search_web_note,
            search_web_toggle,
            search_service_title,
            search_service_status,
            service_running,
            service_stopped,
            service_stopped_note,
            service_missing,
            service_missing_note,
            service_portable,
            service_portable_active,
            service_portable_note,
            about_desc,
            update_section,
            update_idle,
            update_checking,
            update_uptodate,
            update_available,
            update_downloading,
            update_launched,
            update_failed,
            update_install_failed,
            update_last_checked,
            update_checked_today,
            update_checked_yesterday,
            update_auto,
            update_notice_title,
            update_notice,
            update_btn_check,
            update_btn_install,
            update_btn_releases,
            about_author,
            about_feedback,
            about_email,
            whats_new_title,
            whats_new_empty,
            update_done,
            update_done_title,
            update_done_notice,
            about_copy,
            about_copied,
            group_system,
            group_settings,
            group_tools,
            confirm_restart,
            confirm_shutdown,
            confirm_signout,
            search_dict_title,
            search_dict_note,
            search_dict_toggle,
            dict_hint,
            dict_loading,
            dict_disabled,
            general_glass_tint,
            general_glass_clear,
            general_glass_tinted,
            search_custom_sites,
            search_custom_sites_edit,
            head_open_folders,
            dialog_open,
            dialog_save,
            dialog_folder,
            dialog_placeholder,
            search_dialog_title,
            search_dialog_note,
            search_dialog_toggle,
        ];
        for field in fields {
            assert!(!field.trim().is_empty(), "empty field in {lang:?}");
        }
        assert!(!format_drive(lang, 'C', "Windows").is_empty());
        assert!(!format_drive(lang, 'D', "").is_empty());
        assert!(format_web_search(lang, "rust").contains("rust"));
        let site = format_site_search(lang, "YouTube", "nhạc");
        assert!(site.contains("YouTube") && site.contains("nhạc"));
        assert!(format_hotkey_busy_start(lang, "Alt+Space").contains("Alt+Space"));
        let keep = format_hotkey_busy_keep(lang, "Alt+Space", "Ctrl+Space");
        assert!(keep.contains("Alt+Space") && keep.contains("Ctrl+Space"));
        assert!(format_update_available(lang, "0.2.22").contains("0.2.22"));
        assert!(format_tray_update(lang, "0.2.22").contains("0.2.22"));
        assert!(format_whats_new(lang, "0.2.22").contains("0.2.22"));
        assert!(format_update_done(lang, "0.2.22").contains("0.2.22"));
        assert!(format_update_done_notice(lang, "0.2.22").contains("0.2.22"));
        assert!(format_content_action(lang, "report").contains("report"));
        assert!(!actions::candidates(lang).is_empty());
        for style in ALL_GLASS_STYLES {
            assert!(!style.label(lang).is_empty());
        }
        for theme in ALL_THEME_MODES {
            assert!(!theme.label(lang).is_empty());
        }
        for setting in ALL_SETTINGS {
            assert!(!setting.menu_label(lang).is_empty());
        }
    }
}

#[test]
fn full_menu_settings_and_update_helpers() {
    let e1 = Entry::item(1, "Open\tEnter");
    assert_eq!(e1.id, 1);
    assert_eq!(e1.label, "Open");
    assert_eq!(e1.shortcut, "Enter");
    assert!(!e1.checked && !e1.separator);

    let e2 = Entry::checked_item(2, "Liquid Glass", true);
    assert_eq!(e2.id, 2);
    assert_eq!(e2.label, "Liquid Glass");
    assert!(e2.shortcut.is_empty());
    assert!(e2.checked && !e2.separator);

    let sep = Entry::separator();
    assert!(sep.separator);
    assert_eq!(sep.id, 0);

    for hotkey in HOTKEYS {
        assert!(Hotkey::parse(hotkey).is_some());
    }
    for theme in ALL_THEME_MODES {
        for style in ALL_GLASS_STYLES {
            for lang_setting in ALL_SETTINGS {
                let s = Settings {
                    hotkey: "Ctrl+Space".to_owned(),
                    excluded: "DE".to_owned(),
                    web_suggestions: false,
                    dictionary: false,
                    dialog_switch: false,
                    update_check: false,
                    confirm_actions: false,
                    language: lang_setting,
                    theme_mode: theme,
                    glass_style: style,
                    glass_tint: 35,
                    live_glass: true,
                };
                let parsed = Settings::parse(&s.render());
                assert_eq!(parsed, s);
                assert!(parsed.searches(std::path::Path::new(r"C:\test.txt")));
                assert!(!parsed.searches(std::path::Path::new(r"D:\test.txt")));
                assert!(!parsed.searches(std::path::Path::new(r"E:\test.txt")));
            }
        }
    }
    assert_eq!(
        LanguageSetting::parse("vi-VN"),
        LanguageSetting::Fixed(Language::Vi)
    );
    assert!(update::is_newer("0.2.16", "0.2.17"));
    assert!(!update::is_newer("0.2.17", "0.2.17"));
    assert!(!update::is_newer("0.2.17", "0.2.16"));
}

#[test]
fn full_fuzzy_and_catalog_engine_invariants() {
    let pairs = [
        ("vsc", "visual studio code"),
        ("bctk", "bao cao tong ket quy 4.pdf"),
        ("gmv", "gonavo menu viewer"),
        ("cfg", "config.toml"),
        ("rs", "launcher_window.rs"),
        ("xyz", "alpha beta gamma"),
    ];
    for &(needle, hay) in &pairs {
        let nb = needle.as_bytes();
        let hb = hay.as_bytes();
        let full = fuzzy::score(nb, hb);
        if fuzzy::is_subsequence(nb, hb) {
            assert_eq!(full, fuzzy::score_subsequence(nb, hb));
        } else {
            assert!(full.is_none());
        }
        let nc: Vec<char> = needle.chars().collect();
        let hc: Vec<char> = hay.chars().collect();
        if let Some(pos) = fuzzy::match_positions(&nc, &hc) {
            assert_eq!(pos.len(), nc.len());
            for (idx, &p) in pos.iter().enumerate() {
                assert_eq!(hc[p], nc[idx]);
                if idx > 0 {
                    assert!(p > pos[idx - 1]);
                }
            }
        }
    }

    let mut catalog = Catalog::new(42, 100);
    catalog.insert_link(rec(20, 5, true, "Users"));
    catalog.insert_link(rec(21, 20, true, "Documents"));
    catalog.insert_link(rec(22, 20, true, "node_modules"));
    catalog.insert_link(rec(30, 21, false, "Báo cáo tổng kết.docx"));
    catalog.insert_link(rec(31, 21, false, "notes.txt"));
    catalog.insert_link(rec(32, 22, false, "package.json"));
    catalog.insert_link(rec(33, 22, false, "readme.txt"));
    catalog.remove_unreachable();
    let index = catalog.search_index();

    let fuzzy_hits = index.fuzzy_ids(&catalog, "bctk", 10);
    assert!(!fuzzy_hits.is_empty());
    let first = catalog.path("C:\\", fuzzy_hits[0]).unwrap();
    assert!(first.to_string_lossy().contains("Báo cáo tổng kết.docx"));

    let content_all = catalog.content_slots(&[], None, 10);
    assert!(content_all.len() >= 2);
    let top_content = catalog.path("C:\\", content_all[0]).unwrap();
    assert!(top_content.to_string_lossy().contains("Documents"));

    let content_docx = catalog.content_slots(&["docx".to_owned()], None, 10);
    assert_eq!(content_docx.len(), 1);
    assert!(
        catalog
            .path("C:\\", content_docx[0])
            .unwrap()
            .to_string_lossy()
            .ends_with(".docx")
    );
}
