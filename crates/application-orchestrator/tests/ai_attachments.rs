//! Anhänge: Bilder, PDFs, Dateien und Links (#230) at Seam B (ADR 0001): files go to the
//! provider as attachments of the message of the user and land nowhere in the project; a
//! file the model cannot read or that is too big ends the order with a message before
//! anything is sent; a link is loaded by the orchestrator (through a fake [`PageFetcher`],
//! no network) and handed over as text, and when that fails the chat says so and only the
//! link goes on. The Provenance Log names the attachments, never their content.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use ai_provider::{
    AiAttachment, AiError, AiMessage, AiProvider, AiRequest, AiResponse, FetchError, FetchedPage,
    ModelInfo, ModelList, PageFetcher, ScriptedProvider,
};
use application_orchestrator::Orchestrator;
use application_orchestrator::ai::{
    AiCancel, AiChatLine, AiFile, AiMode, AiOrder, AiOrderAttachments, AiOrderEnd, AiOrderStatus,
    run_ai_order_with,
};
use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use project_kernel::load_project;

mod support;
use support::{FakeEngine, ProjectFixture, UserDataFolder, folder_contents, orchestrator_with};

/// The scripted provider with a list of models: „gross-1“ reads pictures and PDFs,
/// „klein-1“ only text.
struct ListedProvider(Arc<ScriptedProvider>);

impl AiProvider for ListedProvider {
    fn send(&self, request: &AiRequest) -> Result<AiResponse, AiError> {
        self.0.send(request)
    }

    fn models(&self) -> ModelList {
        let model = |id: &str, images, pdfs| ModelInfo {
            id: id.to_string(),
            name: id.to_string(),
            images,
            pdfs,
        };
        ModelList {
            as_of: "2026-10-01".to_string(),
            models: vec![model("gross-1", true, true), model("klein-1", false, false)],
        }
    }
}

/// Pages by address: what the fake serves, or why it fails.
struct FakeWeb(HashMap<String, Result<FetchedPage, String>>);

impl PageFetcher for FakeWeb {
    fn fetch(&self, url: &str, _max_bytes: usize) -> Result<FetchedPage, FetchError> {
        match self.0.get(url) {
            Some(Ok(page)) => Ok(page.clone()),
            Some(Err(message)) => Err(FetchError::new(message)),
            None => Err(FetchError::new("nicht gefunden")),
        }
    }
}

fn page(content_type: &str, body: &str) -> Result<FetchedPage, String> {
    Ok(FetchedPage {
        content_type: content_type.to_string(),
        body: body.as_bytes().to_vec(),
    })
}

