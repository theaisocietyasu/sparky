//! calculate: arithmetic and date math, worked out exactly instead of by the model.

// language models are bad at math because they never compute, they predict what the answer looks
// like. 17% of 2,340 comes out as a number that looks right. so we give it a real calculator.
// why not just eval() in the sandbox? starting python to add two numbers is slow, and the sandbox
// is not there on every machine.
//
// expression   "2 + 3 * 4" -> 14, over the tokens from tokens
// dates        "how many days until the final"

mod dates;
pub mod expression;
mod tokens;

use std::sync::Arc;

use async_trait::async_trait;
use chrono::{FixedOffset, Utc};
use serde_json::{Value, json};

use self::dates::answer_dates;
use self::expression::{evaluate, format_number};
use super::args::find_text;
use crate::core::traits::tools::Tool;
use crate::core::types::agent::context::RequestContext;
use crate::core::types::tools::{RiskClass, ToolDefinition, ToolError, ToolOutput};

/// Name of the calculator tool.
pub const CALCULATE: &str = "calculate";

/// Works out arithmetic and date math.
pub struct CalculateTool {
    offset: FixedOffset,
}

impl CalculateTool {
    /// A calculator whose today is the date at offset.
    pub fn new(offset: FixedOffset) -> Self {
        Self { offset }
    }
}

#[async_trait]
impl Tool for CalculateTool {
    fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            name: CALCULATE.to_owned(),
            description: "Work out math or dates exactly. Give expression for arithmetic, such as \
                          (3*4 + 2*3) / 7 or round(780 * 1.08, 2); it knows + - * / % ^, \
                          parentheses, sqrt, abs, round, floor, ceil, min, max, ln, log, pi and e. \
                          For dates give from, and to for the days between them, or add_days to \
                          move a date; from alone gives its weekday. Dates are YYYY-MM-DD or today."
                .to_owned(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "expression": {"type": "string", "description": "An arithmetic expression."},
                    "from": {"type": "string", "description": "A date, YYYY-MM-DD or today."},
                    "to": {"type": "string", "description": "A second date, YYYY-MM-DD or today."},
                    "add_days": {"type": "integer", "description": "Days to move from by, negative for earlier."}
                }
            }),
            risk: RiskClass::ReadPublic,
            private: false,
            sequential: false,
            timeout_secs: None,
        }
    }

    async fn call(&self, _ctx: &RequestContext, args: Value) -> Result<ToolOutput, ToolError> {
        let answer = if let Some(expression) = find_text(&args, "expression") {
            evaluate(expression).map(|value| format!("{expression} = {}", format_number(value)))
        } else {
            let today = Utc::now().with_timezone(&self.offset).date_naive();
            answer_dates(&args, today)
        };
        answer
            .map(ToolOutput::text)
            .map_err(ToolError::InvalidArguments)
    }
}

/// The calculator tool, its today at offset.
pub fn tools(offset: FixedOffset) -> Vec<Arc<dyn Tool>> {
    vec![Arc::new(CalculateTool::new(offset))]
}
