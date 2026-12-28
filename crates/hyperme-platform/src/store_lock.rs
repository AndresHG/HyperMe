//! The one way to take the lock of a store: whoever waits for it holds up nobody else.
//!
//! A store's calls are short, and are made straight from async tasks. The one rebuild of an old file
//! ([`crate::deleted_words`]) holds the lock for as long as it takes. A task that waits for it on
//! its worker can stop the timers and connections of the whole app, a dictation's too: tokio leaves
//! them to one worker, and wakes no other when that one does not come back.

use std::sync::{Mutex, MutexGuard, PoisonError, TryLockError};

use tokio::runtime::{Handle, RuntimeFlavor};

/// Takes `lock`, also after a panic with it in hand. On a worker of the runtime, one that has to
/// wait first gives its other tasks to another thread; the caller goes on where it was, so nothing
/// changes order. A lock that is free costs nothing more.
pub fn lock<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    match lock.try_lock() {
        Ok(taken) => return taken,
        Err(TryLockError::Poisoned(e)) => return e.into_inner(),
        Err(TryLockError::WouldBlock) => {}
    }
    let wait = || lock.lock().unwrap_or_else(PoisonError::into_inner);
    // On a runtime of one thread `block_in_place` panics. It also does in a `LocalSet`, and in the
    // `block_on` of a one-thread runtime called where a handle of one with workers is entered: this
    // does not look for those two, and nothing in the repository waits for a store in them today.
    let has_workers = Handle::try_current()
        .is_ok_and(|runtime| runtime.runtime_flavor() == RuntimeFlavor::MultiThread);
    if has_workers {
        tokio::task::block_in_place(wait)
    } else {
        wait()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, mpsc};
    use std::time::Duration;

    use tokio::runtime::Builder;

    use super::*;

    /// With one worker, the timer of another task ends while a task waits for the lock.
    #[test]
    fn who_waits_for_a_store_holds_up_no_other_task() {
        let runtime = Builder::new_multi_thread()
            .worker_threads(1)
            .enable_time()
            .build()
            .unwrap();
        let store = Arc::new(Mutex::new(7));
        let held = store.lock().unwrap();
        let (tell, told) = mpsc::channel();
        let (waiting, timer) = (store.clone(), tell.clone());
        runtime.spawn(async move {
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_millis(10)).await;
                let _ = timer.send(0);
            });
            let _ = tell.send(*lock(&waiting));
        });
        let first = told.recv_timeout(Duration::from_secs(5));
        drop(held);
        assert_eq!(first, Ok(0), "the timer, with the lock still held");
        assert_eq!(
            told.recv_timeout(Duration::from_secs(5)),
            Ok(7),
            "then the lock"
        );
    }

    /// Where there is no other worker to give anything to, it waits as any lock does.
    #[test]
    fn it_waits_off_the_workers_too() {
        let waits = |wait: fn(&Mutex<u8>) -> u8| {
            let store = Arc::new(Mutex::new(7));
            let (holds, held) = mpsc::channel();
            let holder = store.clone();
            std::thread::spawn(move || {
                let _held = holder.lock().unwrap();
                holds.send(()).unwrap();
                std::thread::sleep(Duration::from_millis(50));
            });
            held.recv().unwrap();
            wait(&store)
        };
        assert_eq!(waits(|store| *lock(store)), 7, "outside a runtime");
        let on_one_thread = |store: &Mutex<u8>| {
            let runtime = Builder::new_current_thread().build().unwrap();
            runtime.block_on(async { *lock(store) })
        };
        assert_eq!(waits(on_one_thread), 7, "on a runtime of one thread");
    }
}
