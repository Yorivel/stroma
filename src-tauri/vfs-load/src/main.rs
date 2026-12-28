//! `StromaLoad.exe`: puts the virtual file system's DLL into a program that is still paused, for a program of the other
//! kind, which can't (`stroma_vfs::inject`): a 32-bit tool that starts a 64-bit one, a 64-bit one that starts a 32-bit
//! program of .NET Framework. Built for both; the DLL lies beside it. Given the ids of the process and its first thread;
//! ends with 0 when the DLL is in.
#![windows_subsystem = "windows"] // (no console window, whoever starts it)

use std::process::ExitCode;

use windows::Win32::System::Threading::{OpenProcess, OpenThread, PROCESS_ALL_ACCESS, THREAD_ALL_ACCESS};

fn main() -> ExitCode {
    match put_in() {
        Some(()) => ExitCode::SUCCESS,
        None => ExitCode::FAILURE,
    }
}

fn put_in() -> Option<()> {
    let mut ids = std::env::args().skip(1).map_while(|id| id.parse::<u32>().ok());
    let (process, thread) = (ids.next()?, ids.next()?);
    let own = std::env::current_exe().ok()?;
    // SAFETY: the ids of a process its creator keeps paused, and waits for this one before it lets it run. The handles
    // are closed as this program ends.
    unsafe {
        let process = OpenProcess(PROCESS_ALL_ACCESS, false, process).ok()?;
        let thread = OpenThread(THREAD_ALL_ACCESS, false, thread).ok()?;
        stroma_vfs::inject::put_in(process, thread, own.parent()?).ok()
    }
}
