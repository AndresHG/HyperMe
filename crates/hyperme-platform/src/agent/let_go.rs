//! Starts a program that answers for itself (R-72). macOS lets what an app starts use the app's
//! own permissions, such as the microphone and Accessibility, unless the app lets go of it at the
//! start. The call that does it is not in Apple's documentation, so its effect is asked for each
//! time, while the program is still held: one that was not let go never runs.

use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::io;
use std::mem::transmute;
use std::os::unix::ffi::OsStrExt;
use std::ptr::null_mut;
use std::time::Duration;

use hyperme_core::deep::run::Command;
use tokio::time::Instant;

use super::{NotStarted, group};

/// How long the system may take to hold a program it has started.
const HELD: Duration = Duration::from_secs(2);

#[allow(unsafe_code)]
unsafe extern "C" {
    /// Documented by macOS, and not in `libc`: this open file of ours goes to the program.
    fn posix_spawn_file_actions_addinherit_np(
        files: *mut libc::posix_spawn_file_actions_t,
        file: c_int,
    ) -> c_int;
}

type Disclaim = unsafe extern "C" fn(*mut libc::posix_spawnattr_t, c_int) -> c_int;
type Responsible = unsafe extern "C" fn(libc::pid_t) -> libc::pid_t;

/// The two calls of macOS.
#[derive(Clone, Copy)]
pub(super) struct System {
    pub(super) disclaim: Disclaim,
    pub(super) responsible: Responsible,
}

impl System {
    pub(super) fn find() -> io::Result<System> {
        let disclaim = symbol(c"responsibility_spawnattrs_setdisclaim")?;
        let responsible = symbol(c"responsibility_get_pid_responsible_for_pid")?;
        // SAFETY: the types other programs call them with (R-72 names them). A wrong answer is one
        // that `check` refuses.
        #[allow(unsafe_code)]
        unsafe {
            Ok(System {
                disclaim: transmute::<*mut c_void, Disclaim>(disclaim),
                responsible: transmute::<*mut c_void, Responsible>(responsible),
            })
        }
    }

    /// Makes `start` replace itself with the program, held and let go, as its last step before the
    /// program: its pipes, its folder and its group are in place by then.
    pub(super) fn let_go(
        self,
        command: &Command,
        start: &mut tokio::process::Command,
    ) -> Result<(), NotStarted> {
        let ready = Ready::new(self, command)?;
        // SAFETY: `go` makes one call and asks for no memory, as a process just forked must.
        #[allow(unsafe_code)]
        unsafe {
            start.pre_exec(move || Err(ready.go()))
        };
        Ok(())
    }

