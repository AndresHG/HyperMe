//! Whether a folder is in a place that a cloud service syncs (spec 12, R-8 and R-144). `None` is "nobody
//! knows", never "it is not".

use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Service {
    ICloud,
    Dropbox,
    GoogleDrive,
    OneDrive,
    Box,
    /// Another one in the folder macOS has for them.
    Other,
}

impl Service {
    /// As it is said after "This folder is in".
    pub fn place(self) -> &'static str {
        match self {
            Self::ICloud => "iCloud Drive",
            Self::Dropbox => "Dropbox",
            Self::GoogleDrive => "Google Drive",
            Self::OneDrive => "OneDrive",
            Self::Box => "Box",
            Self::Other => "a place that a cloud service syncs",
        }
    }
}

/// The names of the services' folders begin so.
const NAMED: [(&str, Service); 5] = [
    ("Dropbox", Service::Dropbox),
    ("GoogleDrive", Service::GoogleDrive),
    ("Google Drive", Service::GoogleDrive),
    ("OneDrive", Service::OneDrive),
    ("Box", Service::Box),
];

/// The service that has `folder`, which may not be there yet, by where it really is: it, or a folder above
/// it, may be a link.
pub fn service_of(folder: &Path, home: &Path) -> Option<Service> {
    let name = folder.file_name()?;
    let folder = real(folder)?;
    // The usual one, with no link: nothing else is looked at.
    if folder == real(home)?.join(name) {
        return None;
    }
    let of = |place: &str| {
        let place = real(&home.join(place))?;
        folder.strip_prefix(place).ok().map(Path::to_path_buf)
    };
    // With "Desktop & Documents" on, these two are links out of iCloud's folder, to where they always were.
    let icloud = [
        "Library/Mobile Documents",
        "Library/Mobile Documents/com~apple~CloudDocs/Desktop",
        "Library/Mobile Documents/com~apple~CloudDocs/Documents",
    ];
    if icloud.iter().any(|place| of(place).is_some()) {
        return Some(Service::ICloud);
    }
    if let Some(within) = of("Library/CloudStorage") {
        let first = within.iter().next()?.to_string_lossy();
        // "Dropbox", or with the account after it: "OneDrive-Personal".
        let of_it = |name: &str| {
            let rest = first.strip_prefix(name);
            rest.is_some_and(|rest| !rest.starts_with(char::is_alphanumeric))
        };
        let named = NAMED.iter().find(|(name, _)| of_it(name));
        return Some(named.map_or(Service::Other, |(_, service)| *service));
    }
    // Where they were before macOS had a folder for them.
    let older = NAMED.iter().find(|(name, _)| of(name).is_some());
    older.map(|(_, service)| *service)
}

/// With no link in it. Of what is not there yet, the part that is.
fn real(path: &Path) -> Option<PathBuf> {
    path.ancestors().find_map(|part| {
        let rest = path.strip_prefix(part).ok()?;
        Some(part.canonicalize().ok()?.join(rest))
    })
}
