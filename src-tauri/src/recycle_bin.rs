//! Windows' Recycle Bin: a file or folder goes in, or stays where it is.
//!
//! Windows' own file operation deletes for good, without a word, what the bin doesn't take: with the bin turned off in its
//! properties, on a drive without one, for something larger than it. Its window would ask first, and Stroma shows none.
//! So the operation is stopped before it deletes such an item, as VS Code's is (Electron's `MoveItemToTrash`,
//! `platform_util_win.cc`: `PreDeleteItem` without `TSF_DELETE_RECYCLE_IF_POSSIBLE` aborts), and the user is asked.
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

/// Moves a file or folder to the Recycle Bin, whole. An error says why it didn't go in.
pub fn put(path: &Path) -> std::result::Result<(), String> {
    // SAFETY: COM is set up for this thread and torn down after, once all that `operate` made is dropped.
    let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) }.is_ok();
    let why = Rc::default();
    let done = operate(path, &why);
    if com {
        // SAFETY: as above.
        unsafe { CoUninitialize() };
    }
    let why = why.take();
    if let Some(why) = why {
        return Err(why);
    }
    done.map_err(|e| e.message())?;
    // (what counts, whatever Windows answered)
    if std::fs::symlink_metadata(path).is_ok() {
        return Err("Windows left it where it is".to_owned());
    }
    Ok(())
}

/// Lets Windows do it; `why` is told why an item stays.
fn operate(path: &Path, why: &Rc<RefCell<Option<String>>>) -> Result<()> {
    let name: Vec<u16> = plain(path).as_os_str().encode_wide().chain([0]).collect();
    // SAFETY: COM is set up (`put`); `name` is NUL-terminated and outlives the calls.
    unsafe {
        let operation: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL)?;
        // (the last: what would be destroyed instead, as it is too large, asks first; without a window it is left)
        operation.SetOperationFlags(FOF_NO_UI | FOFX_ADDUNDORECORD | FOFX_RECYCLEONDELETE | FOF_WANTNUKEWARNING)?;
        let item: IShellItem = SHCreateItemFromParsingName(PCWSTR(name.as_ptr()), None)?;
        let sink: IFileOperationProgressSink = OnlyRecycled { why: Rc::clone(why) }.into();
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
    why: Rc<RefCell<Option<String>>>,
}

impl OnlyRecycled_Impl {
    fn because(&self, reason: impl FnOnce() -> String) {
        self.why.borrow_mut().get_or_insert_with(reason);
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
            // (it is too late to ask; a report has to show it)
            log::error!("Windows deleted something for good that was to go to the Recycle Bin");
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
