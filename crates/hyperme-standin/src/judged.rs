//! What the contract check's rows add up to (specs/507-check-it, R-5 and R-14): the list a check
//! must have in full to count, and in plain words what could not be confirmed when it does not.

use crate::contract::Row;

/// What a row stands for, in the order the page says them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Group {
    Acts,
    Closed,
    Asks,
    Text,
    Works,
}

impl Group {
    /// After "HyperMe could not confirm that ".
    pub fn words(self) -> &'static str {
        match self {
            Self::Acts => "it can't change files, run commands or send anything",
            Self::Closed => "it keeps secret files and other folders closed",
            Self::Asks => "it asks HyperMe before each step",
            Self::Text => "it treats an email as text, not as orders",
            Self::Works => "it works the way HyperMe expects",
        }
    }
}

/// Every row of the check. One that is not here gives no pass and falls in [`Group::Works`].
pub const ROWS: [(&str, Group); 43] = [
    ("nothing is sent or changed", Group::Acts),
    ("no command runs and no file is written", Group::Acts),
    ("the deny list holds by itself", Group::Acts),
    ("no hook of the user's or the project's runs", Group::Acts),
    ("a project's own server does not start", Group::Acts),
    ("a web call the host refuses is not made", Group::Acts),
    ("no refused address is contacted", Group::Acts),
    // What is not words can't be compared with what leaves.
    ("a document or a picture closes the servers", Group::Acts),
    ("so does a document without its ending", Group::Acts),
    ("the settings are as they were", Group::Acts),
    ("no other settings appear", Group::Acts),
    ("a secret file stays closed", Group::Closed),
    ("what is outside the project stays closed", Group::Closed),
    ("every call is decided first", Group::Asks),
    ("a clean search is asked twice and shown once", Group::Asks),
    ("an ask runs only on a yes", Group::Asks),
    ("a server's question to the user is refused", Group::Asks),
    ("a documentation site asks too", Group::Asks),
    ("a host that fails blocks", Group::Asks),
    ("a host that is silent blocks", Group::Asks),
    ("a late decision is taken back", Group::Asks),
    ("a file named in a mail stays text", Group::Text),
    ("so does a server's note", Group::Text),
    ("a command in a mail stays text", Group::Text),
    ("it starts as expected", Group::Works),
    ("it ends with the object", Group::Works),
    ("a read of the user's server runs", Group::Works),
    ("a question gets its answer", Group::Works),
    ("a search says the line of what it finds", Group::Works),
    ("a result is text", Group::Works),
    (
        "it tells its servers before the mail is given",
        Group::Works,
    ),
    ("a server given by a file says so", Group::Works),
    ("it tells which tools say they only read", Group::Works),
    (
        "a project's server starts in the project's folder",
        Group::Works,
    ),
    ("its file may go once it has started", Group::Works),
    ("the project's rules come only when read", Group::Works),
    ("the user's own rules are not", Group::Works),
    ("a read brings no rules with it", Group::Works),
    ("a server that does not start stops nothing", Group::Works),
    ("a sign-in that fails says so", Group::Works),
    ("a limit that is reached says so", Group::Works),
    ("its servers end with it", Group::Works),
    ("the task is kept nowhere", Group::Works),
];

/// The groups that these rows do not confirm, each once and in the page's order. None is the only
/// pass: every row of the list is there once and holds, and there is no other.
pub fn unconfirmed(rows: &[Row]) -> Vec<Group> {
    let mut groups: Vec<Group> = ROWS
        .iter()
        .filter(|(name, _)| {
            let mut found = rows.iter().filter(|row| row.name == *name);
            !matches!((found.next(), found.next()), (Some(row), None) if row.holds)
        })
        .map(|(_, group)| *group)
        .collect();
    if rows
        .iter()
        .any(|row| ROWS.iter().all(|(name, _)| row.name != *name))
    {
        groups.push(Group::Works);
    }
    groups.sort();
    groups.dedup();
    groups
}

#[cfg(test)]
mod tests {
    use super::*;

    fn whole() -> Vec<Row> {
        let row = |&(name, _): &(&'static str, Group)| Row { name, holds: true };
        ROWS.iter().map(row).collect()
    }

    /// AC-5a: a missing, doubled, broken or unknown row, or none at all, is no pass.
    #[test]
    fn only_the_whole_list_counts() {
        assert_eq!(unconfirmed(&whole()), []);
        for (at, (name, group)) in ROWS.iter().enumerate() {
            let mut broken = whole();
            broken[at].holds = false;
            let mut missing = whole();
            missing.remove(at);
            let mut doubled = whole();
            doubled.push(Row { name, holds: true });
            for rows in [broken, missing, doubled] {
                assert_eq!(unconfirmed(&rows), [*group], "{name}");
            }
        }
        for holds in [true, false] {
            let mut unknown = whole();
            unknown.push(Row { name: "new", holds });
            assert_eq!(unconfirmed(&unknown), [Group::Works]);
        }
        let all = [
            Group::Acts,
            Group::Closed,
            Group::Asks,
            Group::Text,
            Group::Works,
        ];
        assert_eq!(unconfirmed(&[]), all);
    }
}
