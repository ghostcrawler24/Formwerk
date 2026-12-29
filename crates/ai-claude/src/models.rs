//! The models the adapter ships (#220), for the chat head and the standard model in
//! *Konten*.

use ai_provider::{AiError, AiErrorKind, ModelInfo, ModelList};

use crate::STANDARD_MODEL;

/// The day the lists were last checked against Anthropic's pages of the models and of the
/// deprecations: <https://platform.claude.com/docs/en/models/overview> and
/// <https://platform.claude.com/docs/en/about-claude/model-deprecations>.
const AS_OF: &str = "2026-12-29";

/// The retired models, each with the day and the replacement the page recommends; a name
/// without the date of the snapshot went with it.
const RETIRED: &[(&str, &str, &str)] = &[
    (
        "claude-sonnet-4-5-20250929",
        "30.11.2026",
        "claude-sonnet-5-6",
    ),
    ("claude-opus-4-1-20250805", "05.08.2026", "claude-opus-4-8"),
    ("claude-opus-4-20250514", "15.06.2026", "claude-opus-4-8"),
    (
        "claude-sonnet-4-20250514",
        "15.06.2026",
        "claude-sonnet-5-5",
    ),
    (
        "claude-3-7-sonnet-20250219",
        "19.02.2026",
        "claude-sonnet-5-5",
    ),
    (
        "claude-3-5-haiku-20241022",
        "19.02.2026",
        "claude-haiku-4-5-20251001",
    ),
    (
        "claude-3-haiku-20240307",
        "20.04.2026",
        "claude-haiku-4-5-20251001",
    ),
];

/// Why a request for `model` cannot be answered, if the model is retired. The user's choice
/// stays as it is.
pub(crate) fn retired(model: &str) -> Option<AiError> {
    let (_, day, replacement) = RETIRED.iter().find(|(id, ..)| {
        let undated = id.rsplit_once('-').map(|(name, _)| name);
        model == *id || undated == Some(model)
    })?;
    Some(AiError::new(
        AiErrorKind::UnknownModel,
        format!(
            "{model} ist seit dem {day} abgeschaltet. Wähle im Chat oder unter \
             Einstellungen › Konten ein anderes, empfohlen ist {replacement}."
        ),
    ))
}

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
            model(STANDARD_MODEL, "Claude Opus 5.6"),
            model("claude-sonnet-5-6", "Claude Sonnet 5.6"),
            model("claude-haiku-5-5", "Claude Haiku 5.5"),
            model("claude-fable-5-2", "Claude Fable 5.2"),
        ],
    }
}
