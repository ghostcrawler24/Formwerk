//! Anhänge eines Auftrags (#230): the files and links the user attached with 📎 and the
//! field for links. They are only context: the UI hands the bytes of a file to the order,
//! which turns them into [`AiAttachment`]s of the message of the user and keeps nothing —
//! no file lands in the project, only their names in the Provenance Log (#227).
//!
//! A file the chosen model cannot read (the model list says so, #220), of a kind nobody
//! reads, or that is too big ends the order with a message before anything is sent. A link
//! is loaded here through the [`PageFetcher`] the app hands over (no HTTP client in the
//! orchestrator, ADR 0008); a page of HTML becomes text. If that fails, the chat says so and
//! only the link goes on in the text of the message.

use std::sync::Arc;

use ai_provider::{AiAttachment, AiError, AiErrorKind, FetchedPage, ModelInfo, PageFetcher};
use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use serde::Deserialize;

use super::AiChatLine;

/// Most bytes of a picture: what Claude takes.
const MAX_IMAGE_BYTES: usize = 5 * 1024 * 1024;
/// Most bytes of a PDF.
const MAX_PDF_BYTES: usize = 20 * 1024 * 1024;
/// Most bytes of a file read as text.
const MAX_TEXT_BYTES: usize = 1024 * 1024;
/// Most bytes of a page loaded for a link.
const MAX_PAGE_BYTES: usize = 2 * 1024 * 1024;

/// The files and links of an order, as the UI sends them next to the [`super::AiOrder`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AiOrderAttachments {
    /// The files attached with 📎, in order.
    #[serde(default)]
    pub files: Vec<AiFile>,
    /// The addresses of the pages to attach, in order.
    #[serde(default)]
    pub links: Vec<String>,
}

impl AiOrderAttachments {
    /// Whether nothing is attached.
    pub fn is_empty(&self) -> bool {
        self.files.is_empty() && self.links.is_empty()
    }
}

/// A file the user attached: it is read in the UI and lives only in the order.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AiFile {
    /// The name of the file, e.g. `skizze.png`.
    pub name: String,
    /// The media type the browser gave, e.g. `image/png`; may be empty.
    pub media_type: String,
    /// The bytes of the file, Base64.
    pub data: String,
}

/// What the order sends along: the attachments of the message, the names for the
/// Provenance Log, the text for the links and the lines for links that failed.
#[derive(Debug, Default)]
pub(super) struct Prepared {
    pub(super) attachments: Vec<AiAttachment>,
    /// The names of the files and the addresses of the links, in order.
    pub(super) names: Vec<String>,
    /// The addresses, for the message: the AI sees them even when the page did not load.
    pub(super) links: Vec<String>,
    /// A line of the system per link that could not be loaded.
    pub(super) lines: Vec<AiChatLine>,
}

/// The attachments of `attached` for a model `model` (`None`: not in the list of the
/// adapter, which then decides itself). A file the model cannot take fails the whole order.
pub(super) fn prepare(
    attached: &AiOrderAttachments,
    model: Option<&ModelInfo>,
    fetcher: Option<Arc<dyn PageFetcher>>,
) -> Result<Prepared, AiError> {
    let mut prepared = Prepared::default();
    for file in &attached.files {
        prepared.attachments.push(attachment(file, model)?);
        prepared.names.push(file.name.clone());
    }
    for link in &attached.links {
        prepared.names.push(link.clone());
        prepared.links.push(link.clone());
        match load(link, fetcher.as_deref()) {
            Ok(text) => prepared.attachments.push(AiAttachment::Text {
                name: link.clone(),
                text,
            }),
            Err(reason) => prepared.lines.push(AiChatLine::System {
                ok: false,
                text: format!(
                    "Der Link {link} konnte nicht geladen werden ({reason}); die KI bekommt nur den Link."
                ),
            }),
        }
    }
    Ok(prepared)
}

fn not_supported(message: String) -> AiError {
    AiError::new(AiErrorKind::AttachmentNotSupported, message)
}

/// The attachment for `file`, or why the model cannot take it.
fn attachment(file: &AiFile, model: Option<&ModelInfo>) -> Result<AiAttachment, AiError> {
    let data = BASE64
        .decode(&file.data)
        .map_err(|_| not_supported(format!("{} lässt sich nicht lesen.", file.name)))?;
    let name = file.name.clone();
    let media_type = media_type(file);
    let too_big = |limit: usize| {
        (data.len() > limit).then(|| {
            not_supported(format!(
                "{name} ist zu groß ({} MB, höchstens {} MB).",
                data.len().div_ceil(1024 * 1024),
                limit / (1024 * 1024)
            ))
        })
    };
    if media_type.starts_with("image/") {
        if !matches!(
            media_type.as_str(),
            "image/png" | "image/jpeg" | "image/gif" | "image/webp"
        ) {
            return Err(not_supported(format!(
                "{name}: das Bildformat {media_type} ist nicht unterstützt (PNG, JPEG, GIF, WebP)."
            )));
        }
        if model.is_some_and(|model| !model.images) {
            return Err(not_supported(format!(
                "{name}: das Modell {} liest keine Bilder.",
                model.map(|model| model.name.as_str()).unwrap_or_default()
            )));
        }
        if let Some(error) = too_big(MAX_IMAGE_BYTES) {
            return Err(error);
        }
        Ok(AiAttachment::Image {
            name,
            media_type,
            data,
        })
    } else if media_type == "application/pdf" {
        if model.is_some_and(|model| !model.pdfs) {
            return Err(not_supported(format!(
                "{name}: das Modell {} liest keine PDFs.",
                model.map(|model| model.name.as_str()).unwrap_or_default()
            )));
        }
        if let Some(error) = too_big(MAX_PDF_BYTES) {
            return Err(error);
        }
        Ok(AiAttachment::Pdf { name, data })
    } else if is_text(&media_type) {
        if let Some(error) = too_big(MAX_TEXT_BYTES) {
            return Err(error);
        }
        match String::from_utf8(data) {
            Ok(text) => Ok(AiAttachment::Text { name, text }),
            Err(_) => Err(not_supported(format!(
                "{name} ist kein Text in UTF-8 und damit nicht unterstützt."
            ))),
        }
    } else {
        Err(not_supported(format!(
            "{name}: der Dateityp {} ist nicht unterstützt (Bild, PDF oder Text).",
            if media_type.is_empty() {
                "unbekannt"
            } else {
                &media_type
            }
        )))
    }
}

