//! Issue 507: does a program that an app starts get the app's microphone and Accessibility
//! permissions, and does letting go of it ("disclaiming") prevent that?
//!
//! This one file plays the app (inside a bundle that holds the permissions, or one that does not)
//! and the agent between the app and a tool server. rig/probe/run-children.sh runs it.
//!
//!   holder run WAY DIR AGENT PROGRAM ARG...   start PROGRAM the given WAY, say how it went in DIR
//!   holder agent PROGRAM ARG...               start PROGRAM and wait, as an agent starts a server
//!   holder mechanics                          the ways, on /bin/sleep: asks for no permission, so
//!                                             it may run on any Mac
//!
//!   rustc --edition 2024 -O rig/probe/Holder.rs -o holder

use std::ffi::{CString, c_char, c_int, c_short, c_void};
use std::io::{Error, Read};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, ExitCode, Stdio};
use std::time::{Duration, Instant};

/// Darwin's own number for "replace this process, start no other" (spawn.h).
const POSIX_SPAWN_SETEXEC: c_short = 0x0040;

unsafe extern "C" {
    fn posix_spawnattr_init(attributes: *mut *mut c_void) -> c_int;
    fn posix_spawnattr_setflags(attributes: *mut *mut c_void, flags: c_short) -> c_int;
    fn posix_spawn(
        pid: *mut c_int,
        path: *const c_char,
        files: *const c_void,
        attributes: *const *mut c_void,
        args: *const *const c_char,
        env: *const *const c_char,
    ) -> c_int;
    fn dlsym(library: *mut c_void, name: *const c_char) -> *mut c_void;
    fn getpgid(pid: c_int) -> c_int;
}

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXIsProcessTrusted() -> u8;
}

/// A function of the system that Apple does not document. None when this macOS has no such one.
fn undocumented(name: &str) -> Option<*mut c_void> {
    let name = CString::new(name).ok()?;
    // RTLD_DEFAULT is -2 on Darwin.
    let found = unsafe { dlsym(-2isize as *mut c_void, name.as_ptr()) };
    (!found.is_null()).then_some(found)
}

/// The process the system asks about when `pid` wants something protected.
fn responsible(pid: u32) -> c_int {
    let Some(ask) = undocumented("responsibility_get_pid_responsible_for_pid") else {
        return -1;
    };
    let ask: extern "C" fn(c_int) -> c_int = unsafe { std::mem::transmute(ask) };
    ask(pid as c_int)
}

/// A command as HyperMe's runner starts an agent: pipes, a group of its own.
fn command(program: &str, args: &[String]) -> Command {
    let mut command = Command::new(program);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0);
    command
}

fn c_strings(texts: impl Iterator<Item = Vec<u8>>) -> Vec<CString> {
    texts.filter_map(|text| CString::new(text).ok()).collect()
}

/// The pointers a C call wants, with the null at the end. They live as long as the program does.
fn pointers(texts: Vec<CString>) -> &'static [*const c_char] {
    let texts: &'static [CString] = Box::leak(texts.into_boxed_slice());
    let mut all: Vec<*const c_char> = texts.iter().map(|text| text.as_ptr()).collect();
    all.push(std::ptr::null());
    Box::leak(all.into_boxed_slice())
}

/// The same command, no longer the app's responsibility. The new process, already with its pipes
/// and its group, replaces itself with the program and lets go of the app in the same call. It
/// never goes on without: any failure is a program that did not start.
fn let_go(command: &mut Command) -> Result<(), Error> {
    let disclaim = undocumented("responsibility_spawnattrs_setdisclaim")
        .ok_or_else(|| Error::other("this macOS has no way to let go"))?;
    let disclaim: extern "C" fn(*mut *mut c_void, c_int) -> c_int =
        unsafe { std::mem::transmute(disclaim) };
    let program = command.get_program().as_bytes().to_vec();
    let args = command.get_args().map(|arg| arg.as_bytes().to_vec());
    let args = pointers(c_strings(std::iter::once(program).chain(args)));
    let env =
        std::env::vars_os().map(|(name, value)| [name.as_bytes(), b"=", value.as_bytes()].concat());
    let env = pointers(c_strings(env));

    let mut attributes: *mut c_void = std::ptr::null_mut();
    let ready = unsafe {
        [
            posix_spawnattr_init(&mut attributes),
            posix_spawnattr_setflags(&mut attributes, POSIX_SPAWN_SETEXEC),
            disclaim(&mut attributes, 1),
        ]
    };
    if let Some(error) = ready.into_iter().find(|&error| error != 0) {
        return Err(Error::from_raw_os_error(error));
    }
    let (args, env, attributes) = (
        args.as_ptr() as usize,
        env.as_ptr() as usize,
        attributes as usize,
    );
    // Everything is made ready above: after the fork there is one call and no memory is asked for.
    unsafe {
        command.pre_exec(move || {
            let attributes = attributes as *mut c_void;
            let args = args as *const *const c_char;
            let error = posix_spawn(
                std::ptr::null_mut(),
                *args,
                std::ptr::null(),
                &attributes,
                args,
                env as *const *const c_char,
            );
            Err(Error::from_raw_os_error(error))
        });
    }
    Ok(())
}

