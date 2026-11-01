//! Beispiele je Befehl (#287): the example of each command of `propose_change` that
//! `describe_type` shows, with the input as the AI sends it and the files the project has
//! after it. They live in `fixtures/ai-examples/<befehl>/` (`input.json`, `after/…`,
//! `deleted.txt`), where the golden test `tests/ai_examples.rs` plays each of them over the
//! orchestrator, and are included when building.
//!
//! A new command needs its folder there and a line in [`EXAMPLES`]; the test of this module
//! asks for it, and that the lines hold what the folders hold.

/// The example of a command.
pub(crate) struct Example {
    /// The command, by the `type` of its input, e.g. `createWall`.
    pub(crate) command: &'static str,
    /// The input of `propose_change`, as the file holds it.
    pub(crate) input: &'static str,
    /// The files that are new or changed after the command, by their path in the project,
    /// with their text.
    pub(crate) files: &'static [(&'static str, &'static str)],
    /// The paths of the files the command deletes.
    pub(crate) deleted: &'static [&'static str],
}

/// An [`Example`] from the folder `fixtures/ai-examples/<command>/`: `after/<path>` for each
/// path, `deleted.txt` for `deleted`.
macro_rules! example {
    ($command:literal, [$($path:literal),* $(,)?]) => {
        Example {
            command: $command,
            input: include_str!(concat!("../../../../fixtures/ai-examples/", $command, "/input.json")),
            files: &[$((
                $path,
                include_str!(concat!(
                    "../../../../fixtures/ai-examples/", $command, "/after/", $path
                )),
            )),*],
            deleted: &[],
        }
    };
    ($command:literal, [$($path:literal),* $(,)?], deleted: [$($gone:literal),+ $(,)?]) => {
        Example {
            deleted: &[$($gone),+],
            ..example!($command, [$($path),*])
        }
    };
}

/// The examples, one per command of `propose_change`.
const EXAMPLES: &[Example] = &[
    example!(
        "adjustWalls",
        [
            "objects/wall-002/object.json",
            "objects/wall-003/object.json"
        ]
    ),
    example!("changeObjectParameters", ["objects/wall-002/object.json"]),
    example!("changeStoreys", ["id-counters.json", "storeys.json"]),
    example!(
        "createWall",
        ["id-counters.json", "objects/wall-007/object.json"]
    ),
    example!(
        "createWalls",
        [
            "id-counters.json",
            "objects/wall-007/object.json",
            "objects/wall-008/object.json"
        ]
    ),
    example!("curveWall", ["objects/wall-006/object.json"]),
    example!(
        "deleteObjects",
        ["id-counters.json"],
        deleted: ["objects/wall-006/object.json"]
    ),
    example!(
        "joinCorners",
        [
            "objects/wall-003/object.json",
            "objects/wall-004/object.json"
        ]
    ),
    example!("moveCorner", ["objects/wall-006/object.json"]),
    example!("moveObjects", ["objects/wall-006/object.json"]),
    example!("moveToStoreys", ["objects/wall-003/object.json"]),
    example!("offsetWall", ["objects/wall-006/object.json"]),
    example!(
        "splitObjects",
        [
            "id-counters.json",
            "objects/wall-001/object.json",
            "objects/wall-005/object.json"
        ]
    ),
    example!(
        "splitWall",
        [
            "id-counters.json",
            "objects/wall-006/object.json",
            "objects/wall-007/object.json"
        ]
    ),
    example!("switchReferenceSides", ["objects/wall-006/object.json"]),
    example!("transformObjects", ["objects/wall-006/object.json"]),
    example!(
        "trimWall",
        [
            "objects/wall-001/object.json",
            "objects/wall-002/object.json"
        ]
    ),
];

/// All examples, one per command.
pub(crate) fn all() -> &'static [Example] {
    EXAMPLES
}

/// The example of the command `command`, if there is one.
pub(crate) fn example(command: &str) -> Option<&'static Example> {
    EXAMPLES.iter().find(|example| example.command == command)
}

/// The example as Markdown: the input of `propose_change` and the files after.
pub(crate) fn describe(example: &Example) -> String {
    let mut text = format!(
        "## Beispiel\n\nEingabe von `propose_change`, so schickt sie die KI:\n\n```json\n{}\n```\n",
        example.input.trim_end()
    );
    if !example.files.is_empty() {
        text.push_str("\nDateien nachher (neue und geänderte, vollständig):\n");
        for (path, content) in example.files {
            text.push_str(&format!(
                "\n`{path}`\n\n```json\n{}\n```\n",
                content.trim_end()
            ));
        }
    }
    if !example.deleted.is_empty() {
        text.push_str("\nGelöschte Dateien:\n\n");
        for path in example.deleted {
            text.push_str(&format!("- `{path}`\n"));
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use super::super::proposal::ProposedChange;
    use super::super::schema::json_schema;
    use super::*;

    fn folder() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/ai-examples")
    }

    /// The commands of `propose_change`, one per variant of [`ProposedChange`] in its schema
    /// (no wildcard, no placeholder).
    fn commands() -> Vec<String> {
        let schema = json_schema::<ProposedChange>();
        schema["oneOf"]
            .as_array()
            .expect("the schema has a variant per command")
            .iter()
            .map(|variant| {
                variant["properties"]["type"]["const"]
                    .as_str()
                    .expect("each variant has its type")
                    .to_string()
            })
            .collect()
    }

    #[test]
    fn every_command_has_an_example() {
        let commands = commands();
        assert_eq!(commands.len(), 17, "the variants of ProposedChange");
        for command in &commands {
            assert!(
                example(command).is_some(),
                "the command {command} needs an example in fixtures/ai-examples/{command}/ \
                 and a line in EXAMPLES"
            );
        }
        assert_eq!(EXAMPLES.len(), commands.len(), "an example for no command");
    }

    #[test]
    fn the_examples_are_the_folders() {
        let read = |path: &Path| fs::read_to_string(path).unwrap().replace("\r\n", "\n");
        for example in EXAMPLES {
            let folder = folder().join(example.command);
            assert_eq!(
                example.input.replace("\r\n", "\n"),
                read(&folder.join("input.json"))
            );
            let mut listed: Vec<String> = Vec::new();
            let mut pending = vec![folder.join("after")];
            while let Some(current) = pending.pop() {
                for entry in fs::read_dir(&current).unwrap() {
                    let path = entry.unwrap().path();
                    if path.is_dir() {
                        pending.push(path);
                    } else {
                        let relative = path.strip_prefix(folder.join("after")).unwrap();
                        listed.push(relative.to_string_lossy().replace('\\', "/"));
                    }
                }
            }
            listed.sort();
            let embedded: Vec<&str> = example.files.iter().map(|(path, _)| *path).collect();
            assert_eq!(embedded, listed, "{}: the files after", example.command);
            for (path, content) in example.files {
                assert_eq!(
                    content.replace("\r\n", "\n"),
                    read(&folder.join("after").join(path)),
                    "{}: {path}",
                    example.command
                );
            }
            let deleted: Vec<String> = fs::read_to_string(folder.join("deleted.txt"))
                .map(|text| text.lines().map(str::to_string).collect())
                .unwrap_or_default();
            assert_eq!(example.deleted, deleted, "{}: deleted.txt", example.command);
        }
    }
}
