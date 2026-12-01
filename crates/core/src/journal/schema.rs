//! JSON schemas handed to providers that support structured output.

use serde_json::{Value, json};

pub const CARDS_PROMPT_VERSION: &str = "cards-v1";
pub const TEXT_PROMPT_VERSION: &str = "text-v1";
pub const RECAP_PROMPT_VERSION: &str = "recap-v1";

pub fn cards_schema() -> Value {
    let string = json!({"type": "string"});
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["cards"],
        "properties": {
            "cards": {
                "type": "array",
                "items": {
                    "type": "object",
                    "additionalProperties": false,
                    "required": ["start", "end", "title", "category", "summary"],
                    "properties": {
                        "start": string,
                        "end": string,
                        "title": string,
                        "category": string,
                        "subcategory": {"type": ["string", "null"]},
                        "summary": string,
                        "detailedSummary": string,
                        "facts": {"type": "array", "items": string},
                        "conversations": {
                            "type": "array",
                            "items": {
                                "type": "object",
                                "properties": {"name": string, "app": string}
                            }
                        },
                        "distractions": {
                            "type": "array",
                            "items": {
                                "type": "object",
                                "properties": {
                                    "start": string,
                                    "end": string,
                                    "title": string,
                                    "summary": string
                                }
                            }
                        },
                        "apps": {
                            "type": "object",
                            "properties": {
                                "primary": {"type": ["string", "null"]},
                                "secondary": {"type": ["string", "null"]}
                            }
                        },
                        "relation": string
                    }
                }
            }
        }
    })
}

pub fn recap_schema() -> Value {
    let string = json!({"type": "string"});
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["summary", "done", "next", "focusNote", "cardLines"],
        "properties": {
            "summary": string,
            "done": {"type": "array", "items": string},
            "next": {"type": "array", "items": string},
            "focusNote": string,
            "cardLines": {
                "type": "object",
                "properties": {"day": string, "focus": string, "distraction": string}
            }
        }
    })
}

pub fn text_pass_schema() -> Value {
    let string = json!({"type": "string"});
    json!({
        "type": "object",
        "required": ["title", "summary", "detailedSummary"],
        "properties": {
            "title": string,
            "summary": string,
            "detailedSummary": string
        }
    })
}
