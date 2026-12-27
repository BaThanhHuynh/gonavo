use crate::catalog::Component;
use crate::pipe::{open_file, wide};
use std::collections::HashMap;
use std::fs::File;
use std::hash::{BuildHasherDefault, Hasher};
use std::io;
use std::mem::size_of;
use std::os::windows::io::AsRawHandle;
use std::ptr::{null, null_mut};
use std::sync::Arc;
use windows_sys::Wdk::Foundation::OBJECT_ATTRIBUTES;
use windows_sys::Wdk::Storage::FileSystem::{
    FILE_DIRECTORY_FILE, FILE_NON_DIRECTORY_FILE, FILE_SYNCHRONOUS_IO_NONALERT, NtOpenFile,
};
use windows_sys::Win32::Foundation::{OBJ_DONT_REPARSE, OBJ_FORCE_ACCESS_CHECK, UNICODE_STRING};
use windows_sys::Win32::Storage::FileSystem::{
    BY_HANDLE_FILE_INFORMATION, CreateFileW, FILE_ATTRIBUTE_DIRECTORY,
    FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
    FILE_LIST_DIRECTORY, FILE_READ_ATTRIBUTES, FILE_SHARE_DELETE, FILE_SHARE_READ,
    FILE_SHARE_WRITE, GetFileInformationByHandle, OPEN_EXISTING, SYNCHRONIZE,
};
use windows_sys::Win32::System::IO::IO_STATUS_BLOCK;

const SHARE: u32 = FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE;

#[derive(Default)]
struct U64Hasher(u64);

impl Hasher for U64Hasher {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 = self.0.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ u64::from(b);
        }
    }

    fn write_u64(&mut self, value: u64) {
        self.0 = value.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    }
}

type FastKnownMap = HashMap<u64, Option<usize>, BuildHasherDefault<U64Hasher>>;

#[derive(Clone)]
pub(crate) enum FileIds {
    Native,
    Mapped(Arc<Vec<u64>>),
    Fat,
}

impl FileIds {
    fn expected(&self, id: u64) -> Option<u64> {
        match self {
            Self::Native => Some(id),
            Self::Mapped(ids) => ids.get(id as usize).copied(),
            Self::Fat => None,
        }
    }
}

pub struct Root {
    root: File,
    ids: FileIds,
    directories: Vec<File>,
    known: FastKnownMap,
}

impl Root {
    pub fn open(volume_key: &str) -> io::Result<Self> {
        Self::open_with_ids(volume_key, FileIds::Native, None)
    }

    pub(crate) fn open_with_ids(
        volume_key: &str,
        ids: FileIds,
        serial: Option<u32>,
    ) -> io::Result<Self> {
        let path = wide(&format!(r"\\?\Volume{{{volume_key}}}\"));
        let file = open_file(unsafe {
            CreateFileW(
                path.as_ptr(),
                FILE_LIST_DIRECTORY | FILE_READ_ATTRIBUTES | SYNCHRONIZE,
                SHARE,
                null(),
                OPEN_EXISTING,
                FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT,
                null_mut(),
            )
        })?;
        let (id, attributes, actual) = identity(&file)?;
        if serial.is_some_and(|s| s != actual)
            || (!matches!(ids, FileIds::Fat) && id & ((1 << 48) - 1) != 5)
            || attributes & (FILE_ATTRIBUTE_DIRECTORY | FILE_ATTRIBUTE_REPARSE_POINT)
                != FILE_ATTRIBUTE_DIRECTORY
        {
            return Err(io::Error::from(io::ErrorKind::PermissionDenied));
        }
        Ok(Self {
            root: file,
            ids,
            directories: Vec::new(),
            known: FastKnownMap::default(),
        })
    }

    pub(crate) fn into_directory(self) -> File {
        self.root
    }

    fn child(&self, parent: &File, component: &Component) -> Option<File> {
        let expected = self.ids.expected(component.id);
        if expected.is_none() && !matches!(self.ids, FileIds::Fat) {
            return None;
        }
        open_child(parent, component, expected)
    }

    pub fn visible(&mut self, components: &[Component]) -> bool {
        let Some((last, parents)) = components.split_last() else {
            return false;
        };
        let mut parent = None;
        for component in parents {
            let known = match self.known.get(&component.id) {
                Some(&known) => known,
                None => {
                    let directory = parent.map_or(&self.root, |index| &self.directories[index]);
                    let opened = self.child(directory, component).map(|file| {
                        self.directories.push(file);
                        self.directories.len() - 1
                    });
                    self.known.insert(component.id, opened);
                    opened
                }
            };
            let Some(index) = known else {
                return false;
            };
            parent = Some(index);
        }
        if last.directory
            && let Some(&known) = self.known.get(&last.id)
        {
            return known.is_some();
        }
        let directory = parent.map_or(&self.root, |index| &self.directories[index]);
        let opened = self.child(directory, last);
        if last.directory {
            let entry = opened.map(|file| {
                self.directories.push(file);
                self.directories.len() - 1
            });
            self.known.insert(last.id, entry);
            return entry.is_some();
        }
        opened.is_some()
    }
}

pub(crate) fn open_child(
    parent: &File,
    component: &Component,
    expected: Option<u64>,
) -> Option<File> {
    let bytes = (component.name.len() * 2) as u16;
    let mut name = UNICODE_STRING {
        Length: bytes,
        MaximumLength: bytes,
        Buffer: component.name.as_ptr().cast_mut(),
    };
    let attributes = OBJECT_ATTRIBUTES {
        Length: size_of::<OBJECT_ATTRIBUTES>() as u32,
        RootDirectory: parent.as_raw_handle(),
        ObjectName: &mut name,
        Attributes: OBJ_DONT_REPARSE | OBJ_FORCE_ACCESS_CHECK,
        SecurityDescriptor: null(),
        SecurityQualityOfService: null(),
    };
    let (access, kind) = if component.directory {
        (FILE_LIST_DIRECTORY, FILE_DIRECTORY_FILE)
    } else {
        (0, FILE_NON_DIRECTORY_FILE)
    };
    let mut status = IO_STATUS_BLOCK::default();
    let mut handle = null_mut();
    let result = unsafe {
        NtOpenFile(
            &mut handle,
            access | FILE_READ_ATTRIBUTES | SYNCHRONIZE,
            &attributes,
            &mut status,
            SHARE,
            kind | FILE_SYNCHRONOUS_IO_NONALERT,
        )
    };
    if result < 0 {
        return None;
    }
    let file = open_file(handle).ok()?;
    let (id, attributes, _) = identity(&file).ok()?;
    (expected.is_none_or(|value| value == id) && attributes & FILE_ATTRIBUTE_REPARSE_POINT == 0)
        .then_some(file)
}

fn identity(file: &File) -> io::Result<(u64, u32, u32)> {
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let id = u64::from(info.nFileIndexHigh) << 32 | u64::from(info.nFileIndexLow);
    Ok((id, info.dwFileAttributes, info.dwVolumeSerialNumber))
}