/// The media type of `file` without parameters, lower case; by the ending of the name if the
/// browser gave none (it does not for `.md` or `.csv` on some systems).
fn media_type(file: &AiFile) -> String {
    let given = file
        .media_type
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    if !given.is_empty() {
        return given;
    }
    let ending = file.name.rsplit_once('.').map(|(_, ending)| ending);
    match ending.map(str::to_ascii_lowercase).as_deref() {
        Some("txt" | "md" | "csv") => "text/plain".to_string(),
        Some("json") => "application/json".to_string(),
        Some("pdf") => "application/pdf".to_string(),
        Some("png") => "image/png".to_string(),
        Some("jpg" | "jpeg") => "image/jpeg".to_string(),
        _ => String::new(),
    }
}

fn is_text(media_type: &str) -> bool {
    media_type.starts_with("text/")
        || matches!(
            media_type,
            "application/json" | "application/xml" | "application/xhtml+xml"
        )
}

/// The text of the page at `link`, or why it could not be loaded.
fn load(link: &str, fetcher: Option<&dyn PageFetcher>) -> Result<String, String> {
    if !(link.starts_with("http://") || link.starts_with("https://")) {
        return Err("keine Adresse mit http:// oder https://".to_string());
    }
    let Some(fetcher) = fetcher else {
        return Err("Links laden ist nicht eingerichtet".to_string());
    };
    let FetchedPage { content_type, body } = fetcher
        .fetch(link, MAX_PAGE_BYTES)
        .map_err(|error| error.message)?;
    if body.len() > MAX_PAGE_BYTES {
        return Err(format!(
            "die Seite ist größer als {} MB",
            MAX_PAGE_BYTES / (1024 * 1024)
        ));
    }
    let content_type = content_type
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    let text = String::from_utf8_lossy(&body);
    if content_type.contains("html") || content_type.is_empty() {
        Ok(html_to_text(&text))
    } else if is_text(&content_type) {
        Ok(text.into_owned())
    } else {
        Err(format!("{content_type} lässt sich nicht als Text lesen"))
    }
}

/// Elements whose content is no text of the page.
const HIDDEN: [&str; 4] = ["script", "style", "head", "noscript"];
/// Elements that end a line.
const BLOCKS: [&str; 20] = [
    "p", "div", "br", "li", "tr", "h1", "h2", "h3", "h4", "h5", "h6", "section", "article",
    "header", "footer", "ul", "ol", "table", "pre", "hr",
];

/// The text of an HTML page: the markup and the content of scripts and styles gone, entities
/// resolved, one line per block, blank lines collapsed. Not a parser — enough for a data
/// sheet to be read by a model.
fn html_to_text(html: &str) -> String {
    let lower = html.to_ascii_lowercase();
    let mut raw = String::new();
    let mut position = 0;
    while let Some(offset) = html[position..].find('<') {
        raw.push_str(&html[position..position + offset]);
        let start = position + offset;
        if lower[start..].starts_with("<!--") {
            position = lower[start..]
                .find("-->")
                .map_or(html.len(), |end| start + end + 3);
            continue;
        }
        let Some(end) = html[start..].find('>') else {
            position = html.len();
            break;
        };
        let tag = &lower[start + 1..start + end];
        let name = tag
            .trim_start_matches('/')
            .split(|c: char| c.is_whitespace() || c == '/')
            .next()
            .unwrap_or_default();
        position = start + end + 1;
        if !tag.starts_with('/') && HIDDEN.contains(&name) {
            let closing = format!("</{name}");
            position = lower[position..]
                .find(&closing)
                .and_then(|at| {
                    let from = position + at;
                    lower[from..].find('>').map(|close| from + close + 1)
                })
                .unwrap_or(html.len());
        } else if BLOCKS.contains(&name) {
            raw.push('\n');
        }
    }
    if position < html.len() {
        raw.push_str(&html[position..]);
    }
    let decoded = decode_entities(&raw);
    let mut lines: Vec<String> = Vec::new();
    for line in decoded.lines() {
        let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
        if !line.is_empty() || lines.last().is_some_and(|last| !last.is_empty()) {
            lines.push(line);
        }
    }
    lines.join("\n").trim().to_string()
}

fn decode_entities(text: &str) -> String {
    let mut decoded = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        decoded.push_str(&rest[..at]);
        rest = &rest[at..];
        let entity = rest
            .find(';')
            .filter(|end| *end <= 10)
            .map(|end| &rest[1..end]);
        let replacement = entity.and_then(|entity| match entity {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "nbsp" => Some(' '),
            _ => {
                let number = entity.strip_prefix('#')?;
                let code = match number.strip_prefix(['x', 'X']) {
                    Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                    None => number.parse().ok()?,
                };
                char::from_u32(code)
            }
        });
        match (replacement, entity) {
            (Some(character), Some(entity)) => {
                decoded.push(character);
                rest = &rest[entity.len() + 2..];
            }
            _ => {
                decoded.push('&');
                rest = &rest[1..];
            }
        }
    }
    decoded.push_str(rest);
    decoded
}