/// WAY is `plain` or `let-go`, with `-agent` when the agent stands between the two.
fn start(way: &str, agent: &str, program: &str, args: &[String]) -> Result<Child, Error> {
    let (way, between) = match way.strip_suffix("-agent") {
        Some(way) => (way, true),
        None => (way, false),
    };
    let mut command = if between {
        let mut all = vec!["agent".to_owned(), program.to_owned()];
        all.extend_from_slice(args);
        command(agent, &all)
    } else {
        command(program, args)
    };
    match way {
        "plain" => {}
        "let-go" => let_go(&mut command)?,
        _ => return Err(Error::other("no such way")),
    }
    command.spawn()
}

/// Waits, and ends a program that hangs: one that waits on a permission prompt does.
fn ended(child: &mut Child, limit: Duration) -> String {
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return status.to_string(),
            Ok(None) if started.elapsed() < limit => std::thread::sleep(Duration::from_millis(50)),
            Ok(None) => {
                // The whole group: the program may stand behind the agent.
                let _ = Command::new("/bin/kill")
                    .args(["-9", "--", &format!("-{}", child.id())])
                    .status();
                let _ = child.wait();
                return "ended by the probe: it hung".to_owned();
            }
            Err(error) => return error.to_string(),
        }
    }
}

fn run(way: &str, dir: &str, agent: &str, program: &str, args: &[String]) -> ExitCode {
    let own = std::process::id();
    let trusted = unsafe { AXIsProcessTrusted() } != 0;
    let (whose, group, how) = match start(way, agent, program, args) {
        Ok(mut child) => {
            std::thread::sleep(Duration::from_millis(100));
            let whose = match responsible(child.id()) {
                pid if pid == own as c_int => "the app",
                pid if pid == child.id() as c_int => "itself",
                _ => "another",
            };
            let group = unsafe { getpgid(child.id() as c_int) } == child.id() as c_int;
            (whose, group, ended(&mut child, Duration::from_secs(20)))
        }
        Err(error) => ("nobody", false, format!("not started: {error}")),
    };
    let line = format!(
        "{{\"way\":\"{way}\",\"app_trusted\":{trusted},\"responsible\":\"{whose}\",\"own_group\":{group},\"ended\":{how:?}}}\n"
    );
    match std::fs::write(format!("{dir}/holder.json"), line) {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::FAILURE,
    }
}

/// That letting go changes who answers for the program and nothing else of how it runs.
fn mechanics() -> Result<(), String> {
    let me = std::env::current_exe().map_err(|error| error.to_string())?;
    let me = me.to_string_lossy();
    for (way, own) in [
        ("plain", false),
        ("let-go", true),
        ("plain-agent", false),
        ("let-go-agent", true),
    ] {
        let mut child = start(way, &me, "/bin/sleep", &["1".to_owned()])
            .map_err(|error| format!("{way}: {error}"))?;
        std::thread::sleep(Duration::from_millis(200));
        let pid = child.id() as c_int;
        if (responsible(child.id()) == pid) != own {
            return Err(format!(
                "{way}: {} answers for {pid}",
                responsible(child.id())
            ));
        }
        if unsafe { getpgid(pid) } != pid {
            return Err(format!("{way}: it has no group of its own"));
        }
        if way.ends_with("-agent") {
            let server = Command::new("/usr/bin/pgrep")
                .args(["-P", &pid.to_string()])
                .output();
            let server =
                String::from_utf8_lossy(&server.map_err(|error| error.to_string())?.stdout)
                    .trim()
                    .parse::<u32>();
            let server = server.map_err(|_| format!("{way}: the agent started nothing"))?;
            if (responsible(server) == pid) != own {
                return Err(format!(
                    "{way}: {} answers for the server",
                    responsible(server)
                ));
            }
        }
        if child.wait().map_err(|error| error.to_string())?.code() != Some(0) {
            return Err(format!("{way}: it did not end well"));
        }
        println!("ok {way}");
    }
    let mut child = start("let-go", "", "/bin/echo", &["a word".to_owned()])
        .map_err(|error| error.to_string())?;
    let mut said = String::new();
    let _ = child
        .stdout
        .take()
        .map(|mut out| out.read_to_string(&mut said));
    let _ = child.wait();
    if said != "a word\n" {
        return Err(format!("the pipe gave {said:?}"));
    }
    println!("ok its pipe and its arguments");
    if start("let-go", "", "/nowhere/program", &[]).is_ok() {
        return Err("a program that is not there started".to_owned());
    }
    println!("ok a program that is not there does not start");
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["run", way, dir, agent, program, ..] => run(way, dir, agent, program, &args[5..]),
        ["agent", program, ..] => match Command::new(program).args(&args[2..]).status() {
            Ok(status) if status.success() => ExitCode::SUCCESS,
            _ => ExitCode::FAILURE,
        },
        ["mechanics"] => match mechanics() {
            Ok(()) => ExitCode::SUCCESS,
            Err(why) => {
                eprintln!("not ok {why}");
                ExitCode::FAILURE
            }
        },
        _ => {
            eprintln!(
                "usage: holder run WAY DIR AGENT PROGRAM ARG... | agent PROGRAM ARG... | mechanics"
            );
            ExitCode::from(64)
        }
    }
}
