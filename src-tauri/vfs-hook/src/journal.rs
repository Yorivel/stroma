//! What the programs of one session tell each other: a tool sees what a program it started made in `Game Output\`, or
//! deleted, and the other way round. Each keeps what it knows itself (`output.rs`, asked at every lookup) and writes its
//! changes, in order, into a piece of memory they share; [`Journal::state`] says at the cost of one read whether there
//! are new ones.
//!
//! The memory is named after the session ([`stroma_vfs::launch::SESSION_VAR`]) and lives as long as one of its programs
//! does. When it is full it starts again ([`Held::restart`]): who is behind then reads `Game Output\` itself.

use std::sync::atomic::{AtomicU64, Ordering};

use windows::core::HSTRING;
use windows::Win32::Foundation::{HANDLE, INVALID_HANDLE_VALUE, WAIT_ABANDONED, WAIT_OBJECT_0};
use windows::Win32::System::Memory::{CreateFileMappingW, MapViewOfFile, FILE_MAP_WRITE, PAGE_READWRITE};
use windows::Win32::System::Threading::{CreateMutexW, ReleaseMutex, WaitForSingleObject};

/// How long another program may hold the journal, in milliseconds: it writes a line. One stopped in the middle (by a
/// debugger) must not stop the others: they go on without it, and ask again without waiting ([`Journal::hold_now`]).
const WAIT: u32 = 2_000;
/// The bytes before the changes: the state.
const HEAD: usize = std::mem::size_of::<State>();

/// Something a program did in the game's folder, as the others need to know it (paths in the game's folder).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Change {
    /// Made in `Game Output\` (a folder when `dir`).
    Made { path: String, dir: bool },
    /// Deleted.
    Deleted { path: String },
    /// What was made at `from`, and under it, is at `to`.
    Moved { from: String, to: String },
}

impl Change {
    /// As the journal has it: its kind, the lengths of its two paths in units, the paths.
    fn units(&self) -> Option<Vec<u16>> {
        let (kind, first, second) = match self {
            Self::Made { path, dir } => (u16::from(*dir), path.as_str(), ""),
            Self::Deleted { path } => (2, path.as_str(), ""),
            Self::Moved { from, to } => (3, from.as_str(), to.as_str()),
        };
        let paths = [first, second].map(|path| path.encode_utf16().collect::<Vec<u16>>());
        let mut units = vec![kind, u16::try_from(paths[0].len()).ok()?, u16::try_from(paths[1].len()).ok()?];
        units.extend(paths.concat());
        Some(units)
    }

    /// The first change in `units`, and what follows it.
    fn first(units: &[u16]) -> Option<(Self, &[u16])> {
        let (&[kind, first, second], rest) = units.split_first_chunk::<3>()?;
        let (path, rest) = rest.split_at_checked(usize::from(first))?;
        let (to, rest) = rest.split_at_checked(usize::from(second))?;
        let path = String::from_utf16_lossy(path);
        let change = match kind {
            0 | 1 => Self::Made { path, dir: kind == 1 },
            2 => Self::Deleted { path },
            3 => Self::Moved { from: path, to: String::from_utf16_lossy(to) },
            _ => return None,
        };
        Some((change, rest))
    }
}

/// How far a program has read: which journal since the session began (the upper half), and how many units of it.
pub(crate) type State = u64;

const fn state(round: u32, units: u32) -> State {
    (round as u64) << 32 | units as u64
}

/// The session's journal.
pub(crate) struct Journal {
    /// The shared memory: the state, then the changes.
    memory: *mut State,
    /// How many units of changes fit.
    room: usize,
    mutex: HANDLE,
}

// SAFETY: the memory is only read and written through an atomic, or under the mutex ([`Held`]); the handle may be used
// from any thread.
unsafe impl Send for Journal {}
// SAFETY: as above.
unsafe impl Sync for Journal {}

impl Journal {
    /// The journal called `name`, of `size` bytes: made if it isn't there. None when Windows refuses (the program goes on
    /// by itself then).
    pub(crate) fn open(name: &str, size: u32) -> Option<Self> {
        let (memory, mutex) = (HSTRING::from(format!("Local\\{name}")), HSTRING::from(format!("Local\\{name} lock")));
        // SAFETY: NUL-terminated names alive for the calls; both handles are ours. The memory's stays open as
        // long as the program runs: the others find it by its name only while somebody has it open.
        unsafe {
            let section = CreateFileMappingW(INVALID_HANDLE_VALUE, None, PAGE_READWRITE, 0, size, &memory).ok()?;
            let view = MapViewOfFile(section, FILE_MAP_WRITE, 0, 0, size as usize);
            let view = std::ptr::NonNull::new(view.Value.cast::<State>())?;
            let mutex = CreateMutexW(None, false, &mutex).ok()?;
            Some(Self { memory: view.as_ptr(), room: (size as usize - HEAD) / 2, mutex })
        }
    }

    fn head(&self) -> &AtomicU64 {
        // SAFETY: the start of the mapped memory (aligned to a page), written only as this atomic by every program.
        unsafe { AtomicU64::from_ptr(self.memory) }
    }

