//! Windows' Recycle Bin: a file or folder goes in, or stays where it is.
//!
//! Windows' own file operation deletes for good, without a word, what the bin doesn't take: with the bin turned off in its
//! properties, on a drive without one, for something larger than it. Its window would ask first, and Stroma shows none.
//! So the operation is stopped before it deletes such an item, as VS Code's is (Electron's `MoveItemToTrash`,
//! `platform_util_win.cc`: `PreDeleteItem` without `TSF_DELETE_RECYCLE_IF_POSSIBLE` aborts), and the user is asked.
//! What is larger than the bin isn't given to Windows at all: it asks with a window of its own then (yes or no, the item
//! stays), and Stroma's question would be a second one. The same goes for a full drive.
#![allow(unsafe_code)] // (COM)
#![allow(non_snake_case, clippy::ref_as_ptr, clippy::inline_always)] // (COM's names, and what `implement` writes)

use std::cell::RefCell;
use std::os::windows::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use windows::core::{implement, Error, Ref, Result, HRESULT, PCWSTR};
use windows::Win32::Foundation::E_ABORT;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE,
};
use windows::Win32::UI::Shell::{
    FileOperation, IFileOperation, IFileOperationProgressSink, IFileOperationProgressSink_Impl, IShellItem,
    SHCreateItemFromParsingName, FOFX_ADDUNDORECORD, FOFX_RECYCLEONDELETE, FOF_NO_UI, FOF_WANTNUKEWARNING,
    TSF_DELETE_RECYCLE_IF_POSSIBLE,
};

/// With less than this left on a drive its bin may have no room for its own note of what goes in: Windows then asks with a
/// window whether to delete for good.
const FULL: u64 = 64 << 10;

/// Moves a file or folder to the Recycle Bin, whole. An error says why it didn't go in.
pub fn put(path: &Path) -> std::result::Result<(), String> {
    if crate::desktop::disk_space(path).is_some_and(|space| space.free < FULL) {
        return Err("the drive is full, and its bin needs some room too".to_owned());
    }
    if too_large(path) {
        return Err("it is larger than the bin of this drive".to_owned());
    }
    // SAFETY: COM is set up for this thread and torn down after, once all that `operate` made is dropped.
    let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) }.is_ok();
    let told = Rc::default();
    let done = operate(path, &told);
    if com {
        // SAFETY: as above.
        unsafe { CoUninitialize() };
    }
    let Told { why, not_in_bin } = told.take();
    // (what counts, whatever Windows answered: it calls an item it left deleted, too)
    let there = std::fs::symlink_metadata(path).is_ok();
    if not_in_bin && !there {
        // (it is too late to ask; a report has to show it)
        log::error!("Windows deleted something for good that was to go to the Recycle Bin");
    }
    if let Some(why) = why {
        return Err(why);
    }
    done.map_err(|e| e.message())?;
    if there {
        return Err("Windows left it where it is".to_owned());
    }
    Ok(())
}

/// Whether the bin of `path`'s drive is on, and smaller than what is there. What can't be found out is left to Windows.
fn too_large(path: &Path) -> bool {
    let holds = || {
        let (volume, _) = crate::desktop::volume_of(&plain(path))?;
        let id = &volume[volume.find('{')?..=volume.find('}')?];
        let key = format!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\BitBucket\Volume\{id}");
        let bin = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER).open_subkey(key).ok()?;
        // (turned off: Windows says so without a window)
        (bin.get_value::<u32, _>("NukeOnDelete").ok()? == 0).then(|| bin.get_value("MaxCapacity").ok())?
    };
    holds().is_some_and(|megabytes: u32| exceeds(path, megabytes))
}

/// Whether a file, or a folder with all in it, is larger than so many MB (as Windows counts them).
fn exceeds(path: &Path, megabytes: u32) -> bool {
    let size = match std::fs::symlink_metadata(path) {
        Ok(meta) if meta.is_dir() => crate::files::size_of(path),
        Ok(meta) => meta.len(),
        Err(_) => 0,
    };
    size > u64::from(megabytes) << 20
}

/// What the operation told: why an item stays, and whether one was said to be deleted that the bin doesn't have.
#[derive(Default)]
struct Told {
    why: Option<String>,
    not_in_bin: bool,
}

/// Lets Windows do it; `told` is what it said meanwhile.
fn operate(path: &Path, told: &Rc<RefCell<Told>>) -> Result<()> {
    let name: Vec<u16> = plain(path).as_os_str().encode_wide().chain([0]).collect();
    // SAFETY: COM is set up (`put`); `name` is NUL-terminated and outlives the calls.
    unsafe {
        let operation: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL)?;
        // (the last, for what `too_large` missed: Windows asks before it destroys an item instead. Without the flag it
        // may not say so, `PreDeleteItem` included)
        operation.SetOperationFlags(FOF_NO_UI | FOFX_ADDUNDORECORD | FOFX_RECYCLEONDELETE | FOF_WANTNUKEWARNING)?;
        let item: IShellItem = SHCreateItemFromParsingName(PCWSTR(name.as_ptr()), None)?;
        let sink: IFileOperationProgressSink = OnlyRecycled { told: Rc::clone(told) }.into();
        operation.DeleteItem(&item, &sink)?;
        operation.PerformOperations()?;
        if operation.GetAnyOperationsAborted()?.as_bool() {
            return Err(Error::from_hresult(E_ABORT));
        }
    }
    Ok(())
}

