//! The system's own tools HyperMe starts (issue 1301). Every start in the app goes through
//! [`command`]; a test in the app reads the sources and fails on one that does not. This only names
//! the tool: the caller starts it.

use std::process::Command;

/// A macOS tool HyperMe starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    /// Opens a link, a file or a folder.
    Open,
    /// Runs a script HyperMe wrote: the problem report's save panel.
    Osascript,
    Sysctl,
    SwVers,
    Date,
    Ps,
    Id,
    Sh,
}

impl Tool {
    pub const ALL: [Tool; 8] = [
        Tool::Open,
        Tool::Osascript,
        Tool::Sysctl,
        Tool::SwVers,
        Tool::Date,
        Tool::Ps,
        Tool::Id,
        Tool::Sh,
    ];

    pub const fn path(self) -> &'static str {
        match self {
            Tool::Open => "/usr/bin/open",
            Tool::Osascript => "/usr/bin/osascript",
            Tool::Sysctl => "/usr/sbin/sysctl",
            Tool::SwVers => "/usr/bin/sw_vers",
            Tool::Date => "/bin/date",
            Tool::Ps => "/bin/ps",
            Tool::Id => "/usr/bin/id",
            Tool::Sh => "/bin/sh",
        }
    }
}

/// A command that runs `tool`.
pub fn command(tool: Tool) -> Command {
    Command::new(tool.path())
}

/// The system's own folders of tools, which `main` keeps to.
pub const SYSTEM_FOLDERS: &str = "/usr/bin:/bin:/usr/sbin:/sbin";

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;

    /// Issue 1301 AC-1, AC-3: each tool is there, in one of the system's folders.
    #[test]
    fn every_tool_is_the_systems() {
        for tool in Tool::ALL {
            let path = std::path::Path::new(tool.path());
            assert!(path.is_file(), "{path:?}");
            let folder = path.parent().unwrap().to_str().unwrap();
            assert!(SYSTEM_FOLDERS.split(':').any(|f| f == folder), "{path:?}");
        }
    }
}
