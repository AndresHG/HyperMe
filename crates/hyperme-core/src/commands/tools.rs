//! The command tool registry (specs/27-voice-commands, R-7, R-13, R-14) and the check of the
//! model's tool call (R-10, R-23).
//!
//! A tool is one thing a command can do: a name, a one-line description, typed fields (a JSON
//! schema, as MCP and the model APIs use) and a class that sets what the card does. Built-in
//! tools live here; connector tools come from the MCP servers the user added, listed by the
//! client in `hyperme-providers` and handed in as [`ListedTool`]s. A connector tool's class
//! comes from its connector's tool switches (`registry.rs`), never from the model.

use std::fmt;
use std::sync::Arc;

use serde_json::{Value, json};

use crate::registry::{Action, Connector, ToolAccess, glob};

/// What the card does with a tool (R-13).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolClass {
    /// Changes only HyperMe's own data: runs at once, done card, ⌘Z to undo.
    Local,
    /// Creates or changes something outside the Mac: preview card, ↵ runs it (the gate in
    /// `actions.rs`).
    Outside,
    /// Only reads.
    Read,
}

/// Where a tool comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ToolSource {
    BuiltIn,
    /// A connector's MCP tool: the connector id and the tool's own name on its server.
    Connector {
        connector: String,
        tool: String,
    },
}

/// One tool commands can call.
#[derive(Debug, Clone)]
pub struct Tool {
    /// The name the model sees. A connector tool's is `<connector>__<tool>`, so two servers'
    /// tools never collide with each other or with a built-in.
    pub name: String,
    pub description: String,
    /// The typed fields, as a JSON schema for an object.
    pub schema: Value,
    pub class: ToolClass,
    pub source: ToolSource,
    validator: Arc<jsonschema::Validator>,
}

impl Tool {
    /// The tool, or `None` when its schema does not compile.
    pub(crate) fn new(
        name: String,
        description: String,
        schema: Value,
        class: ToolClass,
        source: ToolSource,
    ) -> Option<Tool> {
        // Formats are checked too, so `"format": "date"` refuses "tomorrow". No remote `$ref`
        // is fetched: the crate is built without its HTTP and file resolvers.
        let validator = jsonschema::options()
            .should_validate_formats(true)
            .build(&schema)
            .ok()?;
        Some(Tool {
            name,
            description,
            schema,
            class,
            source,
            validator: Arc::new(validator),
        })
    }
}

impl Tool {
    /// The arguments fit the tool's schema.
    pub fn accepts(&self, arguments: &Value) -> bool {
        self.validator.is_valid(arguments)
    }

    /// A built-in read tool outside the command registry, such as Chat's `day_context`
    /// (spec 271, R-15); `None` when its schema does not compile.
    pub fn read_tool(name: &str, description: &str, schema: Value) -> Option<Tool> {
        Tool::new(
            name.to_owned(),
            description.to_owned(),
            schema,
            ToolClass::Read,
            ToolSource::BuiltIn,
        )
    }

    /// A read HyperMe gives the agent over a connector's own tool `tool`, under a name and with
    /// fields of its own (spec 922, R-16); `None` when its schema does not compile. Whether it
    /// may run is `agent::access`'s to say, by the connector's tool.
    pub fn read_over(
        connector: &str,
        tool: &str,
        name: &str,
        description: &str,
        schema: Value,
    ) -> Option<Tool> {
        Tool::new(
            name.to_owned(),
            description.to_owned(),
            schema,
            ToolClass::Read,
            ToolSource::Connector {
                connector: connector.to_owned(),
                tool: tool.to_owned(),
            },
        )
    }
}

/// A tool as an MCP server lists it (`tools/list`): what the client hands in.
#[derive(Debug, Clone, PartialEq)]
pub struct ListedTool {
    pub name: String,
    pub description: String,
    pub input_schema: Value,
}

/// The tools commands can call: the built-ins, then each connector's.
#[derive(Debug, Clone)]
pub struct ToolRegistry {
    tools: Vec<Tool>,
}

/// A date said as words comes back twice (R-11): the words, and the model's ISO value, which
/// `check` (a schema fragment) holds to its form.
pub(crate) fn when(words: &str, iso: &str, check: Value) -> [(String, Value); 2] {
    let mut value = json!({"type": "string", "description": "The same as an ISO 8601 value in the user's time zone."});
    if let (Some(value), Value::Object(check)) = (value.as_object_mut(), check) {
        value.extend(check);
    }
    [
        (
            words.to_owned(),
            json!({"type": "string", "description": "The day or time as said, such as \"tomorrow at 10\" or \"el lunes\"."}),
        ),
        (iso.to_owned(), value),
    ]
}

/// An ISO 8601 day, alone or with its time: "due Friday" and "remind me on Thursday" name no hour
/// (specs/1291-alerts, R-22). The offset may be missing: models often leave it out, and the app reads
/// a value without one in the user's time zone (R-11). The `date-time` format would refuse those, so
/// the whole call would fail.
const DATE_MAYBE_TIME: &str =
    r"^\d{4}-\d{2}-\d{2}(T\d{2}:\d{2}(:\d{2}(\.\d+)?)?(Z|[+-]\d{2}:\d{2})?)?$";

