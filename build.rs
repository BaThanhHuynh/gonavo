use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[allow(dead_code)]
#[path = "src/icon_art.rs"]
mod icon_art;

#[cfg(windows)]
mod shaders {
    use std::ffi::c_void;
    use std::path::Path;
    use std::ptr::{null, null_mut};

    #[repr(C)]
    struct BlobVtbl {
        query_interface: usize,
        add_ref: usize,
        release: unsafe extern "system" fn(*mut c_void) -> u32,
        get_buffer_pointer: unsafe extern "system" fn(*mut c_void) -> *mut c_void,
        get_buffer_size: unsafe extern "system" fn(*mut c_void) -> usize,
    }

    #[link(name = "d3dcompiler_47", kind = "raw-dylib")]
    unsafe extern "system" {
        fn D3DCompile(
            data: *const c_void,
            size: usize,
            name: *const u8,
            defines: *const c_void,
            include: *const c_void,
            entry: *const u8,
            target: *const u8,
            flags1: u32,
            flags2: u32,
            code: *mut *mut c_void,
            errors: *mut *mut c_void,
        ) -> i32;
    }

    const OPTIMIZATION_LEVEL3: u32 = 1 << 15;

    unsafe fn take(blob: *mut c_void) -> Vec<u8> {
        let vtbl = unsafe { &**(blob as *const *const BlobVtbl) };
        let bytes = unsafe {
            std::slice::from_raw_parts(
                (vtbl.get_buffer_pointer)(blob) as *const u8,
                (vtbl.get_buffer_size)(blob),
            )
        }
        .to_vec();
        unsafe { (vtbl.release)(blob) };
        bytes
    }

    pub fn compile(source: &Path, out: &Path, entry: &str, target: &str) {
        let text = std::fs::read(source).expect("read shader");
        let name = format!(
            "{}\0",
            source.file_name().unwrap_or_default().to_string_lossy()
        );
        let entry = format!("{entry}\0");
        let target = format!("{target}\0");
        let mut code = null_mut();
        let mut errors = null_mut();
        let result = unsafe {
            D3DCompile(
                text.as_ptr().cast(),
                text.len(),
                name.as_ptr(),
                null(),
                null(),
                entry.as_ptr(),
                target.as_ptr(),
                OPTIMIZATION_LEVEL3,
                0,
                &mut code,
                &mut errors,
            )
        };
        let messages = if errors.is_null() {
            Vec::new()
        } else {
            unsafe { take(errors) }
        };
        assert!(
            result >= 0 && !code.is_null(),
            "D3DCompile {entry} failed ({result:#x}): {}",
            String::from_utf8_lossy(&messages)
        );
        std::fs::write(out, unsafe { take(code) }).expect("write shader");
    }
}

