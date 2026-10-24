//! The models the adapter ships (#220), for the chat head and the standard model in
//! *Konten*.

use ai_provider::{ModelInfo, ModelList};

use crate::STANDARD_MODEL;

/// The day the list was last checked against Anthropic's list of models.
const AS_OF: &str = "2026-10-24";

/// The models, the standard model first. All of them read pictures and PDFs; any other model
/// name can still be typed in.
pub(crate) fn models() -> ModelList {
    let model = |id: &str, name: &str| ModelInfo {
        id: id.to_string(),
        name: name.to_string(),
        images: true,
        pdfs: true,
    };
    ModelList {
        as_of: AS_OF.to_string(),
        models: vec![
            model(STANDARD_MODEL, "Claude Opus 5.5"),
            model("claude-sonnet-5-5", "Claude Sonnet 5.5"),
            model("claude-haiku-5-5", "Claude Haiku 5.5"),
            model("claude-fable-5-1", "Claude Fable 5.1"),
        ],
    }
}