pub(crate) fn object(properties: Vec<(String, Value)>, required: &[&str]) -> Value {
    json!({
        "type": "object",
        "properties": properties.into_iter().collect::<serde_json::Map<_, _>>(),
        "required": required,
        "additionalProperties": false,
    })
}

/// A text field.
pub(crate) fn text(name: &str, description: &str) -> (String, Value) {
    (
        name.to_owned(),
        json!({"type": "string", "description": description}),
    )
}

/// The fields a task can be given or changed by voice (specs/92-daily-tasks, R-2, R-4, R-9;
/// specs/1291-alerts, R-40).
fn task_fields() -> Vec<(String, Value)> {
    let mut fields = vec![text("notes", "Anything else said about the task.")];
    fields.extend(when("day", "day_iso", json!({"format": "date"})));
    fields.extend(when("due", "due_iso", json!({"pattern": DATE_MAYBE_TIME})));
    let [_, remind_iso] = when("remind", "remind_iso", json!({"pattern": DATE_MAYBE_TIME}));
    fields.push(text(
        "remind",
        "For \"remind me\": when to bring it back, as said (\"on Thursday\", \"at 5\", \"en media hora\", \"later\"). Never put that in day or due.",
    ));
    fields.push(remind_iso);
    fields.push(text(
        "after",
        "The task this one waits for, as said (\"after the insurance call\").",
    ));
    fields
}

fn built_ins() -> Vec<(&'static str, &'static str, Value, ToolClass)> {
    let mut new_task = vec![text("title", "The task, in the user's words.")];
    new_task.extend(task_fields());
    let mut change = vec![
        text(
            "task",
            "Which open task, as said (\"the report\", \"the dentist\"), or \"it\" when it has no name (\"remind me of it\", \"recuérdamelo\").",
        ),
        text("title", "A new title, when the user renames it."),
    ];
    change.extend(task_fields());
    vec![
        (
            "just_dictation",
            "Not a command: paste the words as dictation.",
            object(vec![], &[]),
            ToolClass::Local,
        ),
        (
            "answer",
            "Answer a question in the Chat tab.",
            object(
                vec![text("question", "The question, as asked.")],
                &["question"],
            ),
            ToolClass::Read,
        ),
        (
            "add_tasks",
            "Add one task or reminder, or a chain where each waits for the one before.",
            object(
                vec![
                    (
                        "tasks".to_owned(),
                        json!({"type": "array", "minItems": 1, "items": object(new_task, &["title"])}),
                    ),
                    (
                        "chain".to_owned(),
                        json!({"type": "boolean", "description": "True for \"first X, then Y\": each task waits for the one before."}),
                    ),
                ],
                &["tasks"],
            ),
            ToolClass::Local,
        ),
        (
            "update_task",
            "Change an open task: move it, rename it, set its due or what it waits for, or bring it back later (\"remind me of the budget at 5\").",
            object(change, &["task"]),
            ToolClass::Local,
        ),
        (
            "finish_task",
            "Mark an open task done, or drop it.",
            object(
                vec![
                    text("task", "Which open task, as said."),
                    (
                        "how".to_owned(),
                        json!({"type": "string", "enum": ["done", "dropped"]}),
                    ),
                ],
                &["task", "how"],
            ),
            ToolClass::Local,
        ),
        (
            "today",
            "Show today's tasks and what is next.",
            object(vec![], &[]),
            ToolClass::Read,
        ),
    ]
}

/// The built-in tools Settings can turn off (R-27): every one but `just_dictation`.
pub const SWITCHABLE: [&str; 6] = [
    "answer",
    "today",
    "add_tasks",
    "update_task",
    "finish_task",
    "create_ticket",
];

impl ToolRegistry {
    /// The registry without the tools named in `off` (`commands.off`, R-27).
    pub fn without(mut self, off: &[String]) -> ToolRegistry {
        self.tools.retain(|tool| !off.contains(&tool.name));
        self
    }

    /// The built-in tools: `just_dictation`, `answer` and the task tools (R-7, R-30a).
    pub fn built_in() -> ToolRegistry {
        let tools = built_ins()
            .into_iter()
            .map(|(name, description, schema, class)| {
                Tool::new(
                    name.to_owned(),
                    description.to_owned(),
                    schema,
                    class,
                    ToolSource::BuiltIn,
                )
                .expect("the built-in schemas compile")
            })
            .collect();
        ToolRegistry { tools }
    }