fn find_rc() -> Option<PathBuf> {
    if let Ok(path) = env::var("RC") {
        let candidate = PathBuf::from(path);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    if Command::new("rc.exe").arg("/?").output().is_ok() {
        return Some(PathBuf::from("rc.exe"));
    }
    let kits = [
        r"C:\Program Files (x86)\Windows Kits\10\bin",
        r"C:\Program Files\Windows Kits\10\bin",
    ];
    let mut found = Vec::new();
    for root in kits {
        let Ok(entries) = fs::read_dir(root) else {
            continue;
        };
        for entry in entries.flatten() {
            let candidate = entry.path().join("x64").join("rc.exe");
            if candidate.is_file() {
                found.push(candidate);
            }
        }
    }
    found.sort();
    found.pop()
}

fn rc_text(version: &str, version_csv: &str, description: &str, original: &str) -> String {
    format!(
        "1 ICON \"gonavo.ico\"\n\
         1 VERSIONINFO\n\
         FILEVERSION {version_csv}\n\
         PRODUCTVERSION {version_csv}\n\
         FILEFLAGSMASK 0x3fL\n\
         FILEFLAGS 0x0L\n\
         FILEOS 0x40004L\n\
         FILETYPE 0x1L\n\
         FILESUBTYPE 0x0L\n\
         BEGIN\n\
           BLOCK \"StringFileInfo\"\n\
           BEGIN\n\
             BLOCK \"040904B0\"\n\
             BEGIN\n\
               VALUE \"CompanyName\", \"Hoàng Việt Quang (qivarnq3g)\"\n\
               VALUE \"FileDescription\", \"{description}\"\n\
               VALUE \"FileVersion\", \"{version}\"\n\
               VALUE \"InternalName\", \"gonavo\"\n\
               VALUE \"LegalCopyright\", \"Copyright (c) 2026 Hoàng Việt Quang (qivarnq3g)\"\n\
               VALUE \"OriginalFilename\", \"{original}\"\n\
               VALUE \"ProductName\", \"Gonavo\"\n\
               VALUE \"ProductVersion\", \"{version}\"\n\
             END\n\
           END\n\
           BLOCK \"VarFileInfo\"\n\
           BEGIN\n\
             VALUE \"Translation\", 0x0409, 1200\n\
           END\n\
         END\n"
    )
}

fn compile_resource(rc_exe: &Path, out_dir: &Path, bin: &str, content: &str) {
    let rc_path = out_dir.join(format!("{bin}.rc"));
    let res_path = out_dir.join(format!("{bin}.res"));
    let mut utf16 = Vec::with_capacity(2 + content.len() * 2);
    utf16.extend_from_slice(&[0xFF, 0xFE]);
    for unit in content.encode_utf16() {
        utf16.extend_from_slice(&unit.to_le_bytes());
    }
    fs::write(&rc_path, utf16).expect("write rc file");
    let status = Command::new(rc_exe)
        .current_dir(out_dir)
        .arg("/nologo")
        .arg("/fo")
        .arg(&res_path)
        .arg(&rc_path)
        .status()
        .expect("run rc.exe");
    assert!(status.success(), "rc.exe failed for {bin}");
    println!("cargo:rustc-link-arg-bin={bin}={}", res_path.display());
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src/icon_art.rs");
    println!("cargo:rerun-if-changed=src/lens.hlsl");
    println!("cargo:rerun-if-changed=src/frost.hlsl");
    println!("cargo:rerun-if-env-changed=CARGO_PKG_VERSION");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    if env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg=/MANIFEST:EMBED");
        println!(
            "cargo:rustc-link-arg=/MANIFESTDEPENDENCY:type='win32' name='Microsoft.Windows.Common-Controls' version='6.0.0.0' processorArchitecture='*' publicKeyToken='6595b64144ccf1df' language='*'"
        );
    }
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    #[cfg(windows)]
    {
        let src =
            Path::new(&env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR")).join("src");
        let lens = src.join("lens.hlsl");
        shaders::compile(&lens, &out_dir.join("lens.vs"), "vs_main", "vs_4_0");
        shaders::compile(&lens, &out_dir.join("lens.ps"), "ps_main", "ps_4_0");
        let frost = src.join("frost.hlsl");
        shaders::compile(&frost, &out_dir.join("frost-down.ps"), "down_ps", "ps_4_0");
        shaders::compile(&frost, &out_dir.join("frost-blur.ps"), "blur_ps", "ps_4_0");
    }
    let ico_path = out_dir.join("gonavo.ico");
    fs::write(&ico_path, icon_art::ico()).expect("write gonavo.ico");
    let Some(rc_exe) = find_rc() else {
        println!("cargo:warning=rc.exe not found; skipping Windows icon and version resource");
        return;
    };
    let version = env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "0.0.0".to_owned());
    let mut parts = version
        .split(['.', '-'])
        .filter_map(|p| p.parse::<u16>().ok());
    let major = parts.next().unwrap_or(0);
    let minor = parts.next().unwrap_or(0);
    let patch = parts.next().unwrap_or(0);
    let version_csv = format!("{major},{minor},{patch},0");
    compile_resource(
        &rc_exe,
        &out_dir,
        "gonavo-launcher",
        &rc_text(
            &version,
            &version_csv,
            "Gonavo Instant Launcher",
            "Gonavo.exe",
        ),
    );
    compile_resource(
        &rc_exe,
        &out_dir,
        "gonavo",
        &rc_text(
            &version,
            &version_csv,
            "Gonavo NTFS Indexing Service & CLI",
            "gonavo.exe",
        ),
    );
}
