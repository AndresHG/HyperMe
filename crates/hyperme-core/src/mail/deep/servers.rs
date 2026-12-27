//! The words of the card that asks before a project's tool servers start (spec 507, R-65, R-67).
//! The commands come from a file anyone who can change the project writes, so every part shows
//! whole and as what it is (AC-86).

use super::shown_exactly;
use crate::deep::Private;
use crate::deep::servers::{Left, Reach, Server};

/// Said of every server added to Claude Code for one project: which ones, HyperMe can't tell (O-14).
/// It follows "Nor", or "Not used:" when it is alone.
pub const NOT_READ: &str = "any server you added to Claude Code for this project only: \
    HyperMe doesn't read that file";

/// Said under the servers it asks about: his own settings are not opened either.
pub const CANT_TELL: &str =
    "If you turned one of these off in your own Claude Code settings, HyperMe can't tell";

/// The start card's line when a file of the project's settings can't be read or followed.
pub const UNREADABLE: &str = "Without its tool servers: HyperMe can't read their settings";

/// What a yes means (R-65). HyperMe never calls a command safe.
pub const A_PROGRAM_CAN: &str = "A program can do anything you can do on this Mac, as soon as it \
    starts. HyperMe decides which of its tools the agent may use, but can't see or stop what the \
    program does by itself.";

/// The card's first run in a project, or of a server that is new or changed.
#[derive(Debug, PartialEq, Eq)]
pub struct Asked {
    pub title: String,
    pub servers: Vec<Line>,
    pub not_used: Vec<NotUsed>,
    pub a_yes_covers: String,
}

/// A server the card names only to say why it is left out.
#[derive(PartialEq, Eq)]
pub struct NotUsed {
    /// May be any text, so it is drawn in marks of its own, like a [`Line`]'s parts.
    pub name: String,
    pub why: &'static str,
}

impl std::fmt::Debug for NotUsed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NotUsed")
            .field("why", &self.why)
            .finish_non_exhaustive()
    }
}

/// One server of the card.
#[derive(PartialEq, Eq)]
pub struct Line {
    pub name: String,
    pub does: &'static str,
    /// The command and each argument, or the address. Each is drawn in marks of its own, so that one
    /// can't pass for another or for the card's words.
    pub parts: Vec<String>,
    /// The variables it sets, as `NAME=value`, each drawn the same way.
    pub sets: Vec<String>,
}

impl std::fmt::Debug for Line {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Never the command (AC-83).
        f.debug_struct("Line")
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

/// The card for the servers that have no answer yet, never none. `answered` says that others of the
/// project have one, so these are new or changed.
pub fn asked(
    project: &str,
    new: &[&Server],
    left: &[(Private<String>, Left)],
    answered: bool,
) -> Asked {
    let project = super::shown(project);
    let servers = if new.len() == 1 { "server" } else { "servers" };
    let count = new.len();
    Asked {
        title: if answered {
            format!("{project} has {count} new or changed tool {servers}")
        } else {
            format!("{project} has {count} tool {servers} of its own")
        },
        servers: new.iter().map(|server| line(server)).collect(),
        not_used: left
            .iter()
            .map(|(name, why)| NotUsed {
                name: short(&exactly(&name.0)),
                why: why.words(),
            })
            .collect(),
        a_yes_covers: format!(
            "If you allow {}, every deep task in {project} starts {}. HyperMe asks again if these \
             lines change, not if the program behind them does.",
            if count == 1 { "it" } else { "them" },
            if count == 1 { "it" } else { "them" },
        ),
    }
}

/// The start card's line in later runs, for a project with servers a run may take, all with an answer.
pub fn later(allowed: &[&Server]) -> String {
    let names: Vec<&str> = allowed.iter().map(|server| server.name.as_str()).collect();
    match names.as_slice() {
        [] => "Without its tool servers, as you chose".to_owned(),
        [one] => format!("Also starts {one}, which you allowed"),
        [most @ .., last] => {
            format!(
                "Also starts {} and {last}, which you allowed",
                most.join(", ")
            )
        }
    }
}

/// The same for a project whose servers are all left out, but for the ones it turned off itself.
pub fn none(left: &[(Private<String>, Left)]) -> Option<String> {
    let why: Vec<String> = left
        .iter()
        .filter(|(_, why)| *why != Left::TurnedOff)
        // A name HyperMe can't use may be any text, so it does not stand among the card's words.
        .map(|(name, why)| match why {
            Left::Name => format!("one {}", why.words()),
            _ => format!("{} {}", name.0, why.words()),
        })
        .collect();
    (!why.is_empty()).then(|| format!("Without its tool servers: {}", why.join(", ")))
}

/// [`shown_exactly`], with two `\` for each one, so that a line break and the letters `\u{a}` do not
/// look the same.
fn exactly(text: &str) -> String {
    shown_exactly(&text.replace('\\', "\\\\"))
}

/// A name that is not used need not show to its end.
fn short(name: &str) -> String {
    match name.char_indices().nth(40) {
        Some((end, _)) => format!("{}…", &name[..end]),
        None => name.to_owned(),
    }
}

fn line(server: &Server) -> Line {
    let (does, parts, sets) = match &server.reach.0 {
        Reach::Program { command, args, env } => (
            "runs a program:",
            std::iter::once(command)
                .chain(args)
                .map(|part| exactly(part))
                .collect(),
            env.iter()
                .map(|(name, value)| exactly(&format!("{name}={value}")))
                .collect(),
        ),
        Reach::Address { url, .. } => ("connects to:", vec![exactly(url)], Vec::new()),
    };
    Line {
        name: server.name.clone(),
        does,
        parts,
        sets,
    }
}

#[cfg(test)]
mod tests;
