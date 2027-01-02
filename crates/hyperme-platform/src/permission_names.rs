//! What System Settings calls the permission to write in other apps, and how it is given there, for
//! the macOS that is running (#1550). The one place in the code that knows: the walkthrough, Setup
//! check and the missing-permission card all read it. Input Monitoring and Microphone are called the
//! same in every version HyperMe runs on.

/// The permission to write in other apps, in one version of macOS.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Writing {
    pub name: &'static str,
    /// What the person does in the page that opens, when switching HyperMe on in a list is not all.
    /// macOS 27.3 also offers chosen apps alone, and then a paste may be lost with no error (#1550).
    pub steps: Option<&'static str>,
    /// The System Settings page.
    pub link: &'static str,
}

const ACCESSIBILITY: Writing = Writing {
    name: "Accessibility",
    steps: None,
    link: "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility",
};

/// Apple split Accessibility in two in 27.3 (<https://support.apple.com/en-us/149699>, read on
/// 30 December 2026). It gives no link to the new page, so ours opens the list that holds it. Not
/// seen on a Mac yet.
const OVERRIDE: Writing = Writing {
    name: "System & App Protection Override",
    steps: Some(
        "Open System & App Protection Override, click + and add HyperMe. Choose “Bypass System Protections”, not “Choose Apps”, then “Allow System & App Protection Override”.",
    ),
    link: "x-apple.systempreferences:com.apple.preference.security?Privacy",
};

/// The names of macOS `version`, major and minor.
pub fn writing_on(version: (isize, isize)) -> &'static Writing {
    if version >= (27, 3) {
        &OVERRIDE
    } else {
        &ACCESSIBILITY
    }
}

/// The names of the macOS that is running.
#[cfg(target_os = "macos")]
pub fn writing() -> &'static Writing {
    static RUNNING: std::sync::OnceLock<&Writing> = std::sync::OnceLock::new();
    RUNNING.get_or_init(|| {
        let version = objc2_foundation::NSProcessInfo::processInfo().operatingSystemVersion();
        writing_on((version.majorVersion, version.minorVersion))
    })
}

#[cfg(not(target_os = "macos"))]
pub fn writing() -> &'static Writing {
    &ACCESSIBILITY
}

#[cfg(test)]
mod tests {
    use super::*;

    /// #1550: each macOS has its own name for it, and its own steps.
    #[test]
    fn names_by_macos_version() {
        for version in [(14, 2), (15, 0), (26, 6), (27, 0), (27, 2)] {
            assert_eq!(writing_on(version).name, "Accessibility", "{version:?}");
            assert_eq!(writing_on(version).steps, None);
            assert!(writing_on(version).link.ends_with("?Privacy_Accessibility"));
        }
        for version in [(27, 3), (27, 4), (28, 0)] {
            let writing = writing_on(version);
            assert_eq!(
                writing.name, "System & App Protection Override",
                "{version:?}"
            );
            assert!(writing.steps.unwrap().contains(writing.name));
            assert!(writing.link.ends_with("?Privacy"));
        }
    }
}