    /// Adds `connector`'s tools as its server listed them. Read tools stay read and "ask
    /// before" tools are outside (R-14); tools switched off or forbidden, tools a `plan_only`
    /// action names (only a built-in plan calls them, #390), and tools whose schema does not
    /// compile, are left out. A `plan_only` action is matched by tool name alone, ignoring its
    /// `server`, so a tool of that name on another server of the connector is left out too: the
    /// match can only leave out too much, never too little.
    pub fn with_connector(mut self, connector: &Connector, listed: &[ListedTool]) -> ToolRegistry {
        for item in listed {
            let plan_only = |a: &Action| a.plan_only && a.tool == item.name;
            if connector.actions.iter().any(plan_only) {
                continue;
            }
            let class = match connector.access(&item.name) {
                ToolAccess::Read => ToolClass::Read,
                ToolAccess::Ask => ToolClass::Outside,
                ToolAccess::Off => continue,
            };
            let tool = Tool::new(
                format!("{}__{}", connector.id, item.name),
                item.description.clone(),
                item.input_schema.clone(),
                class,
                ToolSource::Connector {
                    connector: connector.id.clone(),
                    tool: item.name.clone(),
                },
            );
            self.tools.extend(tool);
        }
        self
    }

    /// Adds a built-in outside tool, such as `create_ticket`, whose arguments HyperMe turns into
    /// a connector call itself (spec 27 slice 7). Its schema is a constant, so it compiles.
    pub(crate) fn with_built_in_outside(
        self,
        name: &str,
        description: &str,
        schema: Value,
    ) -> ToolRegistry {
        self.with_built_in(name, description, schema, ToolClass::Outside)
    }

    /// Adds a built-in tool of `class` whose schema is a constant, so it compiles.
    pub(crate) fn with_built_in(
        mut self,
        name: &str,
        description: &str,
        schema: Value,
        class: ToolClass,
    ) -> ToolRegistry {
        self.tools.extend(Tool::new(
            name.to_owned(),
            description.to_owned(),
            schema,
            class,
            ToolSource::BuiltIn,
        ));
        self
    }

    /// With "Hyper, remember …" (spec 12, R-24), which the app adds.
    pub fn with_remember(self) -> ToolRegistry {
        use crate::knowledge::remember::{DESCRIPTION, NAME, schema};
        self.with_built_in(NAME, DESCRIPTION, schema(), ToolClass::Local)
    }

    pub fn tools(&self) -> &[Tool] {
        &self.tools
    }

    pub fn get(&self, name: &str) -> Option<&Tool> {
        self.tools.iter().find(|tool| tool.name == name)
    }

    /// The tools whose name matches `pattern`, where `*` matches any run of characters.
    pub fn matching<'a>(&'a self, pattern: &'a str) -> impl Iterator<Item = &'a Tool> {
        self.tools
            .iter()
            .filter(move |tool| glob(pattern, &tool.name))
    }
}

/// A tool call as the model returned it.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolCall {
    pub name: String,
    pub arguments: Value,
}

/// A call that passed every check, ready for its class's card.
#[derive(Debug, Clone)]
pub struct ValidCall<'a> {
    pub tool: &'a Tool,
    pub arguments: Value,
}

/// Why the model's answer was refused (R-10). Every refusal writes nothing: the caller pastes
/// the words or shows the R-23 card. The reasons name tools and field paths, never the values,
/// so a refusal can reach a log without what was said.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    NoCall,
    /// The call could not be read: the host refused it against the schema, or its arguments
    /// were not JSON.
    Malformed,
    /// One command is one tool call in 0.2 (R-12).
    SeveralCalls(usize),
    UnknownTool(String),
    /// A real tool, but not one of those offered for this command.
    NotOffered(String),
    InvalidFields {
        tool: String,
        errors: Vec<String>,
    },
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Refusal::NoCall => write!(f, "the model called no tool"),
            Refusal::Malformed => write!(f, "the model's tool call could not be read"),
            Refusal::SeveralCalls(n) => write!(f, "the model called {n} tools; one is allowed"),
            Refusal::UnknownTool(name) => write!(f, "there is no tool {name:?}"),
            Refusal::NotOffered(name) => write!(f, "{name} was not offered for this command"),
            Refusal::InvalidFields { tool, errors } => {
                write!(f, "{tool}: {}", errors.join("; "))
            }
        }
    }
}

impl std::error::Error for Refusal {}

/// Checks the model's answer (R-10): exactly one call, to a tool in `offered` that the
/// registry has, with fields its schema accepts.
pub fn validate_call<'a>(
    registry: &'a ToolRegistry,
    offered: &[&str],
    calls: &[ToolCall],
) -> Result<ValidCall<'a>, Refusal> {
    let call = match calls {
        [] => return Err(Refusal::NoCall),
        [call] => call,
        _ => return Err(Refusal::SeveralCalls(calls.len())),
    };
    let tool = registry
        .get(&call.name)
        .ok_or_else(|| Refusal::UnknownTool(call.name.clone()))?;
    if !offered.contains(&tool.name.as_str()) {
        return Err(Refusal::NotOffered(tool.name.clone()));
    }
    let errors: Vec<String> = tool
        .validator
        .iter_errors(&call.arguments)
        .map(|error| {
            let at = error.instance_path().to_string();
            let what = error.masked().to_string();
            if at.is_empty() {
                what
            } else {
                format!("{at}: {what}")
            }
        })
        .collect();
    if !errors.is_empty() {
        return Err(Refusal::InvalidFields {
            tool: tool.name.clone(),
            errors,
        });
    }
    Ok(ValidCall {
        tool,
        arguments: call.arguments.clone(),
    })
}