/// `path` as the shell reads it: with `\` only, and without the prefix for long paths, which it refuses.
fn plain(path: &Path) -> PathBuf {
    let path: PathBuf = path.components().collect();
    let text = path.to_string_lossy();
    match text.strip_prefix(r"\\?\") {
        Some(rest) => rest.strip_prefix(r"UNC\").map_or_else(|| rest.into(), |share| format!(r"\\{share}").into()),
        None => path.clone(),
    }
}

/// Stops a deletion that wouldn't go to the bin, and keeps why an item wasn't deleted.
#[implement(IFileOperationProgressSink)]
struct OnlyRecycled {
    told: Rc<RefCell<Told>>,
}

impl OnlyRecycled_Impl {
    fn because(&self, reason: impl FnOnce() -> String) {
        self.told.borrow_mut().why.get_or_insert_with(reason);
    }
}

impl IFileOperationProgressSink_Impl for OnlyRecycled_Impl {
    fn PreDeleteItem(&self, flags: u32, _: Ref<IShellItem>) -> Result<()> {
        if flags & TSF_DELETE_RECYCLE_IF_POSSIBLE.0.cast_unsigned() != 0 {
            return Ok(());
        }
        self.because(|| "it is turned off, missing on this drive, or too small".to_owned());
        Err(Error::from_hresult(E_ABORT))
    }
    fn PostDeleteItem(&self, _: u32, _: Ref<IShellItem>, result: HRESULT, in_bin: Ref<IShellItem>) -> Result<()> {
        if result.is_ok() && in_bin.is_none() {
            self.told.borrow_mut().not_in_bin = true;
        }
        if result.is_err() {
            self.because(|| {
                let said = result.message();
                // (Windows has no words for its copy engine's own codes)
                if said.is_empty() {
                    format!("Windows' error {:#010x}", result.0)
                } else {
                    said
                }
            });
        }
        Ok(())
    }

    // (the rest of what Windows tells: nothing to do)
    fn StartOperations(&self) -> Result<()> {
        Ok(())
    }
    fn FinishOperations(&self, _: HRESULT) -> Result<()> {
        Ok(())
    }
    fn PreRenameItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn PostRenameItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR, _: HRESULT, _: Ref<IShellItem>) -> Result<()> {
        Ok(())
    }
    fn PreMoveItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn PostMoveItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: Ref<IShellItem>,
        _: &PCWSTR,
        _: HRESULT,
        _: Ref<IShellItem>,
    ) -> Result<()> {
        Ok(())
    }
    fn PreCopyItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn PostCopyItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: Ref<IShellItem>,
        _: &PCWSTR,
        _: HRESULT,
        _: Ref<IShellItem>,
    ) -> Result<()> {
        Ok(())
    }
    fn PreNewItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn PostNewItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: &PCWSTR,
        _: &PCWSTR,
        _: u32,
        _: HRESULT,
        _: Ref<IShellItem>,
    ) -> Result<()> {
        Ok(())
    }
    fn UpdateProgress(&self, _: u32, _: u32) -> Result<()> {
        Ok(())
    }
    fn ResetTimer(&self) -> Result<()> {
        Ok(())
    }
    fn PauseTimer(&self) -> Result<()> {
        Ok(())
    }
    fn ResumeTimer(&self) -> Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shell_gets_a_plain_path() {
        assert_eq!(plain(Path::new(r"\\?\C:\Mods/A")), Path::new(r"C:\Mods\A"));
        assert_eq!(plain(Path::new(r"\\?\UNC\pc\share\A")), Path::new(r"\\pc\share\A"));
    }

    #[test]
    fn what_is_larger_than_the_bin_is_known_before() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("file");
        std::fs::write(&file, vec![0; 1 << 20]).unwrap();
        assert!(!exceeds(&file, 1) && !exceeds(tmp.path(), 1), "as large as the bin fits");
        crate::testing::files(tmp.path(), &[(r"in it\more", b"1".as_slice())]);
        assert!(!exceeds(&file, 1) && exceeds(tmp.path(), 1), "a folder counts with all in it");
        assert!(!exceeds(&tmp.path().join("gone"), 0));
    }

    /// Run by hand, with the bin turned on and off (its properties): it leaves a small file and a folder in it.
    #[test]
    #[ignore = "uses the Recycle Bin"]
    fn what_the_bin_does_not_take_stays() {
        let tmp = tempfile::tempdir().unwrap();
        let (file, folder) = (tmp.path().join("Stroma's test.txt"), tmp.path().join("Stroma's test"));
        crate::testing::files(
            tmp.path(),
            &[("Stroma's test.txt", b"file".as_slice()), (r"Stroma's test\in it.txt", b"in it")],
        );
        for path in [file, folder] {
            let put = put(&path);
            println!("{}: {put:?}", path.display());
            assert_eq!(put.is_err(), path.exists(), "gone only when the bin has it");
        }
    }
}
