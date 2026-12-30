//! Beispiele je Befehl (#287): the examples of each command of `propose_change` that
//! `describe_type` shows, with the input as the AI sends it, the files it changes or deletes
//! as they were before and the files the project has after it. They live in
//! `fixtures/ai-examples/<befehl>/`, a further one of the same command in
//! `<befehl>-<was>/` (#480) (`input.json`, `previous/…`, `after/…`, `deleted.txt`),
//! where the golden test `tests/ai_examples.rs` plays each of them over the orchestrator,
//! and are included when building.
//!
//! A new command needs its folder there and a line in [`EXAMPLES`]; `tests/ai_examples.rs`
//! asks for both, and that `describe_type` shows what the folders hold.

/// An example of a command.
pub(crate) struct Example {
    /// The command, by the `type` of its input, e.g. `createWall`.
    pub(crate) command: &'static str,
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

/// An [`Example`] from the folder `fixtures/ai-examples/<command>/`, or `<command> in
/// <folder>` for a further one: `after/<path>` for each path of the files after,
/// `previous/<path>` for each changed and each deleted path.
macro_rules! example {
    ($command:literal, $($files:tt)*) => {
        example!($command in $command, $($files)*)
    };
    (
        $command:literal in $folder:literal,
        after: [$($path:literal),* $(,)?]
        $(, changed: [$($changed:literal),* $(,)?])?
        $(, deleted: [$($gone:literal),* $(,)?])?
        $(,)?
    ) => {
        Example {
            command: $command,
            input: include_str!(concat!("../../../../fixtures/ai-examples/", $folder, "/input.json")),
            previous: &[
                $($((
                    $changed,
                    include_str!(concat!(
                        "../../../../fixtures/ai-examples/", $folder, "/previous/", $changed
                    )),
                ),)*)?
                $($((
                    $gone,
                    include_str!(concat!(
                        "../../../../fixtures/ai-examples/", $folder, "/previous/", $gone
                    )),
                ),)*)?
            ],
            files: &[$((
                $path,
                include_str!(concat!(
                    "../../../../fixtures/ai-examples/", $folder, "/after/", $path
                )),
            )),*],
            deleted: &[$($($gone),*)?],
        }
    };
}

/// The examples, at least one per command of `propose_change`, a new one at the end: the files
/// after, of those the ones that were there before (`changed`), and the deleted ones.
const EXAMPLES: &[Example] = &[
    example!(
        "adjustWalls",
        after: [
            "objects/wall-002/object.json",
            "objects/wall-003/object.json"
        ],
        changed: [
            "objects/wall-002/object.json",
            "objects/wall-003/object.json"
        ]
    ),
    example!(
        "changeObjectParameters",
        after: ["objects/wall-002/object.json"],
        changed: ["objects/wall-002/object.json"]
    ),
    example!(
        "changeStoreys",
        after: ["id-counters.json", "storeys.json"],
        changed: ["id-counters.json", "storeys.json"]
    ),
    example!(
        "createWall",
        after: ["id-counters.json", "objects/wall-007/object.json"],
        changed: ["id-counters.json"]
    ),
    example!(
        "createWalls",
        after: [
            "id-counters.json",
            "objects/wall-007/object.json",
            "objects/wall-008/object.json"
        ],
        changed: ["id-counters.json"]
    ),
    example!(
        "curveWall",
        after: ["objects/wall-006/object.json"],
        changed: ["objects/wall-006/object.json"]
    ),
    example!(
        "deleteObjects",
        after: ["id-counters.json"],
        changed: ["id-counters.json"],
        deleted: ["objects/wall-006/object.json"]
    ),
    example!(
        "joinCorners",
        after: [
            "objects/wall-003/object.json",
            "objects/wall-004/object.json"
        ],
        changed: [
            "objects/wall-003/object.json",
            "objects/wall-004/object.json"
        ]
    ),
    example!(
        "moveCorner",
        after: ["objects/wall-006/object.json"],
        changed: ["objects/wall-006/object.json"]
    ),
    example!(
        "moveObjects",
        after: ["objects/wall-006/object.json"],
        changed: ["objects/wall-006/object.json"]
    ),
    example!(
        "moveToStoreys",
        after: ["objects/wall-003/object.json"],
        changed: ["objects/wall-003/object.json"]
    ),
    example!(
        "offsetWall",
        after: ["objects/wall-006/object.json"],
        changed: ["objects/wall-006/object.json"]
    ),
    example!(
        "splitObjects",
        after: [
            "id-counters.json",
            "objects/wall-001/object.json",
            "objects/wall-005/object.json"
        ],
        changed: ["id-counters.json", "objects/wall-001/object.json"]
    ),
    example!(
        "splitWall",
        after: [
            "id-counters.json",
            "objects/wall-006/object.json",
            "objects/wall-007/object.json"
        ],
        changed: ["id-counters.json", "objects/wall-006/object.json"]
    ),
    example!(
        "switchReferenceSides",
        after: ["objects/wall-006/object.json"],
        changed: ["objects/wall-006/object.json"]
    ),
    example!(
        "transformObjects",
        after: ["objects/wall-006/object.json"],
        changed: ["objects/wall-006/object.json"]
    ),
    example!(
        "trimWall",
        after: [
            "objects/wall-001/object.json",
            "objects/wall-002/object.json"
        ],
        changed: [
            "objects/wall-001/object.json",
            "objects/wall-002/object.json"
        ]
    ),
    example!(
        "createWindow",
        after: ["id-counters.json", "objects/wall-001/window-001.json"],
        changed: ["id-counters.json"]
    ),
    example!(
        "createSlab",
        after: ["id-counters.json", "objects/slab-001/object.json"],
        changed: ["id-counters.json"]
    ),
    example!(
        "createSlabFromWalls",
        after: ["id-counters.json", "objects/slab-001/object.json"],
        changed: ["id-counters.json"]
    ),
    example!(
        "createSlabCutout",
        after: ["objects/slab-001/object.json"],
        changed: ["objects/slab-001/object.json"]
    ),
    example!(
        "editSlabOutline",
        after: ["objects/slab-001/object.json"],
        changed: ["objects/slab-001/object.json"]
    ),
    example!(
        "editSlabSlope",
        after: ["objects/slab-001/object.json"],
        changed: ["objects/slab-001/object.json"]
    ),
    example!(
        "createDoor",
        after: ["id-counters.json", "objects/wall-004/door-002.json"],
        changed: ["id-counters.json"]
    ),
    example!(
        "moveOpenings",
        after: ["objects/wall-002/door-001.json"],
        changed: ["objects/wall-002/door-001.json"]
    ),
    example!(
        "multiplyOpening",
        after: ["id-counters.json", "objects/wall-001/window-003.json"],
        changed: ["id-counters.json"]
    ),
    example!(
        "rehostOpening",
        after: ["objects/wall-004/window-002.json"],
        deleted: ["objects/wall-001/window-002.json"]
    ),
    example!(
        "fitOpenings",
        after: ["objects/wall-001/window-002.json"],
        changed: ["objects/wall-001/window-002.json"]
    ),
    example!(
        "flipOpenings",
        after: ["objects/wall-002/door-001.json"],
        changed: ["objects/wall-002/door-001.json"]
    ),
    example!(
        "resetToType",
        after: ["objects/wall-001/window-001.json"],
        changed: ["objects/wall-001/window-001.json"]
    ),
    example!(
        "takeIntoType",
        after: ["cad/window-types.json", "objects/wall-001/window-001.json"],
        changed: ["cad/window-types.json", "objects/wall-001/window-001.json"]
    ),
    example!(
        "saveAsType",
        after: [
            "cad/window-types.json",
            "id-counters.json",
            "objects/wall-001/window-001.json"
        ],
        changed: [
            "cad/window-types.json",
            "id-counters.json",
            "objects/wall-001/window-001.json"
        ]
    ),
    example!(
        "changeOpeningTypes",
        after: ["cad/window-types.json"],
        changed: ["cad/window-types.json"]
    ),
    example!(
        "changeObjectParameters" in "changeObjectParameters-slab",
        after: ["objects/slab-001/object.json"],
        changed: ["objects/slab-001/object.json"]
    ),
    example!(
        "createStair",
        after: ["id-counters.json", "objects/stair-001/object.json"],
        changed: ["id-counters.json"]
    ),
];

/// All examples.
pub(crate) fn all() -> &'static [Example] {
    EXAMPLES
}

/// The examples of the command `command`; none for a name that is no command.
pub(crate) fn of(command: &str) -> impl Iterator<Item = &'static Example> {
    EXAMPLES
        .iter()
        .filter(move |example| example.command == command)
}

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
