//! The models the adapter ships (#220), for the chat head and the standard model in
//! *Konten*.

use ai_provider::{AiError, AiErrorKind, ModelInfo, ModelList};

use crate::STANDARD_MODEL;

/// The day the lists were last checked against OpenAI's pages of the models and of the
/// deprecations: <https://developers.openai.com/api/docs/models> and
/// <https://developers.openai.com/api/docs/deprecations>.
const AS_OF: &str = "2026-12-29";

/// The models OpenAI shut down, each with the day and the replacement its page recommends.
const RETIRED: &[(&str, &str, &str)] = &[
    ("gpt-5", "11.12.2026", "gpt-6.2-sol"),
    ("gpt-5-mini", "11.12.2026", "gpt-6.1-terra"),
    ("gpt-5-nano", "11.12.2026", "gpt-6-luna"),
    ("gpt-5-pro", "11.12.2026", "gpt-6.2-sol"),
    ("o3", "11.12.2026", "gpt-6.2-sol"),
    ("o3-pro", "11.12.2026", "gpt-6.2-sol"),
];

/// Why a request for `model` cannot be answered, if OpenAI shut the model down; a snapshot
/// (`-YYYY-MM-DD`) went with its model. The user's choice stays as it is.
pub(crate) fn retired(model: &str) -> Option<AiError> {
    let snapshot = |rest: &str| {
        rest.len() == 11
            && rest.chars().enumerate().all(|(index, c)| match index {
                0 | 5 | 8 => c == '-',
                _ => c.is_ascii_digit(),
            })
    };
    let (_, day, replacement) = RETIRED.iter().find(|(id, ..)| {
        model
            .strip_prefix(id)
            .is_some_and(|rest| rest.is_empty() || snapshot(rest))
    })?;
    Some(AiError::new(
        AiErrorKind::UnknownModel,
        format!(
            "{model} ist seit dem {day} abgeschaltet. Wähle im Chat oder unter \
             Einstellungen › Konten ein anderes, empfohlen ist {replacement}."
        ),
    ))
}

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
            model(STANDARD_MODEL, "GPT-6.2 Sol"),
            model("gpt-6.1-terra", "GPT-6.1 Terra"),
            model("gpt-6-luna", "GPT-6 Luna"),
            model("gpt-6.3-astra", "GPT-6.3 Astra"),
        ],
    }
}
