//! What a run must end with: an object that fits the task's own JSON schema (spec 507, R-32).

use std::sync::Arc;

use serde_json::Value;

/// The schema of one kind of result. The caller writes it and reads the object that passed.
#[derive(Debug, Clone)]
pub struct ResultSchema {
    schema: Value,
    validator: Arc<jsonschema::Validator>,
}

impl ResultSchema {
    /// `None` when the schema does not compile. A remote `$ref` is never fetched: the crate is
    /// built without its HTTP and file resolvers.
    pub fn new(schema: Value) -> Option<ResultSchema> {
        let validator = jsonschema::validator_for(&schema).ok()?;
        Some(ResultSchema {
            schema,
            validator: Arc::new(validator),
        })
    }

    pub fn accepts(&self, result: &Value) -> bool {
        self.validator.is_valid(result)
    }

    /// As the command line takes it.
    pub fn text(&self) -> String {
        self.schema.to_string()
    }
}
