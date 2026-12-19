//! The Commands model setting and Automatic (specs/1037-commands-model, R-11, R-12, R-12a): which
//! model runs voice commands, worked out once from the config and the keys, so every reader
//! asks this one function and never `Config::task` for the commands row.

use super::*;

/// The time the command deadline keeps for speech to text when scores are read (spec 1037,
/// "Speech allowance"): Speechmatics' release-to-text p90 of 226 ms, rounded up.
pub const SPEECH_ALLOWANCE_MS: u64 = 250;

/// Shares right this close to the highest count as equal (R-12, step 3): one point.
const ONE_POINT: f64 = 0.01;

/// The model that runs voice commands, how it was chosen, and its joined score at the level it
/// runs at, when one was measured (R-12a).
#[derive(Debug, Clone, PartialEq)]
pub struct CommandsChoice {
    pub task: ResolvedTask,
    pub how: How,
    pub score: Option<CommandScore>,
}

/// How [`CommandsChoice::task`] was chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum How {
    /// The person picked it: `config.toml` has `[models.commands]` (R-11).
    Picked,
    /// Automatic chose a scored model on a provider with a key (R-12).
    Automatic,
    /// Automatic found no candidate: the default model, with today's split (R-12, step 5).
    Unmeasured,
}

/// The Commands model (R-11, R-12). With `[models.commands]` it is that pick, as
/// [`Config::task`] reads it (a section with only `reasoning` is the default model at that
/// level). Without it, Automatic: the most accurate scored model on a provider `has_key`
/// accepts, within the command deadline, then the cheapest, then the fastest. `has_key` is
/// whether a provider has a key or needs none.
pub fn automatic_commands(config: &Config, has_key: &dyn Fn(&str) -> bool) -> CommandsChoice {
    if config.models.contains_key(Task::Commands.key()) {
        let task = config.task(Task::Commands);
        let score = task
            .reasoning
            .as_deref()
            .and_then(|level| config.command_score(&task.provider, &task.model, level))
            .cloned();
        return CommandsChoice {
            task,
            how: How::Picked,
            score,
        };
    }
    let deadline = config.commands.deadline_ms;
    let share = |s: &CommandScore| f64::from(s.right) / f64::from(s.answers);
    let candidates: Vec<(&str, &ProviderEntry, &ModelEntry, &CommandScore)> = config
        .providers
        .iter()
        .filter(|(id, entry)| entry.roles.contains(&Role::Commands) && has_key(id))
        .flat_map(|(id, entry)| {
            entry
                .models
                .iter()
                .filter(|m| m.tools)
                .flat_map(move |m| m.commands.iter().map(move |s| (id.as_str(), entry, m, s)))
        })
        .filter(|(_, _, _, s)| {
            s.split == JOINED && s.answers > 0 && s.p90_ms + SPEECH_ALLOWANCE_MS <= deadline
        })
        .collect();
    let best = candidates
        .iter()
        .map(|(_, _, _, s)| share(s))
        .fold(f64::NEG_INFINITY, f64::max);
    let chosen = candidates
        .into_iter()
        // A small margin, so a share exactly one point below the highest counts as equal.
        .filter(|(_, _, _, s)| best - share(s) <= ONE_POINT + 1e-9)
        .min_by(|a, b| {
            a.3.usd_per_command
                .total_cmp(&b.3.usd_per_command)
                .then(a.3.p50_ms.cmp(&b.3.p50_ms))
        });
    match chosen {
        Some((provider, entry, model, score)) => CommandsChoice {
            task: ResolvedTask {
                provider: provider.to_owned(),
                model: model.id.clone(),
                endpoint: entry.endpoint.clone(),
                reasoning: Some(score.reasoning.clone()),
                section: Task::Commands.section(),
            },
            how: How::Automatic,
            score: Some(score.clone()),
        },
        None => CommandsChoice {
            task: config.task(Task::Commands),
            how: How::Unmeasured,
            score: None,
        },
    }
}