    /// How far the journal is. New memory is zero: nothing yet.
    pub(crate) fn state(&self) -> State {
        self.head().load(Ordering::Acquire)
    }

    /// The journal for this thread alone; None when another program doesn't let go of it.
    pub(crate) fn hold(&self) -> Option<Held<'_>> {
        self.held_within(WAIT)
    }

    /// [`Self::hold`], without waiting for the other program.
    pub(crate) fn hold_now(&self) -> Option<Held<'_>> {
        self.held_within(0)
    }

    fn held_within(&self, milliseconds: u32) -> Option<Held<'_>> {
        // SAFETY: our mutex; released when the answer is dropped, on this thread.
        let got = unsafe { WaitForSingleObject(self.mutex, milliseconds) };
        // (abandoned: a program ended while it held it. A change it was writing isn't counted in the state)
        (got == WAIT_OBJECT_0 || got == WAIT_ABANDONED)
            .then_some(Held { journal: self, _thread: std::marker::PhantomData })
    }
}

/// A [`Journal`] no other thread or program reads or writes meanwhile.
pub(crate) struct Held<'a> {
    journal: &'a Journal,
    /// (a mutex is let go by the thread that took it)
    _thread: std::marker::PhantomData<*const ()>,
}

impl Drop for Held<'_> {
    fn drop(&mut self) {
        // SAFETY: held by this thread since `hold`.
        let _ = unsafe { ReleaseMutex(self.journal.mutex) };
    }
}

impl Held<'_> {
    /// The changes after `seen`; None when the journal has started again since: all of it counts then ([`Self::all`]).
    pub(crate) fn since(&self, seen: State) -> Option<Vec<Change>> {
        let now = self.journal.state();
        #[allow(clippy::cast_possible_truncation)] // (the lower half)
        (seen >> 32 == now >> 32).then(|| self.read(seen as u32 as usize))
    }

    /// All its changes.
    pub(crate) fn all(&self) -> Vec<Change> {
        self.read(0)
    }

    fn read(&self, from: usize) -> Vec<Change> {
        let end = self.end().min(self.journal.room);
        // SAFETY: inside the mapped memory (`room`), which nobody writes while it is held.
        let units = unsafe { std::slice::from_raw_parts(self.journal.memory.add(1).cast::<u16>(), end) };
        let mut rest = units.get(from..).unwrap_or_default();
        let mut changes = Vec::new();
        while let Some((change, after)) = Change::first(rest) {
            changes.push(change);
            rest = after;
        }
        changes
    }

    #[allow(clippy::cast_possible_truncation)] // (the lower half)
    fn end(&self) -> usize {
        self.journal.state() as u32 as usize
    }

    /// Writes `change` at the end; whether there was room.
    pub(crate) fn append(&self, change: &Change) -> bool {
        #[allow(clippy::cast_possible_truncation)] // (the upper half)
        let round = (self.journal.state() >> 32) as u32;
        self.write(round, self.end(), std::slice::from_ref(change))
    }

    /// Starts the journal again with `changes`; whether they fit.
    pub(crate) fn restart(&self, changes: &[Change]) -> bool {
        #[allow(clippy::cast_possible_truncation)] // (the upper half)
        let round = (self.journal.state() >> 32) as u32;
        self.write(round.wrapping_add(1), 0, changes)
    }

    fn write(&self, round: u32, at: usize, changes: &[Change]) -> bool {
        let Some(units) = changes.iter().map(Change::units).collect::<Option<Vec<_>>>() else { return false };
        let units = units.concat();
        let Some(end) = at.checked_add(units.len()).filter(|end| *end <= self.journal.room) else { return false };
        let Ok(end) = u32::try_from(end) else { return false };
        // SAFETY: `at` to `end` is inside the mapped memory, which nobody else reads or writes while it is held.
        unsafe {
            let to = self.journal.memory.add(1).cast::<u16>().add(at);
            std::ptr::copy_nonoverlapping(units.as_ptr(), to, units.len());
        }
        self.journal.head().store(state(round, end), Ordering::Release);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changes_are_read_as_they_were_written_and_a_full_journal_starts_again() {
        let name = format!("StromaVFS-test-{}", std::process::id());
        let (one, other) = (Journal::open(&name, 128).expect("(made)"), Journal::open(&name, 128).expect("(the same)"));
        let changes = [
            Change::Made { path: "Data\\ä.txt".into(), dir: false },
            Change::Moved { from: "a".into(), to: "b\\c".into() },
            Change::Deleted { path: "logs".into() },
        ];
        let held = one.hold().expect("(free)");
        assert!(changes.iter().all(|change| held.append(change)));
        drop(held);
        let held = other.hold().expect("(free again)");
        assert_eq!(held.since(0).as_deref(), Some(&changes[..]));
        let seen = other.state();
        assert_eq!(held.since(seen), Some(Vec::new()));
        assert!(!held.append(&Change::Deleted { path: "x".repeat(60) }), "no room left");
        assert_eq!(other.state(), seen, "nothing of it was written");
        assert!(held.restart(&changes[2..]));
        assert_eq!(held.since(seen), None);
        assert_eq!(held.all(), changes[2..]);
    }
}
