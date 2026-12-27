use std::ops::Range;

use crate::{CapturePattern, FieldRule, FieldType, FieldValue, ParserProfile};

/// What a [`FieldRule`] found in one event's text.
#[derive(Clone, Debug, PartialEq)]
pub enum FieldExtraction {
    /// The value, typed by the field's type.
    Value {
        /// The value.
        value: FieldValue,
        /// Where the captured text is in the event's text.
        span: Range<usize>,
    },
    /// No line of the event matches the pattern: the event has no value
    /// for this field. Missing is not zero.
    Missing,
    /// The pattern matched text that is not a value of the field's type.
    Invalid {
        /// Where the captured text is in the event's text.
        span: Range<usize>,
        /// Why it is not a value.
        reason: &'static str,
    },
}

impl FieldRule {
    /// Extracts this field from `text`, an event's decoded text, which may
    /// span several physical lines. The pattern runs on one line at a time
    /// (without its terminator), and the first line with a match gives the
    /// value.
    pub fn extract(&self, text: &str) -> FieldExtraction {
        self.pattern.extract(text, self.value_type)
    }
}

impl CapturePattern {
    /// Extracts a value of `value_type` from `text`, an event's decoded
    /// text, as [`FieldRule::extract`] does: the pattern runs on one line at
    /// a time (without its terminator), the first line with a match gives
    /// the value, and text that is not a value of the type is flagged
    /// invalid. Metric extraction uses this for capture metrics.
    pub fn extract(&self, text: &str, value_type: FieldType) -> FieldExtraction {
        let mut line_start = 0;
        for line in text.split('\n') {
            let content = line.strip_suffix('\r').unwrap_or(line);
            if let Some(range) = self.capture(content) {
                let span = line_start + range.start..line_start + range.end;
                return typed(value_type, &content[range], span);
            }
            // The split removed one LF byte after each line.
            line_start += line.len() + 1;
        }
        FieldExtraction::Missing
    }
}

impl ParserProfile {
    /// The field named `name`, if the profile defines it.
    pub fn field(&self, name: &str) -> Option<&FieldRule> {
        self.fields.iter().find(|field| field.name() == name)
    }
}

fn typed(value_type: FieldType, text: &str, span: Range<usize>) -> FieldExtraction {
    let value = match value_type {
        FieldType::String => Ok(FieldValue::Text(text.to_owned())),
        FieldType::Integer => text
            .parse::<i64>()
            .map(FieldValue::Integer)
            .map_err(|_| "the value is not an integer that fits in 64 bits"),
        FieldType::Float => match text.parse::<f64>() {
            Ok(number) if number.is_finite() => Ok(FieldValue::Float(number)),
            _ => Err("the value is not a finite decimal number"),
        },
    };
    match value {
        Ok(value) => FieldExtraction::Value { value, span },
        Err(reason) => FieldExtraction::Invalid { span, reason },
    }
}