fn open(
    user_data: &UserDataFolder,
    web: Vec<(&str, Result<FetchedPage, String>)>,
) -> (Mutex<Orchestrator>, Arc<ScriptedProvider>, ProjectFixture) {
    let project = support::fixture_project("valid-wall-hosted-opening");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), user_data);
    orchestrator.open_project(project.path()).unwrap();
    let script = Arc::new(ScriptedProvider::from_json(r#"[{ "text": "Gesehen." }]"#).unwrap());
    orchestrator.add_ai_provider("fake", "Fake", Arc::new(ListedProvider(script.clone())));
    orchestrator.set_page_fetcher(Arc::new(FakeWeb(
        web.into_iter()
            .map(|(url, page)| (url.to_string(), page))
            .collect(),
    )));
    (Mutex::new(orchestrator), script, project)
}

fn file(name: &str, media_type: &str, data: &[u8]) -> AiFile {
    AiFile {
        name: name.to_string(),
        media_type: media_type.to_string(),
        data: BASE64.encode(data),
    }
}

fn attached(files: Vec<AiFile>, links: &[&str]) -> AiOrderAttachments {
    AiOrderAttachments {
        files,
        links: links.iter().map(|link| link.to_string()).collect(),
    }
}

fn run(
    orchestrator: &Mutex<Orchestrator>,
    model: &str,
    attachments: &AiOrderAttachments,
) -> AiOrderEnd {
    let order = AiOrder {
        max_rounds: None,
        text: "Schau dir das an.".to_string(),
        mode: AiMode::Ask,
        provider: None,
        model: Some(model.to_string()),
    };
    run_ai_order_with(orchestrator, &order, attachments, &AiCancel::new())
}

fn last_line(end: &AiOrderEnd) -> String {
    match end.lines.last() {
        Some(AiChatLine::System { text, .. }) => text.clone(),
        other => panic!("the last line should be one of the system, is {other:?}"),
    }
}

fn user_message(request: &AiRequest) -> (&str, &[AiAttachment]) {
    match &request.messages[0] {
        AiMessage::User { text, attachments } => (text, attachments),
        other => panic!("the first message should be the user's, is {other:?}"),
    }
}

#[test]
fn a_picture_a_pdf_and_a_text_go_to_the_provider_and_land_nowhere_in_the_project() {
    let user_data = UserDataFolder::new();
    let (orchestrator, script, project) = open(&user_data, Vec::new());
    let before = folder_contents(project.path());

    let end = run(
        &orchestrator,
        "gross-1",
        &attached(
            vec![
                file("skizze.png", "image/png", &[1, 2, 3]),
                file("plan.pdf", "application/pdf", b"%PDF-1.7"),
                file("notiz.txt", "text/plain", "Wand 3 m lang".as_bytes()),
            ],
            &[],
        ),
    );

    assert_eq!(end.status, AiOrderStatus::Answered, "{:?}", end.lines);
    let requests = script.requests();
    let (text, attachments) = user_message(&requests[0]);
    assert_eq!(text, "Schau dir das an.");
    assert_eq!(
        attachments,
        [
            AiAttachment::Image {
                name: "skizze.png".to_string(),
                media_type: "image/png".to_string(),
                data: vec![1, 2, 3],
            },
            AiAttachment::Pdf {
                name: "plan.pdf".to_string(),
                data: b"%PDF-1.7".to_vec(),
            },
            AiAttachment::Text {
                name: "notiz.txt".to_string(),
                text: "Wand 3 m lang".to_string(),
            },
        ]
    );
    assert_eq!(folder_contents(project.path()), before);
}

#[test]
fn an_attachment_the_model_cannot_read_ends_the_order_with_a_message_before_anything_is_sent() {
    let user_data = UserDataFolder::new();
    let (orchestrator, script, _project) = open(&user_data, Vec::new());

    for (attached_file, what) in [
        (file("skizze.png", "image/png", &[1]), "Bilder"),
        (file("plan.pdf", "application/pdf", b"%PDF"), "PDFs"),
    ] {
        let end = run(
            &orchestrator,
            "klein-1",
            &attached(vec![attached_file], &[]),
        );

        assert_eq!(end.status, AiOrderStatus::Failed);
        let message = last_line(&end);
        assert!(
            message.contains("Das Modell kann den Anhang nicht lesen") && message.contains(what),
            "{message}"
        );
    }
    assert_eq!(script.requests(), [], "nothing was sent");
}

#[test]
fn an_order_without_a_model_is_checked_against_and_sent_with_the_standard_model_of_the_user() {
    let user_data = UserDataFolder::new();
    let (orchestrator, script, _project) = open(&user_data, Vec::new());
    orchestrator
        .lock()
        .unwrap()
        .set_default_model("fake", Some("klein-1"))
        .unwrap();
    let order = AiOrder {
        max_rounds: None,
        text: "Schau dir das an.".to_string(),
        mode: AiMode::Ask,
        provider: None,
        model: None,
    };

    let end = run_ai_order_with(
        &orchestrator,
        &order,
        &attached(vec![file("skizze.png", "image/png", &[1])], &[]),
        &AiCancel::new(),
    );

    assert_eq!(end.status, AiOrderStatus::Failed, "{:?}", end.lines);
    assert!(
        last_line(&end).contains("Das Modell kann den Anhang nicht lesen"),
        "{:?}",
        end.lines
    );
    assert_eq!(script.requests(), [], "nothing was sent");

    let end = run_ai_order_with(
        &orchestrator,
        &order,
        &attached(vec![file("notiz.txt", "text/plain", b"Wand")], &[]),
        &AiCancel::new(),
    );

    assert_eq!(end.status, AiOrderStatus::Answered, "{:?}", end.lines);
    assert_eq!(script.requests()[0].model.as_deref(), Some("klein-1"));
}

#[test]
fn a_file_of_a_kind_nobody_reads_or_one_that_is_too_big_ends_the_order_with_a_message() {
    let user_data = UserDataFolder::new();
    let (orchestrator, script, _project) = open(&user_data, Vec::new());

    let end = run(
        &orchestrator,
        "gross-1",
        &attached(vec![file("a.zip", "application/zip", &[1])], &[]),
    );
    assert_eq!(end.status, AiOrderStatus::Failed);
    let message = last_line(&end);
    assert!(
        message.contains("a.zip") && message.contains("nicht unterstützt"),
        "{message}"
    );

    let big = vec![0u8; 6 * 1024 * 1024];
    let end = run(
        &orchestrator,
        "gross-1",
        &attached(vec![file("gross.png", "image/png", &big)], &[]),
    );
    assert_eq!(end.status, AiOrderStatus::Failed);
    let message = last_line(&end);
    assert!(
        message.contains("gross.png") && message.contains("zu groß"),
        "{message}"
    );
    assert_eq!(script.requests(), [], "nothing was sent");
}

#[test]
fn a_link_is_loaded_as_text_without_markup_and_goes_along_as_an_attachment() {
    let user_data = UserDataFolder::new();
    let html = "<html><head><title>Datenblatt</title><style>p{color:red}</style></head>\
        <body><script>alert(1)</script><h1>Fenster &amp; Türen</h1><p>U-Wert 0,9</p></body></html>";
    let (orchestrator, script, _project) = open(
        &user_data,
        vec![(
            "https://example.com/datenblatt",
            page("text/html; charset=utf-8", html),
        )],
    );

    let end = run(
        &orchestrator,
        "gross-1",
        &attached(Vec::new(), &["https://example.com/datenblatt"]),
    );

    assert_eq!(end.status, AiOrderStatus::Answered, "{:?}", end.lines);
    let requests = script.requests();
    let (text, attachments) = user_message(&requests[0]);
    assert!(text.contains("https://example.com/datenblatt"), "{text}");
    let [AiAttachment::Text { name, text }] = attachments else {
        panic!("one text attachment expected, got {attachments:?}");
    };
    assert_eq!(name, "https://example.com/datenblatt");
    assert!(
        text.contains("Fenster & Türen") && text.contains("U-Wert 0,9"),
        "{text}"
    );
    for markup in ["<", "alert", "color:red"] {
        assert!(!text.contains(markup), "{markup} in {text}");
    }
}

#[test]
fn a_link_that_cannot_be_loaded_is_said_in_the_chat_and_only_the_link_goes_on() {
    let user_data = UserDataFolder::new();
    let (orchestrator, script, _project) = open(
        &user_data,
        vec![
            (
                "https://example.com/weg",
                Err("Zeitüberschreitung".to_string()),
            ),
            ("https://example.com/bild", page("image/png", "PNG")),
        ],
    );

    let end = run(
        &orchestrator,
        "gross-1",
        &attached(
            Vec::new(),
            &["https://example.com/weg", "https://example.com/bild"],
        ),
    );

    assert_eq!(end.status, AiOrderStatus::Answered, "{:?}", end.lines);
    let said: Vec<String> = end
        .lines
        .iter()
        .filter_map(|line| match line {
            AiChatLine::System { ok: false, text } => Some(text.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(said.len(), 2, "{said:?}");
    assert!(
        said[0].contains("https://example.com/weg") && said[0].contains("Zeitüberschreitung"),
        "{said:?}"
    );
    assert!(said[1].contains("https://example.com/bild"), "{said:?}");
    let requests = script.requests();
    let (text, attachments) = user_message(&requests[0]);
    assert!(text.contains("https://example.com/weg"), "{text}");
    assert_eq!(attachments, []);
}

#[test]
fn the_provenance_log_names_the_attachments_and_not_their_content() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-wall-hosted-opening");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(project.path()).unwrap();
    let script = r#"[ { "toolCalls": [{ "name": "propose_change", "arguments": { "change": {
            "type": "createWall", "baseStorey": "storey-ground",
            "start": [0.0, 5.0], "end": [4.0, 5.0],
            "parameters": [ { "key": "height", "value": 2.8 }, { "key": "thickness", "value": 0.24 } ]
        } } }] }, { "text": "Fertig." } ]"#;
    orchestrator.add_ai_provider(
        "fake",
        "Fake",
        Arc::new(ScriptedProvider::from_json(script).unwrap()),
    );
    orchestrator.set_page_fetcher(Arc::new(FakeWeb(HashMap::from([(
        "https://example.com/d".to_string(),
        page("text/plain", "GEHEIMER INHALT"),
    )]))));
    let orchestrator = Mutex::new(orchestrator);

    let order = AiOrder {
        max_rounds: None,
        text: "Lege eine Wand an.".to_string(),
        mode: AiMode::FullAccess,
        provider: None,
        model: None,
    };
    let end = run_ai_order_with(
        &orchestrator,
        &order,
        &attached(
            vec![file("skizze.png", "image/png", &[9, 9, 9])],
            &["https://example.com/d"],
        ),
        &AiCancel::new(),
    );
    assert_eq!(end.status, AiOrderStatus::Answered, "{:?}", end.lines);

    let loaded = load_project(project.path()).unwrap();
    let logs = loaded.provenance_logs();
    assert_eq!(logs.len(), 1);
    let request = &logs[0].entries()[0].request;
    assert!(request.starts_with("Lege eine Wand an."), "{request}");
    assert!(
        request.contains("skizze.png") && request.contains("https://example.com/d"),
        "{request}"
    );
    assert!(!request.contains("GEHEIMER INHALT"), "{request}");
}
