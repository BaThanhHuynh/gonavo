use crate::launcher::{self, Candidate, Kind};
use std::ffi::c_void;
use std::mem::size_of;
use std::path::{Path, PathBuf};
use windows::Win32::Foundation::{COLORREF, POINT, SIZE};
use windows::Win32::Graphics::Gdi::{BITMAP, DeleteObject, GetObjectW, HBITMAP};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, IDataObject};
use windows::Win32::System::Ole::{DROPEFFECT_COPY, DROPEFFECT_LINK, DROPEFFECT_NONE, IDropSource};
use windows::Win32::UI::Shell::{
    BHID_DataObject, CLSID_DragDropHelper, DSH_ALLOWDROPDESCRIPTIONTEXT, IDragSourceHelper2,
    IShellItem, IShellItemImageFactory, SHCreateItemFromParsingName, SHDRAGIMAGE, SHDoDragDrop,
    SIIGBF_RESIZETOFIT,
};
use windows::core::{HSTRING, Interface};

const CLR_NONE_VALUE: u32 = 0xFFFF_FFFF;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DragOutcome {
    Dropped,
    Cancelled,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PendingDrag {
    pub index: usize,
    pub start: (i32, i32),
    pub path: PathBuf,
}

pub fn draggable_path(item: &Candidate) -> Option<PathBuf> {
    match item.kind {
        Kind::File | Kind::Directory => {
            let path = launcher::file_location(item)?;
            Some(normalize_drag_path(&path))
        }
        _ => None,
    }
}

pub fn target_path(item: &Candidate) -> PathBuf {
    normalize_drag_path(Path::new(&item.target))
}

fn normalize_drag_path(path: &Path) -> PathBuf {
    let text = path.to_string_lossy();
    let normalized = if let Some(stripped) = text.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{stripped}")
    } else if let Some(stripped) = text.strip_prefix(r"\\?\") {
        stripped.to_owned()
    } else {
        text.into_owned()
    };
    PathBuf::from(normalized.replace('/', r"\"))
}

pub fn exceeds_threshold(start: (i32, i32), current: (i32, i32), threshold: (i32, i32)) -> bool {
    let dx = (current.0 as i64 - start.0 as i64).abs();
    let dy = (current.1 as i64 - start.1 as i64).abs();
    dx >= threshold.0.max(1) as i64 || dy >= threshold.1.max(1) as i64
}

fn bitmap_size(bitmap: HBITMAP) -> Option<SIZE> {
    let mut info = BITMAP::default();
    let copied = unsafe {
        GetObjectW(
            bitmap.into(),
            size_of::<BITMAP>() as i32,
            Some((&mut info as *mut BITMAP).cast::<c_void>()),
        )
    };
    if copied == 0 || info.bmWidth <= 0 || info.bmHeight <= 0 {
        return None;
    }
    Some(SIZE {
        cx: info.bmWidth,
        cy: info.bmHeight,
    })
}

fn attach_drag_image(item: &IShellItem, data: &IDataObject, icon_px: i32) {
    let Ok(factory) = item.cast::<IShellItemImageFactory>() else {
        return;
    };
    let side = icon_px.clamp(32, 128);
    let Ok(bitmap) = (unsafe { factory.GetImage(SIZE { cx: side, cy: side }, SIIGBF_RESIZETOFIT) })
    else {
        return;
    };
    let Some(size) = bitmap_size(bitmap) else {
        unsafe {
            let _ = DeleteObject(bitmap.into());
        }
        return;
    };
    let Ok(helper): windows::core::Result<IDragSourceHelper2> =
        (unsafe { CoCreateInstance(&CLSID_DragDropHelper, None, CLSCTX_INPROC_SERVER) })
    else {
        unsafe {
            let _ = DeleteObject(bitmap.into());
        }
        return;
    };
    let _ = unsafe { helper.SetFlags(DSH_ALLOWDROPDESCRIPTIONTEXT.0 as u32) };
    let image = SHDRAGIMAGE {
        sizeDragImage: size,
        ptOffset: POINT {
            x: size.cx / 2,
            y: size.cy / 2,
        },
        hbmpDragImage: bitmap,
        crColorKey: COLORREF(CLR_NONE_VALUE),
    };
    if unsafe { helper.InitializeFromBitmap(&image, data) }.is_err() {
        unsafe {
            let _ = DeleteObject(bitmap.into());
        }
    }
}

pub fn file_data_object(path: &Path, icon_px: i32) -> windows::core::Result<IDataObject> {
    let normalized = normalize_drag_path(path);
    let wide_path = HSTRING::from(normalized.as_os_str());
    let item: IShellItem = unsafe { SHCreateItemFromParsingName(&wide_path, None) }?;
    let data: IDataObject = unsafe { item.BindToHandler(None, &BHID_DataObject) }?;
    attach_drag_image(&item, &data, icon_px);
    Ok(data)
}

pub fn run_drag(data: &IDataObject) -> windows::core::Result<DragOutcome> {
    let effect = unsafe {
        SHDoDragDrop(
            None,
            data,
            None::<&IDropSource>,
            DROPEFFECT_COPY | DROPEFFECT_LINK,
        )
    }?;
    if effect != DROPEFFECT_NONE {
        Ok(DragOutcome::Dropped)
    } else {
        Ok(DragOutcome::Cancelled)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsString;
    use std::fs;
    use std::os::windows::ffi::OsStringExt;
    use windows::Win32::System::Com::{DVASPECT_CONTENT, FORMATETC, TYMED_HGLOBAL};
    use windows::Win32::System::Ole::{OleInitialize, OleUninitialize, ReleaseStgMedium};
    use windows_sys::Win32::System::DataExchange::RegisterClipboardFormatW;
    use windows_sys::Win32::System::Memory::{GlobalLock, GlobalUnlock};
    use windows_sys::Win32::UI::Shell::DragQueryFileW;

    fn sample(kind: Kind, target: &str) -> Candidate {
        Candidate {
            name: "sample".to_owned(),
            detail: String::new(),
            kind,
            target: OsString::from(target),
            shell_item: None,
            keywords: "",
        }
    }

    #[test]
    fn draggable_path_accepts_files_and_folders_and_strips_verbatim_prefix() {
        let root = std::env::temp_dir().join(format!("gonavo-drag-path-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let file = root.join("report.pdf");
        fs::write(&file, b"pdf").unwrap();
        let verbatim = format!(r"\\?\{}", file.display());
        let slashed = file.to_string_lossy().replace('\\', "/");

        assert_eq!(
            draggable_path(&sample(Kind::File, &verbatim)),
            Some(file.clone())
        );
        assert_eq!(
            draggable_path(&sample(Kind::File, &slashed)),
            Some(file.clone())
        );
        assert_eq!(
            draggable_path(&sample(Kind::Directory, &root.to_string_lossy())),
            Some(root.clone())
        );
        assert_eq!(
            draggable_path(&sample(
                Kind::File,
                r"Z:\definitely_missing_gonavo_file.pdf"
            )),
            None
        );
        assert_eq!(
            normalize_drag_path(Path::new(r"\\?\UNC\server\share\doc.txt")),
            PathBuf::from(r"\\server\share\doc.txt")
        );
        assert_eq!(
            draggable_path(&sample(Kind::Application, r"C:\Windows\notepad.exe")),
            None
        );
        assert_eq!(draggable_path(&sample(Kind::Calc, "42")), None);
        assert_eq!(
            draggable_path(&sample(Kind::Web, "https://example.com")),
            None
        );
        assert_eq!(
            draggable_path(&sample(Kind::Bookmark, "https://example.com")),
            None
        );
        assert_eq!(
            draggable_path(&sample(Kind::Action, "ms-settings:colors")),
            None
        );

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn threshold_detects_drag_distance_in_all_directions() {
        assert!(!exceeds_threshold((100, 100), (105, 105), (6, 6)));
        assert!(exceeds_threshold((100, 100), (106, 100), (6, 6)));
        assert!(exceeds_threshold((100, 100), (94, 100), (6, 6)));
        assert!(exceeds_threshold((100, 100), (100, 106), (6, 6)));
        assert!(exceeds_threshold((100, 100), (100, 94), (6, 6)));
        assert!(exceeds_threshold((2, 2), (-5, 2), (6, 6)));
        assert!(!exceeds_threshold((0, 0), (0, 0), (0, 0)));
        assert!(exceeds_threshold((0, 0), (1, 0), (0, 0)));
    }

    #[test]
    fn file_data_object_exposes_cf_hdrop_and_drag_image_for_unicode_file_and_folder() {
        let _ = unsafe { OleInitialize(None) };
        let root = std::env::temp_dir().join(format!("gonavo-drag-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let file = root.join("Báo cáo thử nghiệm.txt");
        fs::write(&file, b"hello").unwrap();

        let drag_bits_cf =
            unsafe { RegisterClipboardFormatW(crate::pipe::wide("DragImageBits").as_ptr()) } as u16;
        assert_ne!(drag_bits_cf, 0);

        for target in [&file, &root] {
            let data = file_data_object(target, 64).expect("create shell IDataObject");
            let format = FORMATETC {
                cfFormat: 15,
                ptd: std::ptr::null_mut(),
                dwAspect: DVASPECT_CONTENT.0,
                lindex: -1,
                tymed: TYMED_HGLOBAL.0 as u32,
            };
            let mut medium = unsafe { data.GetData(&format) }.expect("CF_HDROP");
            let hdrop = unsafe { medium.u.hGlobal.0 };
            let count = unsafe { DragQueryFileW(hdrop, u32::MAX, std::ptr::null_mut(), 0) };
            assert_eq!(count, 1);
            let len = unsafe { DragQueryFileW(hdrop, 0, std::ptr::null_mut(), 0) } as usize;
            let mut buf = vec![0u16; len + 1];
            unsafe { DragQueryFileW(hdrop, 0, buf.as_mut_ptr(), buf.len() as u32) };
            let got = PathBuf::from(OsString::from_wide(&buf[..len]));
            unsafe { ReleaseStgMedium(&mut medium) };
            assert_eq!(
                fs::canonicalize(&got).unwrap(),
                fs::canonicalize(target).unwrap()
            );

            let bits_format = FORMATETC {
                cfFormat: drag_bits_cf,
                ptd: std::ptr::null_mut(),
                dwAspect: DVASPECT_CONTENT.0,
                lindex: -1,
                tymed: TYMED_HGLOBAL.0 as u32,
            };
            let mut bits_med = unsafe { data.GetData(&bits_format) }.expect("DragImageBits");
            let header = unsafe { *(GlobalLock(bits_med.u.hGlobal.0) as *const SHDRAGIMAGE) };
            unsafe {
                GlobalUnlock(bits_med.u.hGlobal.0);
                ReleaseStgMedium(&mut bits_med);
            }
            assert!(header.sizeDragImage.cx > 0);
            assert!(header.sizeDragImage.cy > 0);
        }

        let _ = fs::remove_dir_all(&root);
        unsafe { OleUninitialize() };
    }
}
