//! The models the adapter ships (#220), for the chat head and the standard model in
//! *Konten*.

use ai_provider::{ModelInfo, ModelList};

use crate::STANDARD_MODEL;

/// The day the list was last checked against the models of OpenAI.
const AS_OF: &str = "2026-10-24";

/// The models of OpenAI, the standard model first. All of them read pictures and PDFs; any
/// other model name can still be typed in. A local server ships none: its model is the name
/// the user typed for it.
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
            model(STANDARD_MODEL, "GPT-5"),
            model("gpt-5-mini", "GPT-5 mini"),
            model("gpt-5-nano", "GPT-5 nano"),
        ],
    }
}
