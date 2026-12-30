//! Work on many things at a time, for the app and its plugins.

/// `each` of `items`, several at a time, the answers in their order: for reading many small files, where most of the time is
/// waiting for the disk (#150).
pub fn at_once<T: Sync, R: Send>(items: &[T], each: impl Fn(&T) -> R + Sync) -> Vec<R> {
    const AT_ONCE: usize = 8;
    let next = std::sync::atomic::AtomicUsize::new(0);
    let some = || {
        let mut done = Vec::new();
        loop {
            let at = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let Some(item) = items.get(at) else { return done };
            done.push((at, each(item)));
        }
    };
    let threads = std::thread::available_parallelism().map_or(1, usize::from).min(AT_ONCE).min(items.len());
    if threads < 2 {
        return items.iter().map(each).collect();
    }
    let mut all: Vec<(usize, R)> = std::thread::scope(|scope| {
        let threads: Vec<_> = (0..threads).map(|_| scope.spawn(some)).collect();
        let done =
            |thread: std::thread::ScopedJoinHandle<_>| thread.join().unwrap_or_else(|e| std::panic::resume_unwind(e));
        threads.into_iter().flat_map(done).collect()
    });
    all.sort_by_key(|&(at, _)| at);
    all.into_iter().map(|(_, answer)| answer).collect()
}

#[cfg(test)]
mod tests {
    use super::at_once;

    #[test]
    fn many_at_once_answer_in_their_order() {
        let items: Vec<u32> = (0..500).collect();
        assert_eq!(at_once(&items, |n| n * 2), items.iter().map(|n| n * 2).collect::<Vec<_>>());
        assert_eq!(at_once(&[], |n: &u32| *n), [0_u32; 0]);
    }
}