    /// Whether `pid`, still held, answers for itself. Nothing of it has run when this ends.
    pub(super) async fn check(self, pid: libc::pid_t) -> io::Result<()> {
        let until = Instant::now() + HELD;
        while group::info(pid).is_none_or(|info| info.pbi_status != libc::SSTOP) {
            if Instant::now() >= until {
                return Err(io::Error::other("the program was not held at its start"));
            }
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
        // SAFETY: takes a number and gives one.
        #[allow(unsafe_code)]
        let who = unsafe { (self.responsible)(pid) };
        if who == pid {
            Ok(())
        } else {
            Err(io::Error::other("the program does not answer for itself"))
        }
    }
}

pub(super) fn symbol(name: &CStr) -> io::Result<*mut c_void> {
    // SAFETY: the name ends in a zero, and nothing is loaded.
    #[allow(unsafe_code)]
    let found = unsafe { libc::dlsym(libc::RTLD_DEFAULT, name.as_ptr()) };
    if found.is_null() {
        return Err(io::Error::other("this macOS cannot let go of a program"));
    }
    Ok(found)
}

/// All that the call needs, made before the fork. The pointers are into `_texts`.
struct Ready {
    args: Vec<*mut c_char>,
    env: Vec<*mut c_char>,
    attributes: libc::posix_spawnattr_t,
    files: libc::posix_spawn_file_actions_t,
    _texts: Vec<CString>,
}

// SAFETY: nothing changes it once it is made, and what it points to is its own.
#[allow(unsafe_code)]
unsafe impl Send for Ready {}
// SAFETY: as above.
#[allow(unsafe_code)]
unsafe impl Sync for Ready {}

impl Ready {
    fn new(system: System, command: &Command) -> Result<Ready, NotStarted> {
        // A text with a zero inside is an error here, never one argument less.
        let args = std::iter::once(command.program.as_os_str().as_bytes())
            .chain(command.args.iter().map(String::as_bytes))
            .map(CString::new)
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| NotStarted::Program(error.into()))?;
        // Only what the run gives it, never HyperMe's own environment (R-10).
        let env = command
            .env
            .iter()
            .map(|(name, value)| CString::new(format!("{name}={value}")))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| NotStarted::Program(error.into()))?;
        let pointers = |texts: &[CString]| {
            let all = texts.iter().map(|text| text.as_ptr().cast_mut());
            all.chain([null_mut()]).collect()
        };
        let mut ready = Ready {
            args: pointers(&args),
            env: pointers(&env),
            attributes: null_mut(),
            files: null_mut(),
            _texts: args.into_iter().chain(env).collect(),
        };
        // Of our open files, only its three pipes. SIGHUP ends it if HyperMe dies while it is
        // held, and HyperMe may have been started without it.
        let flags = libc::POSIX_SPAWN_SETEXEC
            | libc::POSIX_SPAWN_START_SUSPENDED
            | libc::POSIX_SPAWN_CLOEXEC_DEFAULT
            | libc::POSIX_SPAWN_SETSIGDEF;
        // SAFETY: the attributes and the files are made by the first calls, and are ours until
        // `drop`; the set of signals is one of numbers, for which zeros are a value.
        #[allow(unsafe_code)]
        unsafe {
            done(libc::posix_spawnattr_init(&mut ready.attributes))?;
            done(libc::posix_spawnattr_setflags(
                &mut ready.attributes,
                flags as libc::c_short,
            ))?;
            let mut signals: libc::sigset_t = std::mem::zeroed();
            libc::sigemptyset(&mut signals);
            libc::sigaddset(&mut signals, libc::SIGHUP);
            done(libc::posix_spawnattr_setsigdefault(
                &mut ready.attributes,
                &signals,
            ))?;
            done(libc::posix_spawn_file_actions_init(&mut ready.files))?;
            for file in 0..=2 {
                done(posix_spawn_file_actions_addinherit_np(
                    &mut ready.files,
                    file,
                ))?;
            }
            done((system.disclaim)(&mut ready.attributes, 1))?;
        }
        Ok(ready)
    }

    /// Becomes the program. It comes back only with why it could not.
    fn go(&self) -> io::Error {
        // SAFETY: every pointer is into memory this holds, and each list ends in a null.
        #[allow(unsafe_code)]
        let error = unsafe {
            libc::posix_spawn(
                null_mut(),
                self.args[0],
                &self.files,
                &self.attributes,
                self.args.as_ptr(),
                self.env.as_ptr(),
            )
        };
        io::Error::from_raw_os_error(error)
    }
}

impl Drop for Ready {
    fn drop(&mut self) {
        if !self.attributes.is_null() {
            // SAFETY: made in `new` and freed once, here.
            #[allow(unsafe_code)]
            unsafe {
                libc::posix_spawnattr_destroy(&mut self.attributes)
            };
        }
        if !self.files.is_null() {
            // SAFETY: as above.
            #[allow(unsafe_code)]
            unsafe {
                libc::posix_spawn_file_actions_destroy(&mut self.files)
            };
        }
    }
}

fn done(error: c_int) -> Result<(), NotStarted> {
    match error {
        0 => Ok(()),
        error => Err(NotStarted::NotLetGo(io::Error::from_raw_os_error(error))),
    }
}
