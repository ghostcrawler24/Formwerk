//! Beispiele je Befehl (#287): the examples of each command of `propose_change` that
//! `describe_type` shows, with the input as the AI sends it, the files it changes or deletes
//! as they were before and the files the project has after it. They live in
//! `fixtures/ai-examples/<befehl>/`, a further one of the same command in
//! `<befehl>-<was>/` (#480) (`input.json`, `previous/…`, `after/…`, `deleted.txt`),
//! where the golden test `tests/ai_examples.rs` plays each of them over the orchestrator,
//! and are included when building.
//!
//! A new command needs its folder there and names it with `example!` where its Component
//! Kind registers it (`commands/`, #511); `tests/ai_examples.rs` asks for both, and that
//! `describe_type` shows what the folders hold.

/// An example of a command.
pub(crate) struct Example {
    /// The input of `propose_change`, as the file holds it.
    pub(crate) input: &'static str,
    /// The files that are changed or deleted by the command, by their path in the project,
    /// with their text before (Story 41).
    pub(crate) previous: &'static [(&'static str, &'static str)],
    /// The files that are new or changed after the command, by their path in the project,
    /// with their text.
    pub(crate) files: &'static [(&'static str, &'static str)],
    /// The paths of the files the command deletes.
    pub(crate) deleted: &'static [&'static str],
}

/// An [`Example`] from the folder `fixtures/ai-examples/<folder>/`: `after/<path>` for each
/// path of the files after, `previous/<path>` for each changed and each deleted path. The
/// paths of the files are relative to the files in `commands/`, where it is used.
macro_rules! example {
    (
        $folder:literal,
        after: [$($path:literal),* $(,)?]
        $(, changed: [$($changed:literal),* $(,)?])?
        $(, deleted: [$($gone:literal),* $(,)?])?
        $(,)?
    ) => {
        $crate::ai::examples::Example {
            input: include_str!(concat!(
                "../../../../../fixtures/ai-examples/", $folder, "/input.json"
            )),
            previous: &[
                $($((
                    $changed,
                    include_str!(concat!(
                        "../../../../../fixtures/ai-examples/", $folder, "/previous/", $changed
                    )),
                ),)*)?
                $($((
                    $gone,
                    include_str!(concat!(
                        "../../../../../fixtures/ai-examples/", $folder, "/previous/", $gone
                    )),
                ),)*)?
            ],
            files: &[$((
                $path,
                include_str!(concat!(
                    "../../../../../fixtures/ai-examples/", $folder, "/after/", $path
                )),
            )),*],
            deleted: &[$($($gone),*)?],
        }
    };
}

pub(super) use example;

/// The example as Markdown: the input of `propose_change`, the files before and the files
/// after.
pub(crate) fn describe(example: &Example) -> String {
    let mut text = format!(
        "## Beispiel\n\nEingabe von `propose_change`, so schickt sie die KI:\n\n```json\n{}\n```\n",
        example.input.trim_end()
    );
    if !example.previous.is_empty() {
        text.push_str("\nDateien vorher (geänderte und gelöschte, vollständig):\n");
        push_files(&mut text, example.previous);
    }
    if !example.files.is_empty() {
        text.push_str("\nDateien nachher (neue und geänderte, vollständig):\n");
        push_files(&mut text, example.files);
    }
    if !example.deleted.is_empty() {
        text.push_str("\nGelöschte Dateien:\n\n");
        for path in example.deleted {
            text.push_str(&format!("- `{path}`\n"));
        }
    }
    text
}

/// Adds each of `files` to `text`: its path, then its text as a JSON block.
fn push_files(text: &mut String, files: &[(&str, &str)]) {
    for (path, content) in files {
        text.push_str(&format!(
            "\n`{path}`\n\n```json\n{}\n```\n",
            content.trim_end()
        ));
    }
}
