//! Paritäts-Seam (ADR 0001): changes of the wall, of the CAD Attributes and the messages of
//! the kernel's validation, played at Seam B in a new project and kept as Golden Files in
//! `app/tests/parity/`, which `app/tests/parity.test.ts` plays against the mock. Each test is
//! one file; see `support::parity` for what it holds and how to write it anew.

use serde_json::{Value, json};

mod support;
use support::parity::{call, check_parity, check_parity_with_freeforms};

/// A wall of the wall tool on the ground Storey from `start` to `end`, connected to nothing,
/// as the UI sends it.
fn wall(start: [f64; 2], end: [f64; 2]) -> serde_json::Value {
    json!({
        "baseStorey": "storey-ground",
        "start": start,
        "end": end,
        "parameters": [
            { "key": "height", "value": 2.8 },
            { "key": "thickness", "value": 0.24 },
        ],
    })
}

/// The base „Letzter Commit“ of the Compare Mode (#394), as the UI sends it.
fn last_commit() -> serde_json::Value {
    json!({ "kind": "lastCommit" })
}

/// `wall` with the connections `connections`.
fn connected(mut wall: serde_json::Value, connections: serde_json::Value) -> serde_json::Value {
    wall["connections"] = connections;
    wall
}

#[test]
fn wand_anlegen() {
    check_parity(
        "wand-anlegen",
        "„Wand anlegen“: eine Wand, eine ohne Länge und eine an eine fehlende Wand geknüpfte \
         (Meldungen der Prüfung), dann Rückgängig und Wiederholen.",
        &[
            call("createWall", json!([wall([0.0, 0.0], [4.0, 0.0])])),
            call("createWall", json!([wall([1.0, 1.0], [1.0, 1.0])])),
            call(
                "createWall",
                json!([connected(
                    wall([0.0, 2.0], [4.0, 2.0]),
                    json!({ "start": [{ "wallId": "wall-009", "end": "end" }], "end": [] }),
                )]),
            ),
            call("undo", json!([])),
            call("redo", json!([])),
        ],
    );
}

#[test]
fn versetzen() {
    check_parity(
        "versetzen",
        "„Versetzen“: eine Wand um 0,5 m, die verknüpfte Wand geht an der Ecke mit; dann eine \
         fehlende Wand (Fehler).",
        &[
            call(
                "createWalls",
                json!([
                    [wall([0.0, 0.0], [4.0, 0.0]), wall([4.0, 0.0], [4.0, 3.0])],
                    "open"
                ]),
            ),
            call("offsetWall", json!(["wall-001", 0.5])),
            call("offsetWall", json!(["wall-009", 0.5])),
        ],
    );
}

#[test]
fn waende_anlegen() {
    check_parity(
        "waende-anlegen",
        "„Wände anlegen“: ein offener Zug aus zwei Wänden, an der Ecke verknüpft, und ein \
         geschlossener Zug aus zwei Wänden (Fehler des Kernels).",
        &[
            call(
                "createWalls",
                json!([
                    [wall([0.0, 0.0], [4.0, 0.0]), wall([4.0, 0.0], [4.0, 3.0])],
                    "open"
                ]),
            ),
            call(
                "createWalls",
                json!([
                    [wall([0.0, 5.0], [4.0, 5.0]), wall([4.0, 5.0], [0.0, 5.0])],
                    "closed"
                ]),
            ),
        ],
    );
}

#[test]
fn verschieben() {
    check_parity(
        "verschieben",
        "„Verschieben“ einer Wand von zweien, dann eines fehlenden Bauteils (Fehler).",
        &[
            call("createWall", json!([wall([0.0, 0.0], [4.0, 0.0])])),
            call("createWall", json!([wall([0.0, 3.0], [4.0, 3.0])])),
            call("moveObjects", json!([["wall-001"], [1.0, 0.5]])),
            call("moveObjects", json!([["wall-007"], [1.0, 0.5]])),
        ],
    );
}

#[test]
fn ecke_verschieben() {
    check_parity(
        "ecke-verschieben",
        "„Ecke verschieben“: das Ende einer Wand an eine neue Stelle, die verknüpfte Wand geht \
         mit; dann auf den Anfang derselben Wand (Wand ohne Länge, Meldung der Prüfung).",
        &[
            call(
                "createWalls",
                json!([
                    [wall([0.0, 0.0], [4.0, 0.0]), wall([4.0, 0.0], [4.0, 3.0])],
                    "open"
                ]),
            ),
            call(
                "moveCorner",
                json!([{ "corner": { "wallId": "wall-001", "end": "end" }, "target": [5.0, 1.0] }]),
            ),
            call(
                "moveCorner",
                json!([{ "corner": { "wallId": "wall-001", "end": "end" }, "target": [0.0, 0.0] }]),
            ),
        ],
    );
}

#[test]
fn drehen() {
    check_parity(
        "drehen",
        "„Drehen“ einer Wand um 90° um ihren Anfang, dann einer Kopie um 45°.",
        &[
            call("createWall", json!([wall([0.0, 0.0], [4.0, 0.0])])),
            call(
                "transformObjects",
                json!([{
                    "entityIds": ["wall-001"],
                    "transformation": { "kind": "rotate", "centre": [0.0, 0.0], "angle": 90.0 },
                    "copies": 0,
                }]),
            ),
            call(
                "transformObjects",
                json!([{
                    "entityIds": ["wall-001"],
                    "transformation": { "kind": "rotate", "centre": [1.0, 1.0], "angle": 45.0 },
                    "copies": 1,
                }]),
            ),
        ],
    );
}

#[test]
fn teilen() {
    check_parity(
        "teilen",
        "„Wand teilen“: eine Wand an einem Punkt ihrer Achse, der neben die Achse geht; dann an \
         ihrem Anfang (Fehler).",
        &[
            call("createWall", json!([wall([0.0, 0.0], [4.0, 0.0])])),
            call(
                "splitWall",
                json!([{ "wallId": "wall-001", "distance": 1.5, "target": [1.5, 1.0] }]),
            ),
            call(
                "splitWall",
                json!([{ "wallId": "wall-001", "distance": 0.0, "target": [0.0, 1.0] }]),
            ),
        ],
    );
}

#[test]
fn stutzen() {
    check_parity(
        "stutzen",
        "„Stutzen“: der Überstand einer Wand hinter einer kreuzenden; dann eine Wand, die keine \
         andere kreuzt (Fehler des Kernels).",
        &[
            call("createWall", json!([wall([0.0, 0.0], [4.0, 0.0])])),
            call("createWall", json!([wall([3.0, -1.0], [3.0, 1.0])])),
            call(
                "trimWall",
                json!([{ "wallId": "wall-001", "point": [3.5, 0.0] }]),
            ),
            call("createWall", json!([wall([0.0, 5.0], [4.0, 5.0])])),
            call(
                "trimWall",
                json!([{ "wallId": "wall-003", "point": [2.0, 5.0] }]),
            ),
        ],
    );
}

#[test]
fn anpassen() {
    check_parity(
        "anpassen",
        "„Anpassen“: eine zu kurze und eine zu lange Wand bis an die Ziel-Wand, dann eine \
         parallele (Hinweis, keine Änderung).",
        &[
            call("createWall", json!([wall([0.0, 0.0], [0.0, 4.0])])),
            call("createWall", json!([wall([1.0, 1.0], [3.0, 1.0])])),
            call("createWall", json!([wall([6.0, 3.0], [-1.0, 3.0])])),
            call("createWall", json!([wall([5.0, 0.0], [5.0, 4.0])])),
            call(
                "adjustWalls",
                json!([{ "wallIds": ["wall-002", "wall-003"], "targetWall": "wall-001" }]),
            ),
            call(
                "adjustWalls",
                json!([{ "wallIds": ["wall-004"], "targetWall": "wall-001" }]),
            ),
        ],
    );
}

#[test]
fn kruemmen() {
    check_parity(
        "kruemmen",
        "„Kante krümmen“: eine Wand durch einen Punkt neben ihrer Mitte, dann wieder gerade.",
        &[
            call("createWall", json!([wall([0.0, 0.0], [4.0, 0.0])])),
            call(
                "curveWall",
                json!([{ "wallId": "wall-001", "through": [2.0, 1.0] }]),
            ),
            call(
                "curveWall",
                json!([{ "wallId": "wall-001", "through": [2.0, 0.0] }]),
            ),
        ],
    );
}

/// A window of the window tool in `wall`, its anchor point `anchor` `distance` metres along
/// the axis, its exterior on the side `side`: 1 m wide, 1.25 m high, 0.9 m above the floor
/// of the wall, on the Layer „Wand“, as the UI sends it (#331).
fn window(wall: &str, distance: f64, anchor: &str, side: &str) -> serde_json::Value {
    json!({
        "hostRef": wall,
        "distance": distance,
        "anchor": anchor,
        "exteriorSide": side,
        "parameters": [
            { "key": "width", "value": 1.0 },
            { "key": "height", "value": 1.25 },
            { "key": "sillHeight", "value": 0.9 },
            { "key": "layerRef", "value": "layer-001" },
        ],
    })
}

#[test]
fn fenster_anlegen() {
    check_parity(
        "fenster-anlegen",
        "„Fenster anlegen“ (#331): je ein Fenster mit dem Ankerpunkt links, in der Mitte und \
         rechts, eines über einem anderen (Überschneidung, blockiert), eines in einer \
         gekrümmten Wand auf der Sehne, dann Rückgängig und Wiederholen.",
        &[
            call("createWall", json!([wall([0.0, 0.0], [4.0, 0.0])])),
            call(
                "createWindow",
                json!([window("wall-001", 0.2, "left", "left")]),
            ),
            call(
                "createWindow",
                json!([window("wall-001", 2.0, "center", "left")]),
            ),
            call(
                "createWindow",
                json!([window("wall-001", 3.8, "right", "left")]),
            ),
            call(
                "createWindow",
                json!([window("wall-001", 2.3, "center", "left")]),
            ),
            call("createWall", json!([wall([0.0, 5.0], [4.0, 5.0])])),
            call(
                "curveWall",
                json!([{ "wallId": "wall-002", "through": [2.0, 7.0] }]),
            ),
            call(
                "createWindow",
                json!([window("wall-002", 3.0, "center", "right")]),
            ),
            call("undo", json!([])),
            call("redo", json!([])),
        ],
    );
}

/// A door of the door tool in `wall`, centred `distance` metres along the axis, its hinge at
/// the edge `hinge` and swinging to the wall side `swing`: 0.9 m wide, 2.1 m high, on the
/// Layer „Wand“, as the UI sends it (#335).
fn door(wall: &str, distance: f64, hinge: &str, swing: &str) -> serde_json::Value {
    json!({
        "hostRef": wall,
        "distance": distance,
        "anchor": "center",
        "hingeSide": hinge,
        "swingSide": swing,
        "parameters": [
            { "key": "width", "value": 1.0 },
            { "key": "height", "value": 2.1 },
            { "key": "layerRef", "value": "layer-001" },
        ],
    })
}

#[test]
fn tuer_anlegen() {
    check_parity(
        "tuer-anlegen",
        "„Tür anlegen“ (#335): je eine Tür in den vier Quadranten (Bandseite links oder rechts, \
         Aufschlag nach links oder rechts), eine über einer anderen (Überschneidung, blockiert), \
         dann Rückgängig.",
        &[
            call("createWall", json!([wall([0.0, 0.0], [8.0, 0.0])])),
            call("createDoor", json!([door("wall-001", 1.0, "left", "left")])),
            call(
                "createDoor",
                json!([door("wall-001", 3.0, "right", "left")]),
            ),
            call(
                "createDoor",
                json!([door("wall-001", 5.0, "left", "right")]),
            ),
            call(
                "createDoor",
                json!([door("wall-001", 7.0, "right", "right")]),
            ),
            call("createDoor", json!([door("wall-001", 6.5, "left", "left")])),
            call("undo", json!([])),
        ],
    );
}

/// `door` with its hinge on the left, swinging to the left, and `parameters` after the others.
fn door_with(wall: &str, distance: f64, parameters: serde_json::Value) -> serde_json::Value {
    let mut door = door(wall, distance, "left", "left");
    let list = door["parameters"].as_array_mut().unwrap();
    list.extend(parameters.as_array().unwrap().iter().cloned());
    door
}

/// „Einstellungen ändern“ of `door-001` with `settings`.
fn change_door(settings: serde_json::Value) -> (String, serde_json::Value) {
    call("changeObjectParameters", json!([["door-001"], settings]))
}

#[test]
fn tuer_zweifluegelig() {
    check_parity(
        "tuer-zweifluegelig",
        "Zweiflügelige Tür (#336): eine Tür mit Gang- und Standflügel (Anteil 0,6), ein Anteil \
         von 1 (blockiert), dann einflügelig mit einem Anteil (gilt nicht), Rückgängig.",
        &[
            call("createWall", json!([wall([0.0, 0.0], [6.0, 0.0])])),
            call(
                "createDoor",
                json!([door_with(
                    "wall-001",
                    2.0,
                    json!([
                        { "key": "width", "value": 1.6 },
                        { "key": "activeLeafShare", "value": 0.6 },
                        { "key": "doorKind", "value": "double" }
                    ])
                )]),
            ),
            change_door(json!([{ "key": "activeLeafShare", "value": 1.0 }])),
            change_door(json!([
                { "key": "doorKind", "value": "single" },
                { "key": "activeLeafShare", "value": 0.4 }
            ])),
            change_door(json!([{ "key": "doorKind", "value": "single" }])),
            call("undo", json!([])),
        ],
    );
}

#[test]
fn tuer_blattarten() {
    check_parity(
        "tuer-blattarten",
        "Blattarten der Tür (#336): ein Blatt mit Glasausschnitt, ein zu breiter Ausschnitt \
         (blockiert), ein Blatt ganz aus Glas, ohne Bodenluft und Griff, eine negative Bodenluft \
         (blockiert).",
        &[
            call("createWall", json!([wall([0.0, 0.0], [6.0, 0.0])])),
            call(
                "createDoor",
                json!([door_with(
                    "wall-001",
                    2.0,
                    json!([{ "key": "leaf.kind", "value": "glazedCutout" }])
                )]),
            ),
            change_door(json!([{ "key": "leaf.cutout.width", "value": 0.8 }])),
            change_door(json!([
                { "key": "leaf.kind", "value": "allGlass" },
                { "key": "undercut", "value": 0.0 },
                { "key": "handle", "value": false }
            ])),
            change_door(json!([{ "key": "undercut", "value": -0.01 }])),
        ],
    );
}

#[test]
fn tuer_kassetten() {
    check_parity(
        "tuer-kassetten",
        "Türblatt mit Kassetten (#444): ein Kassettenblatt mit den Standardwerten, 3 × 2 \
         Kassetten, Friese, die das Blatt ausfüllen, und Kassetten tiefer als das halbe Blatt \
         (beide blockiert, panelsDoNotFit), null Zeilen (blockiert), dann glatt mit einer \
         Kassettenzahl (gilt nicht).",
        &[
            call("createWall", json!([wall([0.0, 0.0], [6.0, 0.0])])),
            call(
                "createDoor",
                json!([door_with(
                    "wall-001",
                    2.0,
                    json!([{ "key": "leaf.kind", "value": "panelled" }])
                )]),
            ),
            change_door(json!([
                { "key": "leaf.panels.rows", "value": 3 },
                { "key": "leaf.panels.columns", "value": 2 }
            ])),
            change_door(json!([{ "key": "leaf.panels.stileWidth", "value": 0.3 }])),
            change_door(json!([{ "key": "leaf.panels.depth", "value": 0.02 }])),
            change_door(json!([{ "key": "leaf.panels.rows", "value": 0 }])),
            change_door(json!([
                { "key": "leaf.kind", "value": "plain" },
                { "key": "leaf.panels.rows", "value": 4 }
            ])),
        ],
    );
}

#[test]
fn tuer_zargenarten() {
    check_parity(
        "tuer-zargenarten",
        "Zargenarten der Tür (#336): eine Umfassungszarge, ihre Tiefe (gilt nicht), dann eine \
         Blockzarge mit eigener Tiefe, eine Ansichtsbreite von 0 (blockiert).",
        &[
            call("createWall", json!([wall([0.0, 0.0], [6.0, 0.0])])),
            call(
                "createDoor",
                json!([door_with(
                    "wall-001",
                    2.0,
                    json!([{ "key": "doorFrame.kind", "value": "wraparound" }])
                )]),
            ),
            change_door(json!([{ "key": "doorFrame.depth", "value": 0.2 }])),
            change_door(json!([
                { "key": "doorFrame.depth", "value": 0.2 },
                { "key": "doorFrame.kind", "value": "block" }
            ])),
            change_door(json!([{ "key": "doorFrame.width", "value": 0.0 }])),
        ],
    );
}

#[test]
fn tuer_aufschlag() {
    check_parity(
        "tuer-aufschlag",
        "Aufschlag-Symbol der Tür (#336): 45 Grad, gestrichelt, Stift 3; ein Winkel über 180 \
         Grad und ein Stift 300 (blockiert), dann ohne Bogen.",
        &[
            call("createWall", json!([wall([0.0, 0.0], [6.0, 0.0])])),
            call(
                "createDoor",
                json!([door_with(
                    "wall-001",
                    2.0,
                    json!([
                        { "key": "swingSymbol.angle", "value": 45.0 },
                        { "key": "swingSymbol.arc", "value": "dashed" },
                        { "key": "swingSymbol.pen", "value": 3 }
                    ])
                )]),
            ),
            change_door(json!([
                { "key": "swingSymbol.angle", "value": 200.0 },
                { "key": "swingSymbol.pen", "value": 300 }
            ])),
            change_door(json!([{ "key": "swingSymbol.arc", "value": "none" }])),
        ],
    );
}

#[test]
fn ecke_verschieben_mit_fenster() {
    check_parity(
        "ecke-verschieben-mit-fenster",
        "„Ecke verschieben“ mit Fenster (#330, ADR 0018): die Wand wird über ihre Ecke gekürzt, \
         bis das Fenster herausragt; das ist erlaubt, ohne Fehler und Warnung, dann Rückgängig.",
        &[
            call("createWall", json!([wall([0.0, 0.0], [4.0, 0.0])])),
            call(
                "createWindow",
                json!([window("wall-001", 3.0, "center", "left")]),
            ),
            call(
                "moveCorner",
                json!([{ "corner": { "wallId": "wall-001", "end": "end" }, "target": [3.0, 0.0] }]),
            ),
            call("undo", json!([])),
        ],
    );
}

#[test]
fn stutzen_mit_fenster() {
    check_parity(
        "stutzen-mit-fenster",
        "„Stutzen“ mit Fenstern (#302, ADR 0018): am Anfang gestutzt bleiben die Fenster an \
         ihrer Stelle im Grundriss, eines ragt danach heraus; am Ende gestutzt ragt eines \
         heraus; ein Mittelstück gibt die Fenster dahinter an die neue Wand, je eines ragt \
         heraus. Herausragen ist erlaubt, die Änderungen gehen durch, dann Rückgängig.",
        &[
            call("createWall", json!([wall([0.0, 0.0], [6.0, 0.0])])),
            call("createWall", json!([wall([1.0, -1.0], [1.0, 1.0])])),
            call("createWall", json!([wall([5.0, -1.0], [5.0, 1.0])])),
            call(
                "createWindow",
                json!([window("wall-001", 1.3, "center", "left")]),
            ),
            call(
                "createWindow",
                json!([window("wall-001", 3.0, "center", "left")]),
            ),
            call(
                "createWindow",
                json!([window("wall-001", 5.2, "center", "left")]),
            ),
            call(
                "trimWall",
                json!([{ "wallId": "wall-001", "point": [0.5, 0.0] }]),
            ),
            call(
                "trimWall",
                json!([{ "wallId": "wall-001", "point": [5.5, 0.0] }]),
            ),
            call("undo", json!([])),
            call("undo", json!([])),
            call("createWall", json!([wall([0.0, 5.0], [6.0, 5.0])])),
            call("createWall", json!([wall([2.0, 4.0], [2.0, 6.0])])),
            call("createWall", json!([wall([4.0, 4.0], [4.0, 6.0])])),
            call(
                "createWindow",
                json!([window("wall-004", 1.7, "center", "left")]),
            ),
            call(
                "createWindow",
                json!([window("wall-004", 4.3, "center", "left")]),
            ),
            call(
                "trimWall",
                json!([{ "wallId": "wall-004", "point": [3.0, 5.0] }]),
            ),
            call("undo", json!([])),
        ],
    );
}

#[test]
fn teilen_mit_fenster() {
    check_parity(
        "teilen-mit-fenster",
        "„Wand teilen“ mit Fenstern (#302, ADR 0018): das Fenster vor dem Teilungspunkt bleibt \
         und ragt aus der kürzeren Wand heraus, das dahinter geht in die neue Wand; \
         Herausragen ist erlaubt, die Änderung geht durch, dann Rückgängig.",
        &[
            call("createWall", json!([wall([0.0, 0.0], [4.0, 0.0])])),
            call(
                "createWindow",
                json!([window("wall-001", 0.6, "center", "left")]),
            ),
            call(
                "createWindow",
                json!([window("wall-001", 1.7, "center", "left")]),
            ),
            call(
                "splitWall",
                json!([{ "wallId": "wall-001", "distance": 1.0, "target": [1.0, 0.2] }]),
            ),
            call("undo", json!([])),
        ],
    );
}

#[test]
fn anpassen_mit_fenster() {
    check_parity(
        "anpassen-mit-fenster",
        "„Anpassen“ mit Fenstern (#302, ADR 0018): der Anfang einer zu kurzen Wand geht bis an \
         die Ziel-Wand, ihr Fenster bleibt an seiner Stelle; der Anfang einer zu langen Wand \
         wird gekürzt, ihr Fenster ragt heraus: erlaubt, die Änderung geht durch, dann \
         Rückgängig.",
        &[
            call("createWall", json!([wall([0.0, 0.0], [0.0, 4.0])])),
            call("createWall", json!([wall([1.0, 1.0], [4.0, 1.0])])),
            call("createWall", json!([wall([-1.0, 3.0], [4.0, 3.0])])),
            call(
                "createWindow",
                json!([window("wall-002", 1.0, "center", "left")]),
            ),
            call(
                "createWindow",
                json!([window("wall-003", 1.3, "center", "left")]),
            ),
            call(
                "adjustWalls",
                json!([{ "wallIds": ["wall-002", "wall-003"], "targetWall": "wall-001" }]),
            ),
            call("undo", json!([])),
        ],
    );
}

#[test]
fn versetzen_mit_fenster() {
    check_parity(
        "versetzen-mit-fenster",
        "„Versetzen“ mit Fenster (#302, ADR 0018): die verknüpfte Wand wird an der Ecke kürzer, \
         ihr Fenster behält den Abstand zum Anfang und ragt heraus; erlaubt, die Änderung geht \
         durch, dann Rückgängig.",
        &[
            call(
                "createWalls",
                json!([
                    [wall([0.0, 0.0], [4.0, 0.0]), wall([4.0, 0.0], [4.0, 3.0])],
                    "open"
                ]),
            ),
            call(
                "createWindow",
                json!([window("wall-002", 2.2, "center", "left")]),
            ),
            call("offsetWall", json!(["wall-001", 0.5])),
            call("undo", json!([])),
        ],
    );
}

#[test]
fn fenster_einstellungen_aendern() {
    check_parity(
        "fenster-einstellungen-aendern",
        "„Einstellungen ändern“ an Fenstern (#332): zwei Fenster zusammen höher, eines breiter \
         und im Bestand, eines so breit, dass es das andere überschneidet (blockiert), dann \
         Außenseite und Brüstungshöhe, Rückgängig.",
        &[
            call("createWall", json!([wall([0.0, 0.0], [6.0, 0.0])])),
            call(
                "createWindow",
                json!([window("wall-001", 1.5, "center", "left")]),
            ),
            call(
                "createWindow",
                json!([window("wall-001", 4.0, "center", "left")]),
            ),
            call(
                "changeObjectParameters",
                json!([
                    ["window-001", "window-002"],
                    [{ "key": "height", "value": 1.4 }]
                ]),
            ),
            call(
                "changeObjectParameters",
                json!([
                    ["window-001"],
                    [
                        { "key": "width", "value": 1.5 },
                        { "key": "renovationStatus", "value": "existing" }
                    ]
                ]),
            ),
            call(
                "changeObjectParameters",
                json!([["window-002"], [{ "key": "width", "value": 4.0 }]]),
            ),
            call(
                "changeObjectParameters",
                json!([
                    ["window-002"],
                    [
                        { "key": "exteriorSide", "value": "right" },
                        { "key": "sillHeight", "value": 0.5 }
                    ]
                ]),
            ),
            call("undo", json!([])),
        ],
    );
}

#[test]
fn oeffnung_verschieben_blockiert_mit_warnung() {
    check_parity(
        "oeffnung-verschieben-blockiert-mit-warnung",
        "„Öffnung verschieben“, blockiert (#337, #302): ein Fenster ganz über das Wandende \
         hinaus (berührt die Wand nicht mehr) und eines auf ein anderes; der Bericht trägt \
         beide Fehler, dann eines nur ganz über das Wandende hinaus (blockiert, ADR 0018) und \
         zurück.",
        &[
            call("createWall", json!([wall([0.0, 0.0], [6.0, 0.0])])),
            call(
                "createWindow",
                json!([window("wall-001", 1.0, "center", "left")]),
            ),
            call(
                "createWindow",
                json!([window("wall-001", 3.0, "center", "left")]),
            ),
            call(
                "createWindow",
                json!([window("wall-001", 5.0, "center", "left")]),
            ),
            call(
                "moveOpenings",
                json!([[
                    { "entityId": "window-003", "centerDistance": 7.0 },
                    { "entityId": "window-001", "centerDistance": 3.3 }
                ]]),
            ),
            call(
                "moveOpenings",
                json!([[{ "entityId": "window-003", "centerDistance": 7.0 }]]),
            ),
            call(
                "moveOpenings",
                json!([[{ "entityId": "window-001", "centerDistance": 3.3 }]]),
            ),
            call(
                "moveOpenings",
                json!([[{ "entityId": "window-003", "centerDistance": 5.0 }]]),
            ),
        ],
    );
}

#[test]
fn oeffnung_verschieben() {
    check_parity(
        "oeffnung-verschieben",
        "„Öffnung verschieben“ (#337): ein Fenster entlang der Wand, zwei Fenster zusammen, \
         eines auf das andere (blockiert), eines ganz über das Wandende hinaus (berührt die \
         Wand nicht mehr, blockiert, ADR 0018), dieselbe Mitte (kein Schritt), Rückgängig.",
        &[
            call("createWall", json!([wall([0.0, 0.0], [6.0, 0.0])])),
            call(
                "createWindow",
                json!([window("wall-001", 1.5, "center", "left")]),
            ),
            call(
                "createWindow",
                json!([window("wall-001", 4.5, "center", "left")]),
            ),
            call(
                "moveOpenings",
                json!([[{ "entityId": "window-001", "centerDistance": 2.5 }]]),
            ),
            call(
                "moveOpenings",
                json!([[
                    { "entityId": "window-001", "centerDistance": 1.0 },
                    { "entityId": "window-002", "centerDistance": 5.0 }
                ]]),
            ),
            call(
                "moveOpenings",
                json!([[{ "entityId": "window-001", "centerDistance": 4.6 }]]),
            ),
            call(
                "moveOpenings",
                json!([[{ "entityId": "window-002", "centerDistance": 7.0 }]]),
            ),
            call(
                "moveOpenings",
                json!([[{ "entityId": "window-001", "centerDistance": 1.0 }]]),
            ),
            call("undo", json!([])),
        ],
    );
}

/// A door 0.9 m wide at `distance` in `wall`, whose clear width of 0.78 m is below the standard
/// minimum of 0.80 m (the hint „schmale Tür“, #347).
fn narrow_door(wall: &str, distance: f64) -> serde_json::Value {
    let mut door = door(wall, distance, "left", "left");
    door["parameters"][0]["value"] = json!(0.9);
    door
}

/// A window 1.0 m wide at `distance` in `wall` with its sill at 1.0 m and 2.0 m high, which
/// reaches beyond the 2.8 m of the walls of these tests (allowed, ADR 0018).
fn tall_window(wall: &str, distance: f64) -> serde_json::Value {
    let mut window = window(wall, distance, "center", "left");
    window["parameters"][1]["value"] = json!(2.0);
    window["parameters"][2]["value"] = json!(1.0);
    window
}

#[test]
fn in_wand_einpassen() {
    check_parity(
        "in-wand-einpassen",
        "„In Wand einpassen“ (#347): ein Fenster, das über Wandende und Wandhöhe hinausragt \
         (ADR 0018), eingepasst (verschoben), \
         dasselbe noch einmal (kein Schritt), keine Öffnung / eine ID ohne Öffnung (Fehler), \
         eine schmale Tür (Hinweis), Rückgängig.",
        &[
            call("createWall", json!([wall([0.0, 0.0], [6.0, 0.0])])),
            call("createWindow", json!([tall_window("wall-001", 5.8)])),
            call("fitOpenings", json!([["window-001"]])),
            call("fitOpenings", json!([["window-001"]])),
            call("fitOpenings", json!([[]])),
            call("fitOpenings", json!([["window-009"]])),
            call("createWall", json!([wall([0.0, 4.0], [6.0, 4.0])])),
            call("createDoor", json!([narrow_door("wall-002", 3.0)])),
            call("undo", json!([])),
        ],
    );
}

#[test]
fn oeffnung_multiplizieren() {
    check_parity(
        "oeffnung-multiplizieren",
        "„Öffnung multiplizieren“ (#339): zwei Kopien eines Fensters mit Abstand, eine Kopie \
         ganz über das Wandende hinaus (berührt die Wand nicht, blockiert, ADR 0018), eine \
         Kopie auf das Fenster \
         (blockiert), kein Fenster / keine Kopie (Fehler), Rückgängig.",
        &[
            call("createWall", json!([wall([0.0, 0.0], [6.0, 0.0])])),
            call(
                "createWindow",
                json!([window("wall-001", 1.0, "center", "left")]),
            ),
            call(
                "multiplyOpening",
                json!([{ "entityId": "window-001", "count": 2, "distance": 1.5 }]),
            ),
            call(
                "multiplyOpening",
                json!([{ "entityId": "window-003", "count": 1, "distance": 3.0 }]),
            ),
            call(
                "multiplyOpening",
                json!([{ "entityId": "window-001", "count": 1, "distance": 0.5 }]),
            ),
            call(
                "multiplyOpening",
                json!([{ "entityId": "wall-001", "count": 1, "distance": 1.5 }]),
            ),
            call(
                "multiplyOpening",
                json!([{ "entityId": "window-001", "count": 0, "distance": 1.5 }]),
            ),
            call("undo", json!([])),
        ],
    );
}

#[test]
fn oeffnung_andere_wand() {
    check_parity(
        "oeffnung-andere-wand",
        "„In andere Wand verschieben“ (#338): ein Fenster in eine Wand gleicher Richtung, eines \
         in eine Wand in Gegenrichtung (die Seite im Raum bleibt), eines auf ein anderes \
         (blockiert), eines ganz über das Wandende hinaus (berührt die Wand nicht, blockiert, \
         ADR 0018), Rückgängig.",
        &[
            call("createWall", json!([wall([0.0, 0.0], [6.0, 0.0])])),
            call("createWall", json!([wall([0.0, 3.0], [6.0, 3.0])])),
            call("createWall", json!([wall([6.0, 6.0], [0.0, 6.0])])),
            call(
                "createWindow",
                json!([window("wall-001", 1.5, "center", "left")]),
            ),
            call(
                "createWindow",
                json!([window("wall-001", 4.5, "center", "left")]),
            ),
            call(
                "rehostOpening",
                json!([{ "entityId": "window-001", "hostRef": "wall-002", "centerDistance": 3.0 }]),
            ),
            call(
                "rehostOpening",
                json!([{ "entityId": "window-002", "hostRef": "wall-003", "centerDistance": 2.0 }]),
            ),
            call(
                "rehostOpening",
                json!([{ "entityId": "window-002", "hostRef": "wall-002", "centerDistance": 3.4 }]),
            ),
            call(
                "rehostOpening",
                json!([{ "entityId": "window-002", "hostRef": "wall-002", "centerDistance": 7.0 }]),
            ),
            call("undo", json!([])),
        ],
    );
}

/// „Links/rechts spiegeln“ (`hinge`) or „Aufschlag wechseln“ (`swing`) of `ids` (#342).
fn flip_openings(ids: &[&str], flip: &str) -> (String, serde_json::Value) {
    call("flipOpenings", json!([{ "entityIds": ids, "flip": flip }]))
}

#[test]
fn tuer_spiegeln() {
    check_parity(
        "tuer-spiegeln",
        "„Links/rechts spiegeln“ (#342) einer Tür: die Bandseite wechselt, der Aufschlag bleibt \
         (die DIN-Richtung folgt); zweimal gibt den Anfang, zwei Türen auf einmal, eine \
         unbekannte ID und eine Wand (ungültig), Rückgängig.",
        &[
            call("createWall", json!([wall([0.0, 0.0], [6.0, 0.0])])),
            call(
                "createDoor",
                json!([door("wall-001", 1.0, "left", "right")]),
            ),
            call(
                "createDoor",
                json!([door("wall-001", 3.0, "right", "left")]),
            ),
            flip_openings(&["door-001"], "hinge"),
            flip_openings(&["door-001"], "hinge"),
            flip_openings(&["door-001", "door-002"], "hinge"),
            flip_openings(&["door-009"], "hinge"),
            flip_openings(&["wall-001"], "hinge"),
            call("undo", json!([])),
        ],
    );
}

#[test]
fn aufschlag_wechseln() {
    check_parity(
        "aufschlag-wechseln",
        "„Aufschlag wechseln“ (#342): die Tür schlägt zur anderen Wandseite auf, die Bandseite \
         bleibt; mehrere Türen auf einmal, ein Fenster (ungültig), Rückgängig.",
        &[
            call("createWall", json!([wall([0.0, 0.0], [6.0, 0.0])])),
            call(
                "createDoor",
                json!([door("wall-001", 1.0, "left", "right")]),
            ),
            call(
                "createDoor",
                json!([door("wall-001", 3.0, "right", "left")]),
            ),
            call(
                "createWindow",
                json!([window("wall-001", 5.0, "center", "left")]),
            ),
            flip_openings(&["door-001"], "swing"),
            flip_openings(&["door-001", "door-002"], "swing"),
            flip_openings(&["window-001"], "swing"),
            call("undo", json!([])),
        ],
    );
}

#[test]
fn fenster_spiegeln() {
    check_parity(
        "fenster-spiegeln",
        "„Links/rechts spiegeln“ (#342) eines Fensters: die Felder tauschen Platz und Anschlag, \
         die Pfosten stehen vom anderen Rand; ein Fenster ohne Teilung bleibt (keine Änderung), \
         zweimal gibt den Anfang, Rückgängig.",
        &[
            call("createWall", json!([wall([0.0, 0.0], [6.0, 0.0])])),
            call(
                "createWindow",
                json!([window_with(
                    "wall-001",
                    1.5,
                    json!([
                        { "key": "division", "value": true },
                        bars("division.mullions", &[[0.3, 0.08]]),
                        division_fields(&[["turn", "left"], ["tiltTurn", "right"]])
                    ])
                )]),
            ),
            call(
                "createWindow",
                json!([window("wall-001", 4.5, "center", "left")]),
            ),
            flip_openings(&["window-001"], "hinge"),
            flip_openings(&["window-001"], "hinge"),
            flip_openings(&["window-002"], "hinge"),
            call("undo", json!([])),
        ],
    );
}

/// „Spiegeln“ of `ids` at the vertical line through `x`, themselves or `copies` copies.
fn mirror(ids: &[&str], x: f64, copies: u32) -> (String, serde_json::Value) {
    call(
        "transformObjects",
        json!([{
            "entityIds": ids,
            "transformation": { "kind": "mirror", "axis": [[x, 0.0], [x, 1.0]] },
            "copies": copies,
        }]),
    )
}

#[test]
fn wand_mit_oeffnungen_spiegeln() {
    let sliding = json!([{ "key": "doorKind", "value": "sliding" }]);
    check_parity(
        "wand-mit-oeffnungen-spiegeln",
        "„Spiegeln“ einer Wand mit Fenstern und Türen (#654): Bandseite, Schieberichtung und \
         Teilung wechseln die Seite, der Aufschlag bleibt; ein Fenster mit seiner Wand gewählt \
         zählt nicht extra, allein geht es nicht; zweimal gibt den Anfang, dann eine \
         gespiegelte und zwei verschobene Kopien, Rückgängig.",
        &[
            call("createWall", json!([wall([0.0, 0.0], [6.0, 0.0])])),
            call(
                "createDoor",
                json!([door("wall-001", 1.0, "left", "right")]),
            ),
            call("createDoor", json!([door_with("wall-001", 3.0, sliding)])),
            call(
                "createWindow",
                json!([window_with(
                    "wall-001",
                    5.0,
                    json!([
                        { "key": "division", "value": true },
                        bars("division.mullions", &[[0.3, 0.08]]),
                        division_fields(&[["turn", "left"], ["tiltTurn", "right"]])
                    ])
                )]),
            ),
            mirror(&["wall-001"], 8.0, 0),
            mirror(&["window-001"], 8.0, 0),
            mirror(&["window-001", "wall-001"], 8.0, 0),
            mirror(&["wall-001"], 8.0, 1),
            call(
                "transformObjects",
                json!([{
                    "entityIds": ["wall-001"],
                    "transformation": { "kind": "move", "offset": [0.0, 3.0] },
                    "copies": 2,
                }]),
            ),
            call("undo", json!([])),
        ],
    );
}

#[test]
fn eckfenster_spiegeln() {
    check_parity(
        "eckfenster-spiegeln",
        "„Spiegeln“ zweier verknüpfter Wände mit einem Eckfenster (#654): ein Pfosten des \
         eigenen Schenkels außerhalb seines Rahmens ist blockiert; die Ecke liegt danach \
         am anderen Wandende; dann eine gespiegelte Kopie; eine Wand allein ist blockiert, \
         weil das Eckfenster seine Ecke verlöre.",
        &[
            call("createWall", json!([wall([0.0, 0.0], [4.0, 0.0])])),
            call(
                "createWall",
                json!([connected(
                    wall([4.0, 0.0], [4.0, 3.0]),
                    json!({ "start": [{ "wallId": "wall-001", "end": "end" }], "end": [] }),
                )]),
            ),
            call(
                "createWindow",
                json!([corner_window(
                    "wall-001",
                    3.5,
                    json!([
                        { "key": "corner", "value": true },
                        { "key": "corner.end", "value": "end" },
                        { "key": "corner.legWidth", "value": 0.8 },
                        { "key": "corner.division", "value": true },
                        bars("corner.division.mullions", &[[0.3, 0.06]])
                    ])
                )]),
            ),
            change_window(
                "window-001",
                json!([
                    { "key": "division", "value": true },
                    bars("division.mullions", &[[3.0, 0.06]])
                ]),
            ),
            mirror(&["wall-001", "wall-002"], 6.0, 0),
            mirror(&["wall-001", "wall-002"], 6.0, 1),
            mirror(&["wall-001"], 6.0, 0),
        ],
    );
}

#[test]
fn fenster_loeschen() {
    check_parity(
        "fenster-loeschen",
        "„Löschen“ eines Fensters (#332): nur das Fenster geht, die Wand bleibt; Rückgängig; \
         dann die Wand, mit der ihre Fenster gehen; Rückgängig.",
        &[
            call("createWall", json!([wall([0.0, 0.0], [6.0, 0.0])])),
            call(
                "createWindow",
                json!([window("wall-001", 1.5, "center", "left")]),
            ),
            call(
                "createWindow",
                json!([window("wall-001", 4.0, "center", "left")]),
            ),
            call("deleteObjects", json!([["window-001"]])),
            call("undo", json!([])),
            call("deleteObjects", json!([["wall-001"]])),
            call("undo", json!([])),
        ],
    );
}

/// [`window`] with the further `parameters` (#333).
fn window_with(wall: &str, distance: f64, parameters: serde_json::Value) -> serde_json::Value {
    let mut window = window(wall, distance, "center", "left");
    let list = window["parameters"].as_array_mut().unwrap();
    list.extend(parameters.as_array().unwrap().iter().cloned());
    window
}

/// „Einstellungen ändern“ of `window` with `settings`.
fn change_window(window: &str, settings: serde_json::Value) -> (String, serde_json::Value) {
    call("changeObjectParameters", json!([[window], settings]))
}

#[test]
fn fenster_rahmen() {
    check_parity(
        "fenster-rahmen",
        "Rahmen und Einbau des Fensters (#333): ein Fenster mit eigener Einbaufuge, \
         Einbauposition und Rahmen, eines mit zu breitem Rahmen (blockiert), dann die Breiten je \
         Seite, eine Breite von 0 (blockiert), das berechnete Rahmenmaß (ungültig), Rückgängig.",
        &[
            call("createWall", json!([wall([0.0, 0.0], [6.0, 0.0])])),
            call(
                "createWindow",
                json!([window_with(
                    "wall-001",
                    1.5,
                    json!([
                        { "key": "installationGap", "value": 0.015 },
                        { "key": "insetReference", "value": "exterior" },
                        { "key": "insetOffset", "value": 0.02 },
                        { "key": "frame.width", "value": 0.09 },
                        { "key": "frame.depth", "value": 0.06 }
                    ])
                )]),
            ),
            call(
                "createWindow",
                json!([window_with(
                    "wall-001",
                    4.0,
                    json!([{ "key": "frame.width", "value": 0.6 }])
                )]),
            ),
            change_window(
                "window-001",
                json!([
                    { "key": "frame.sides", "value": "perSide" },
                    { "key": "frame.widths.top", "value": 0.12 }
                ]),
            ),
            change_window(
                "window-001",
                json!([{ "key": "frame.widths.left", "value": 0.0 }]),
            ),
            change_window("window-001", json!([{ "key": "frameWidth", "value": 1.0 }])),
            call("undo", json!([])),
        ],
    );
}

#[test]
fn fenster_hoehe_bezug() {
    check_parity(
        "fenster-hoehe-bezug",
        "Höhe des Fensters mit Bezug und Anker (#334): ein Fenster mit Sturz fest bei 2,10 m,          die Höhe 1,00 m verschiebt die Unterkante, der Anker zurück auf unten lässt sie stehen, der Bezug Projektnull, der Bezug Oberkante          der Decke (ohne Decke darunter ab Wandunterkante, #348), Rückgängig.",
        &[
            call("createWall", json!([wall([0.0, 0.0], [6.0, 0.0])])),
            call(
                "createWindow",
                json!([window("wall-001", 1.5, "center", "left")]),
            ),
            change_window(
                "window-001",
                json!([
                    { "key": "heightAnchor", "value": "top" },
                    { "key": "headHeight", "value": 2.1 }
                ]),
            ),
            change_window("window-001", json!([{ "key": "height", "value": 1.0 }])),
            change_window(
                "window-001",
                json!([{ "key": "heightAnchor", "value": "bottom" }]),
            ),
            change_window(
                "window-001",
                json!([{ "key": "heightReference", "value": "projectZero" }]),
            ),
            change_window(
                "window-001",
                json!([{ "key": "heightReference", "value": "slabTop" }]),
            ),
            call("undo", json!([])),
        ],
    );
}

#[test]
fn fenster_hoehe_bezug_mit_versatz() {
    let mut raised = wall([0.0, 0.0], [6.0, 0.0]);
    raised["parameters"]
        .as_array_mut()
        .unwrap()
        .push(json!({ "key": "baseOffset", "value": 0.5 }));
    check_parity(
        "fenster-hoehe-bezug-mit-versatz",
        "Höhe des Fensters mit Bezug (#334, #302) in einer Wand mit Versatz 0,5 m: die \
         Brüstung 0,90 m ab Projektnull und ab Geschoss liegt 0,40 m über der Wandunterkante, \
         ab Wandunterkante wieder 0,90 m; ab Projektnull auf 0,30 m ragt das Fenster unten \
         heraus (erlaubt, ADR 0018), dann Rückgängig.",
        &[
            call("createWall", json!([raised])),
            call(
                "createWindow",
                json!([window("wall-001", 1.5, "center", "left")]),
            ),
            change_window(
                "window-001",
                json!([{ "key": "heightReference", "value": "projectZero" }]),
            ),
            change_window(
                "window-001",
                json!([{ "key": "heightReference", "value": "storey" }]),
            ),
            change_window(
                "window-001",
                json!([{ "key": "heightReference", "value": "wallBase" }]),
            ),
            change_window(
                "window-001",
                json!([
                    { "key": "heightReference", "value": "projectZero" },
                    { "key": "sillHeight", "value": 0.3 }
                ]),
            ),
            call("undo", json!([])),
        ],
    );
}

#[test]
fn fenster_verglasung() {
    check_parity(
        "fenster-verglasung",
        "Verglasung des Fensters (#333): ein Fenster mit Glasdicke, Baustoff und drei Scheiben, \
         dann vier Scheiben und eine Glasdicke von 0 (blockiert).",
        &[
            call("createWall", json!([wall([0.0, 0.0], [6.0, 0.0])])),
            call(
                "createWindow",
                json!([window_with(
                    "wall-001",
                    1.5,
                    json!([
                        { "key": "glazing.thickness", "value": 0.044 },
                        { "key": "glazing.materialRef", "value": "material-001" },
                        { "key": "glazing.panes", "value": 3 }
                    ])
                )]),
            ),
            change_window(
                "window-001",
                json!([{ "key": "glazing.panes", "value": 4 }]),
            ),
            change_window(
                "window-001",
                json!([{ "key": "glazing.thickness", "value": 0.0 }]),
            ),
        ],
    );
}

#[test]
fn fenster_fensterbank() {
    check_parity(
        "fenster-fensterbank",
        "Fensterbänke des Fensters (#333): ein Fenster mit Fensterbank außen, dann die innen \
         dazu, eine Dicke von 0 (blockiert), die außen aus und ein Wert der ausgeschalteten \
         (ungültig), Rückgängig.",
        &[
            call("createWall", json!([wall([0.0, 0.0], [6.0, 0.0])])),
            call(
                "createWindow",
                json!([window_with(
                    "wall-001",
                    1.5,
                    json!([
                        { "key": "sillExterior", "value": true },
                        { "key": "sillExterior.projection", "value": 0.08 }
                    ])
                )]),
            ),
            change_window(
                "window-001",
                json!([
                    { "key": "sillInterior", "value": true },
                    { "key": "sillInterior.thickness", "value": 0.03 }
                ]),
            ),
            change_window(
                "window-001",
                json!([{ "key": "sillExterior.thickness", "value": 0.0 }]),
            ),
            change_window(
                "window-001",
                json!([{ "key": "sillExterior", "value": false }]),
            ),
            change_window(
                "window-001",
                json!([{ "key": "sillExterior.projection", "value": 0.1 }]),
            ),
            call("undo", json!([])),
        ],
    );
}

#[test]
fn leeres_fenster() {
    check_parity(
        "leeres-fenster",
        "Leeres Fenster (#333): ein Fenster ohne Rahmen und Glas, eine Glasdicke daran \
         (ungültig), dann wieder ein Fenster mit Rahmen und Glas, Rückgängig.",
        &[
            call("createWall", json!([wall([0.0, 0.0], [6.0, 0.0])])),
            call(
                "createWindow",
                json!([window_with(
                    "wall-001",
                    1.5,
                    json!([{ "key": "windowKind", "value": "empty" }])
                )]),
            ),
            change_window(
                "window-001",
                json!([{ "key": "glazing.thickness", "value": 0.03 }]),
            ),
            change_window(
                "window-001",
                json!([{ "key": "windowKind", "value": "standard" }]),
            ),
            call("undo", json!([])),
        ],
    );
}

/// The mullions or transoms `key` of a division with a row per `[position, width]` (#341).
fn bars(key: &str, bars: &[[f64; 2]]) -> serde_json::Value {
    let rows: Vec<serde_json::Value> = bars
        .iter()
        .map(|[position, width]| {
            json!([
                { "key": "position", "value": position },
                { "key": "width", "value": width }
            ])
        })
        .collect();
    json!({ "key": key, "value": rows })
}

/// The fields of a division with a row per `[operation, hinge]`, `""` for no hinge (#341).
fn division_fields(fields: &[[&str; 2]]) -> serde_json::Value {
    let rows: Vec<serde_json::Value> = fields
        .iter()
        .map(|[operation, hinge]| {
            let hinge = if hinge.is_empty() {
                serde_json::Value::Null
            } else {
                json!(hinge)
            };
            json!([
                { "key": "operation", "value": operation },
                { "key": "hinge", "value": hinge }
            ])
        })
        .collect();
    json!({ "key": "division.fields", "value": rows })
}

#[test]
fn fenster_teilung() {
    check_parity(
        "fenster-teilung",
        "Teilung des Fensters (#341): ein Fenster mit einem Pfosten und zwei Drehflügeln, ein \
         Pfosten außerhalb des Rahmens und zwei sich überlappende (blockiert), ohne Pfosten, die \
         Teilung aus und ein Pfosten daran (ungültig), Rückgängig.",
        &[
            call("createWall", json!([wall([0.0, 0.0], [6.0, 0.0])])),
            call(
                "createWindow",
                json!([window_with(
                    "wall-001",
                    1.5,
                    json!([
                        { "key": "division", "value": true },
                        bars("division.mullions", &[[0.49, 0.08]]),
                        division_fields(&[["turn", "left"], ["turn", "right"]])
                    ])
                )]),
            ),
            change_window(
                "window-001",
                json!([bars("division.mullions", &[[0.9, 0.08]])]),
            ),
            change_window(
                "window-001",
                json!([bars("division.mullions", &[[0.3, 0.1], [0.32, 0.1]])]),
            ),
            change_window("window-001", json!([bars("division.mullions", &[])])),
            change_window("window-001", json!([{ "key": "division", "value": false }])),
            change_window(
                "window-001",
                json!([bars("division.mullions", &[[0.49, 0.08]])]),
            ),
            call("undo", json!([])),
        ],
    );
}

/// A window in `wall` with its centre `distance` along it, 1.0 m wide, 1.25 m high,
/// `sill` above the floor of the wall, the exterior on the left, with `parameters` in place of
/// these or after them.
fn window_at(
    wall: &str,
    distance: f64,
    sill: f64,
    parameters: serde_json::Value,
) -> serde_json::Value {
    let mut window = window(wall, distance, "center", "left");
    let list = window["parameters"].as_array_mut().unwrap();
    let given = parameters.as_array().unwrap().iter().cloned();
    for setting in std::iter::once(json!({ "key": "sillHeight", "value": sill })).chain(given) {
        match list.iter_mut().find(|other| other["key"] == setting["key"]) {
            Some(other) => *other = setting,
            None => list.push(setting),
        }
    }
    window
}

#[test]
fn bogenfenster() {
    check_parity(
        "bogenfenster",
        "Bogenfenster (#439): ein Stichbogenfenster (Stichhöhe 0,3 m) und ein Rundbogenfenster          0,2 m über dem Boden, dessen Bogen die Schnittebene trifft (schmalere Kerbe im          Grundriss); eine Stichhöhe über der halben Breite, ein Kämpfer über dem Bogenansatz und          eine schräge Laibung (blockiert), Rückgängig.",
        &[
            call("createWall", json!([wall([0.0, 0.0], [6.0, 0.0])])),
            call(
                "createWindow",
                json!([window_at(
                    "wall-001",
                    1.5,
                    0.9,
                    json!([
                        { "key": "shape", "value": "segmentalArch" },
                        { "key": "archRise", "value": 0.3 }
                    ])
                )]),
            ),
            call(
                "createWindow",
                json!([window_at(
                    "wall-001",
                    4.0,
                    0.2,
                    json!([{ "key": "shape", "value": "roundArch" }])
                )]),
            ),
            change_window("window-001", json!([{ "key": "archRise", "value": 0.6 }])),
            change_window(
                "window-002",
                json!([
                    { "key": "division", "value": true },
                    bars("division.transoms", &[[0.9, 0.06]])
                ]),
            ),
            change_window(
                "window-002",
                json!([{ "key": "interiorAngle", "value": 10.0 }]),
            ),
            call("undo", json!([])),
        ],
    );
}

#[test]
fn rundfenster() {
    check_parity(
        "rundfenster",
        "Rundfenster (#439): ein Rundfenster 1,0 × 1,0 m, 0,4 m über dem Boden, das die          Schnittebene unter seiner Mitte trifft (schmalere Kerbe im Grundriss); nicht so breit          wie hoch, mit Teilung und als Stichbogen mit zu kleiner Stichhöhe (blockiert), dann          ein Rechteck, Rückgängig.",
        &[
            call("createWall", json!([wall([0.0, 0.0], [6.0, 0.0])])),
            call(
                "createWindow",
                json!([window_at(
                    "wall-001",
                    2.0,
                    0.4,
                    json!([
                        { "key": "shape", "value": "round" },
                        { "key": "height", "value": 1.0 }
                    ])
                )]),
            ),
            change_window("window-001", json!([{ "key": "height", "value": 1.25 }])),
            change_window("window-001", json!([{ "key": "division", "value": true }])),
            change_window(
                "window-001",
                json!([
                    { "key": "shape", "value": "segmentalArch" },
                    { "key": "archRise", "value": 0.04 }
                ]),
            ),
            change_window(
                "window-001",
                json!([{ "key": "shape", "value": "rectangle" }]),
            ),
            call("undo", json!([])),
        ],
    );
}

#[test]
fn fenster_oberlicht() {
    check_parity(
        "fenster-oberlicht",
        "Oberlicht (#341): ein Fenster mit einem Kämpfer, unten ein Drehkippflügel, oben ein \
         Kippflügel, ein Kämpfer ohne Breite (blockiert), Rückgängig.",
        &[
            call("createWall", json!([wall([0.0, 0.0], [6.0, 0.0])])),
            call(
                "createWindow",
                json!([window_with(
                    "wall-001",
                    1.5,
                    json!([
                        { "key": "division", "value": true },
                        bars("division.transoms", &[[0.9, 0.06]])
                    ])
                )]),
            ),
            change_window(
                "window-001",
                json!([division_fields(&[["tiltTurn", "left"], ["tilt", ""]])]),
            ),
            change_window(
                "window-001",
                json!([bars("division.transoms", &[[0.9, 0.0]])]),
            ),
            call("undo", json!([])),
        ],
    );
}

#[test]
fn fensterband() {
    check_parity(
        "fensterband",
        "Fensterband (#341): ein Fenster 4,20 m breit mit fünf Pfosten und sechs Feldern, die \
         Felder geändert, sieben Felder für sechs Plätze (blockiert), Rückgängig.",
        &[
            call("createWall", json!([wall([0.0, 0.0], [6.0, 0.0])])),
            call(
                "createWindow",
                json!([window_with(
                    "wall-001",
                    3.0,
                    json!([
                        { "key": "width", "value": 4.2 },
                        { "key": "division", "value": true },
                        bars(
                            "division.mullions",
                            &[[0.7, 0.06], [1.4, 0.06], [2.1, 0.06], [2.8, 0.06], [3.5, 0.06]]
                        )
                    ])
                )]),
            ),
            change_window(
                "window-001",
                json!([division_fields(&[
                    ["turn", "left"],
                    ["fixed", ""],
                    ["fixed", ""],
                    ["fixed", ""],
                    ["fixed", ""],
                    ["turn", "right"]
                ])]),
            ),
            change_window("window-001", json!([division_fields(&[["fixed", ""]; 7])])),
            call("undo", json!([])),
        ],
    );
}

#[test]
fn laibung_schraeg_und_anschlag() {
    check_parity(
        "laibung-schraeg-und-anschlag",
        "Laibung eines Fensters (#343): außen und innen schräg mit Anschlag (der Grundriss der \
         Wand zeigt Trapez und Stufe), Sturz und Brüstung schräg, dann ein Winkel über der \
         Grenze und ein Anschlag so dick wie die Wand (blockiert), Außenseite rechts, \
         Rückgängig.",
        &[
            call("createWall", json!([wall([0.0, 0.0], [4.0, 0.0])])),
            call(
                "createWindow",
                json!([window("wall-001", 2.0, "center", "left")]),
            ),
            call(
                "changeObjectParameters",
                json!([
                    ["window-001"],
                    [
                        { "key": "exteriorAngle", "value": 45.0 },
                        { "key": "interiorAngle", "value": 30.0 },
                        { "key": "rebateDepth", "value": 0.02 }
                    ]
                ]),
            ),
            call(
                "changeObjectParameters",
                json!([
                    ["window-001"],
                    [
                        { "key": "headAngle", "value": 15.0 },
                        { "key": "sillAngle", "value": 10.0 }
                    ]
                ]),
            ),
            call(
                "changeObjectParameters",
                json!([
                    ["window-001"],
                    [
                        { "key": "interiorAngle", "value": 75.0 },
                        { "key": "rebateDepth", "value": 0.24 }
                    ]
                ]),
            ),
            call(
                "changeObjectParameters",
                json!([["window-001"], [{ "key": "exteriorSide", "value": "right" }]]),
            ),
            call("undo", json!([])),
        ],
    );
}

#[test]
fn laibung_umschlag() {
    check_parity(
        "laibung-umschlag",
        "Umschlag einer Wandschicht (#343): die eine Schicht der Wand umgeschlagen (sie enthält \
         die Mitte der Wand, nichts ändert sich am Grundriss), eine Schicht, die die Wand nicht \
         hat (blockiert), dann ohne Umschlag.",
        &[
            call("createWall", json!([wall([0.0, 0.0], [4.0, 0.0])])),
            call(
                "createWindow",
                json!([window("wall-001", 2.0, "center", "left")]),
            ),
            call(
                "changeObjectParameters",
                json!([["window-001"], [{ "key": "wrapLayer", "value": 1 }]]),
            ),
            call(
                "changeObjectParameters",
                json!([["window-001"], [{ "key": "wrapLayer", "value": 2 }]]),
            ),
            call(
                "changeObjectParameters",
                json!([["window-001"], [{ "key": "wrapLayer", "value": null }]]),
            ),
        ],
    );
}

#[test]
fn attribute_aendern() {
    check_parity(
        "attribute-aendern",
        "„Attribute ändern“: ein neuer Layer, der Layer der Wände gesperrt (eigener Undo Step), \
         dann eine Wand auf ihm (Meldung der Prüfung), der neue Layer umbenannt und mit einem \
         ungültigen Wert (Meldung der Prüfung), zuletzt ein Layer ohne „Sichtbar“ (Meldung der \
         Prüfung).",
        &[
            call(
                "changeCadAttributes",
                json!([[{
                    "action": "create",
                    "kind": "layer",
                    "settings": [
                        { "key": "name", "value": "Tragwerk" },
                        { "key": "visible", "value": true },
                    ],
                }]]),
            ),
            call(
                "changeCadAttributes",
                json!([
                    [{
                        "action": "change",
                        "id": "layer-001",
                        "settings": [{ "key": "locked", "value": true }],
                    }],
                    "Layer sperren",
                ]),
            ),
            call("createWall", json!([wall([0.0, 0.0], [4.0, 0.0])])),
            call(
                "changeCadAttributes",
                json!([[{
                    "action": "change",
                    "id": "layer-002",
                    "settings": [{ "key": "name", "value": "Tragende Wände" }],
                }]]),
            ),
            call(
                "changeCadAttributes",
                json!([[{
                    "action": "change",
                    "id": "layer-002",
                    "settings": [{ "key": "visible", "value": "ja" }],
                }]]),
            ),
            call(
                "changeCadAttributes",
                json!([[{
                    "action": "create",
                    "kind": "layer",
                    "settings": [{ "key": "name", "value": "Möbel" }],
                }]]),
            ),
        ],
    );
}

#[test]
fn einstellungen_aendern() {
    check_parity(
        "einstellungen-aendern",
        "„Einstellungen ändern“ mit der Beschreibung (#283): eine Beschreibung, eine mit mehr \
         als 500 Zeichen (Meldung der Prüfung), eine Zahl (Fehler), dann die Dicke mit leerer \
         Beschreibung, Rückgängig und Wiederholen.",
        &[
            call("createWall", json!([wall([0.0, 0.0], [4.0, 0.0])])),
            call(
                "changeObjectParameters",
                json!([
                    ["wall-001"],
                    [{ "key": "description", "value": "Aussenwand Süd, tragend" }]
                ]),
            ),
            call(
                "changeObjectParameters",
                json!([
                    ["wall-001"],
                    [{ "key": "description", "value": "ä".repeat(501) }]
                ]),
            ),
            call(
                "changeObjectParameters",
                json!([["wall-001"], [{ "key": "description", "value": 42 }]]),
            ),
            call(
                "changeObjectParameters",
                json!([
                    ["wall-001"],
                    [
                        { "key": "thickness", "value": 0.3 },
                        { "key": "description", "value": "" }
                    ]
                ]),
            ),
            call("undo", json!([])),
            call("redo", json!([])),
        ],
    );
}

#[test]
fn einstellungen_aendern_oberes_geschoss() {
    let mut raised = wall([0.0, 0.0], [4.0, 0.0]);
    raised["parameters"]
        .as_array_mut()
        .unwrap()
        .push(json!({ "key": "baseOffset", "value": 0.5 }));
    check_parity(
        "einstellungen-aendern-oberes-geschoss",
        "„Einstellungen ändern“ mit dem oberen Geschoss (#323): eine Wand mit Versatz 0,5 m, \
         ein Obergeschoss (vor der Wand), dann das obere Geschoss setzen (Versatz und Versatz oben gehen auf \
         0), dasselbe Geschoss noch einmal mit einem Versatz oben, Rückgängig und Wiederholen.",
        &[
            call(
                "changeStoreys",
                json!([[
                    { "id": "storey-ground", "name": "Erdgeschoss", "elevation": 0.0, "height": 3.0 },
                    { "id": null, "name": "Obergeschoss", "elevation": 3.0, "height": 3.0 }
                ]]),
            ),
            call("createWall", json!([raised])),
            call(
                "changeObjectParameters",
                json!([["wall-001"], [{ "key": "topStorey", "value": "storey-001" }]]),
            ),
            call(
                "changeObjectParameters",
                json!([
                    ["wall-001"],
                    [
                        { "key": "topStorey", "value": "storey-001" },
                        { "key": "topOffset", "value": -0.2 }
                    ]
                ]),
            ),
            call("undo", json!([])),
            call("redo", json!([])),
        ],
    );
}

#[test]
fn einstellungen_aendern_umbau_status() {
    let mut demolished = wall([0.0, 0.0], [4.0, 0.0]);
    demolished["parameters"]
        .as_array_mut()
        .unwrap()
        .push(json!({ "key": "renovationStatus", "value": "demolish" }));
    check_parity(
        "einstellungen-aendern-umbau-status",
        "„Einstellungen ändern“ mit dem Umbau-Status (#319): eine Wand mit Abbruch angelegt, \
         dann Bestand für zwei Wände, ein Wert ausserhalb der drei (Fehler), eine leere Angabe \
         (Fehler), Neu (das Feld entfällt), Rückgängig und Wiederholen.",
        &[
            call("createWall", json!([demolished])),
            call("createWall", json!([wall([0.0, 1.0], [4.0, 1.0])])),
            call(
                "changeObjectParameters",
                json!([
                    ["wall-001", "wall-002"],
                    [{ "key": "renovationStatus", "value": "existing" }]
                ]),
            ),
            call(
                "changeObjectParameters",
                json!([["wall-001"], [{ "key": "renovationStatus", "value": "ruin" }]]),
            ),
            call(
                "changeObjectParameters",
                json!([["wall-001"], [{ "key": "renovationStatus", "value": null }]]),
            ),
            call(
                "changeObjectParameters",
                json!([["wall-001"], [{ "key": "renovationStatus", "value": "new" }]]),
            ),
            call("undo", json!([])),
            call("redo", json!([])),
        ],
    );
}

/// A slab of the slab tool on the ground Storey through `points`, 0.25 m thick, as the UI
/// sends it.
fn slab(points: &[[f64; 2]]) -> serde_json::Value {
    let points: Vec<([f64; 2], f64)> = points.iter().map(|&point| (point, 0.0)).collect();
    slab_with_bulges(&points)
}

/// The slab „Decke anlegen“ sends for the outline `points`, each `(point, bulge of the piece
/// to the next one)`, 0.25 m thick on Layer `layer-001` (#304).
fn slab_with_bulges(points: &[([f64; 2], f64)]) -> serde_json::Value {
    let outline: Vec<serde_json::Value> = points
        .iter()
        .map(|(point, bulge)| json!({ "point": point, "bulge": bulge }))
        .collect();
    json!({
        "baseStorey": "storey-ground",
        "outline": outline,
        "parameters": [
            { "key": "structure", "value": "thickness" },
            { "key": "thickness", "value": 0.25 },
            { "key": "layerRef", "value": "layer-001" },
        ],
    })
}

#[test]
fn decke_anlegen() {
    check_parity(
        "decke-anlegen",
        "„Decke anlegen“ (#303): ein Polygon (L), ein Rechteck und ein gedrehtes Rechteck, dann ein Umriss, der sich selbst schneidet (Meldung der Prüfung), Rückgängig und Wiederholen.",
        &[
            call(
                "createSlab",
                json!([slab(&[
                    [0.0, 0.0],
                    [4.0, 0.0],
                    [4.0, 2.0],
                    [2.0, 2.0],
                    [2.0, 3.0],
                    [0.0, 3.0]
                ])]),
            ),
            call(
                "createSlab",
                json!([slab(&[[6.0, 0.0], [9.0, 0.0], [9.0, 2.0], [6.0, 2.0]])]),
            ),
            call(
                "createSlab",
                json!([slab(&[[12.0, 0.0], [15.0, 3.0], [13.0, 5.0], [10.0, 2.0]])]),
            ),
            call(
                "createSlab",
                json!([slab(&[[0.0, 6.0], [4.0, 9.0], [4.0, 6.0], [0.0, 9.0]])]),
            ),
            call("undo", json!([])),
            call("redo", json!([])),
        ],
    );
}

#[test]
fn decke_mit_boegen_anlegen() {
    check_parity(
        "decke-mit-boegen-anlegen",
        "„Decke anlegen“ mit Bögen (#304): ein Rechteck mit einem runden Erker (Bulge 1), ein Kreis aus zwei Punkten mit Bulge 1, ein Stadion aus Geraden und tangentialen Halbkreisen, dann ein Bogen, der eine Seite schneidet (Meldung der Prüfung), Rückgängig und Wiederholen.",
        &[
            call(
                "createSlab",
                json!([slab_with_bulges(&[
                    ([0.0, 0.0], 0.0),
                    ([4.0, 0.0], 1.0),
                    ([4.0, 3.0], 0.0),
                    ([0.0, 3.0], 0.0)
                ])]),
            ),
            call(
                "createSlab",
                json!([slab_with_bulges(&[([8.0, 1.0], 1.0), ([10.5, 1.0], 1.0)])]),
            ),
            call(
                "createSlab",
                json!([slab_with_bulges(&[
                    ([13.0, 0.0], 0.0),
                    ([17.0, 0.0], 1.0),
                    ([17.0, 2.0], 0.0),
                    ([13.0, 2.0], 1.0)
                ])]),
            ),
            call(
                "createSlab",
                json!([slab_with_bulges(&[
                    ([0.0, 6.0], -0.6),
                    ([4.0, 6.0], 0.0),
                    ([4.0, 7.0], 0.0),
                    ([0.0, 7.0], 0.0)
                ])]),
            ),
            call("undo", json!([])),
            call("redo", json!([])),
        ],
    );
}

/// The cut-out „Aussparung anlegen“ sends for slab `slab_id` through `points`, straight.
fn cutout(slab_id: &str, points: &[[f64; 2]]) -> serde_json::Value {
    let ring: Vec<serde_json::Value> = points
        .iter()
        .map(|point| json!({ "point": point, "bulge": 0.0 }))
        .collect();
    json!({ "slabId": slab_id, "ring": ring })
}

#[test]
fn aussparung_anlegen() {
    check_parity(
        "aussparung-anlegen",
        "„Aussparung anlegen“ (#307) in einer Decke von 6 × 4 m: innen, dann eine, die sie \
         überlappt (verschmilzt), eine, die den Rand berührt (Einbuchtung), eine außerhalb und \
         eine über den Rand (Fehler), Rückgängig und Wiederholen.",
        &[
            call(
                "createSlab",
                json!([slab(&[[0.0, 0.0], [6.0, 0.0], [6.0, 4.0], [0.0, 4.0]])]),
            ),
            call(
                "createSlabCutout",
                json!([cutout(
                    "slab-001",
                    &[[1.0, 1.0], [2.0, 1.0], [2.0, 2.0], [1.0, 2.0]]
                )]),
            ),
            call(
                "createSlabCutout",
                json!([cutout(
                    "slab-001",
                    &[[1.5, 1.5], [3.0, 1.5], [3.0, 3.0], [1.5, 3.0]]
                )]),
            ),
            call(
                "createSlabCutout",
                json!([cutout(
                    "slab-001",
                    &[[4.0, 1.0], [6.0, 1.0], [6.0, 3.0], [4.0, 3.0]]
                )]),
            ),
            call(
                "createSlabCutout",
                json!([cutout(
                    "slab-001",
                    &[[7.0, 1.0], [8.0, 1.0], [8.0, 2.0], [7.0, 2.0]]
                )]),
            ),
            call(
                "createSlabCutout",
                json!([cutout(
                    "slab-001",
                    &[[2.0, 3.5], [3.0, 3.5], [3.0, 5.0], [2.0, 5.0]]
                )]),
            ),
            call("undo", json!([])),
            call("redo", json!([])),
        ],
    );
}

/// The circle „Aussparung anlegen“ sends for slab `slab_id` round `centre` with `radius`, as
/// the method „Kreis“ draws it: two points with bulge 1 (#308).
fn circle_cutout(slab_id: &str, centre: [f64; 2], radius: f64) -> serde_json::Value {
    json!({
        "slabId": slab_id,
        "ring": [
            { "point": [centre[0] - radius, centre[1]], "bulge": 1.0 },
            { "point": [centre[0] + radius, centre[1]], "bulge": 1.0 },
        ],
    })
}

/// „Umriss bearbeiten“ of slab-001 on `ring` (`null` the outline, else the cut-out at that
/// index) with `operation`, as the Pet Palette sends it.
fn outline_edit(ring: Option<u32>, operation: serde_json::Value) -> serde_json::Value {
    let ring = match ring {
        None => json!({ "kind": "outline" }),
        Some(index) => json!({ "kind": "cutout", "index": index }),
    };
    json!({ "slabId": "slab-001", "ring": ring, "operation": operation })
}

#[test]
fn punkt_einfuegen() {
    check_parity(
        "punkt-einfuegen",
        "„Punkt einfügen“ (#309) in einer Decke von 6 × 4 m mit einer Aussparung: in eine Kante \
         des Umrisses, in eine Kante der Aussparung, in eine Kante, die es nicht gibt (Fehler), \
         Rückgängig und Wiederholen.",
        &[
            call(
                "createSlab",
                json!([slab(&[[0.0, 0.0], [6.0, 0.0], [6.0, 4.0], [0.0, 4.0]])]),
            ),
            call(
                "createSlabCutout",
                json!([cutout(
                    "slab-001",
                    &[[1.0, 1.0], [2.0, 1.0], [2.0, 2.0], [1.0, 2.0]]
                )]),
            ),
            call(
                "editSlabOutline",
                json!([outline_edit(
                    None,
                    json!({ "kind": "insertPoint", "edge": 1, "point": [7.0, 2.0] })
                )]),
            ),
            call(
                "editSlabOutline",
                json!([outline_edit(
                    Some(0),
                    json!({ "kind": "insertPoint", "edge": 0, "point": [1.5, 0.5] })
                )]),
            ),
            call(
                "editSlabOutline",
                json!([outline_edit(
                    None,
                    json!({ "kind": "insertPoint", "edge": 9, "point": [1.0, 1.0] })
                )]),
            ),
            call("undo", json!([])),
            call("redo", json!([])),
        ],
    );
}

#[test]
fn punkt_verschieben() {
    check_parity(
        "punkt-verschieben",
        "„Punkt verschieben“ (#309) in einer Decke von 6 × 4 m mit zwei Aussparungen: ein Punkt \
         einer Aussparung über den Rand (Einbuchtung), ein Punkt der anderen Aussparung, ein \
         Punkt des Umrisses, einer, der den Umriss sich schneiden ließe (Fehler), Rückgängig und \
         Wiederholen.",
        &[
            call(
                "createSlab",
                json!([slab(&[[0.0, 0.0], [6.0, 0.0], [6.0, 4.0], [0.0, 4.0]])]),
            ),
            call(
                "createSlabCutout",
                json!([cutout(
                    "slab-001",
                    &[[4.0, 1.0], [5.0, 1.0], [5.0, 3.0], [4.0, 3.0]]
                )]),
            ),
            call(
                "createSlabCutout",
                json!([cutout(
                    "slab-001",
                    &[[1.0, 1.0], [2.0, 1.0], [2.0, 2.0], [1.0, 2.0]]
                )]),
            ),
            call(
                "editSlabOutline",
                json!([outline_edit(
                    Some(0),
                    json!({ "kind": "movePoint", "index": 1, "to": [7.0, 1.0] })
                )]),
            ),
            call(
                "editSlabOutline",
                json!([outline_edit(
                    Some(0),
                    json!({ "kind": "movePoint", "index": 2, "to": [2.5, 2.5] })
                )]),
            ),
            call(
                "editSlabOutline",
                json!([outline_edit(
                    None,
                    json!({ "kind": "movePoint", "index": 0, "to": [-1.0, -1.0] })
                )]),
            ),
            call(
                "editSlabOutline",
                json!([outline_edit(
                    None,
                    json!({ "kind": "movePoint", "index": 2, "to": [3.0, -2.0] })
                )]),
            ),
            call("undo", json!([])),
            call("redo", json!([])),
        ],
    );
}

#[test]
fn punkt_loeschen() {
    check_parity(
        "punkt-loeschen",
        "„Punkt löschen“ (#309) in einer Decke mit fünf Punkten und einer Aussparung: ein Punkt \
         des Umrisses, ein Punkt der Aussparung, einer der letzten drei (Fehler), Rückgängig und \
         Wiederholen.",
        &[
            call(
                "createSlab",
                json!([slab(&[
                    [0.0, 0.0],
                    [6.0, 0.0],
                    [7.0, 2.0],
                    [6.0, 4.0],
                    [0.0, 4.0]
                ])]),
            ),
            call(
                "createSlabCutout",
                json!([cutout(
                    "slab-001",
                    &[[1.0, 1.0], [2.0, 1.0], [2.0, 2.0], [1.0, 2.0]]
                )]),
            ),
            call(
                "editSlabOutline",
                json!([outline_edit(
                    None,
                    json!({ "kind": "deletePoint", "index": 2 })
                )]),
            ),
            call(
                "editSlabOutline",
                json!([outline_edit(
                    Some(0),
                    json!({ "kind": "deletePoint", "index": 0 })
                )]),
            ),
            call(
                "editSlabOutline",
                json!([outline_edit(
                    Some(0),
                    json!({ "kind": "deletePoint", "index": 0 })
                )]),
            ),
            call("undo", json!([])),
            call("redo", json!([])),
        ],
    );
}

/// A slab of 6 × 4 m whose edge from (6, 0) to (6, 4) is an arc of radius 2.5 round (4.5, 2).
fn slab_with_an_oriel() -> serde_json::Value {
    slab_with_bulges(&[
        ([0.0, 0.0], 0.0),
        ([6.0, 0.0], 0.5),
        ([6.0, 4.0], 0.0),
        ([0.0, 4.0], 0.0),
    ])
}

#[test]
fn decke_kante_versetzen() {
    check_parity(
        "decke-kante-versetzen",
        "„Kante versetzen“ (#311) in einer Decke mit einem Bogen und einer Aussparung: eine gerade \
         Kante des Umrisses nach außen (der Bogen folgt), den Bogen nach außen, eine Kante der \
         Aussparung, den Bogen so weit nach innen, dass er verschwände (Fehler), eine Kante, die \
         es nicht gibt (Fehler), Rückgängig und Wiederholen.",
        &[
            call("createSlab", json!([slab_with_an_oriel()])),
            call(
                "createSlabCutout",
                json!([cutout(
                    "slab-001",
                    &[[1.0, 1.0], [2.0, 1.0], [2.0, 2.0], [1.0, 2.0]]
                )]),
            ),
            call(
                "editSlabOutline",
                json!([outline_edit(
                    None,
                    json!({ "kind": "offsetEdge", "edge": 0, "distance": 0.25 })
                )]),
            ),
            call(
                "editSlabOutline",
                json!([outline_edit(
                    None,
                    json!({ "kind": "offsetEdge", "edge": 1, "distance": 1.0 })
                )]),
            ),
            call(
                "editSlabOutline",
                json!([outline_edit(
                    Some(0),
                    json!({ "kind": "offsetEdge", "edge": 2, "distance": 0.5 })
                )]),
            ),
            call(
                "editSlabOutline",
                json!([outline_edit(
                    None,
                    json!({ "kind": "offsetEdge", "edge": 1, "distance": -4.0 })
                )]),
            ),
            call(
                "editSlabOutline",
                json!([outline_edit(
                    None,
                    json!({ "kind": "offsetEdge", "edge": 9, "distance": 1.0 })
                )]),
            ),
            call("undo", json!([])),
            call("redo", json!([])),
        ],
    );
}

#[test]
fn decke_alle_kanten_versetzen() {
    check_parity(
        "decke-alle-kanten-versetzen",
        "„Alle Kanten versetzen“ (#311) in einer Decke mit einem Bogen und einer kreisrunden \
         Aussparung: den Umriss nach außen, die Aussparung nach innen, den Umriss nach innen, bis \
         sein Bogen verschwände (Fehler), so weit nach innen, dass er sich selbst schnitte \
         (Fehler), Rückgängig und Wiederholen.",
        &[
            call("createSlab", json!([slab_with_an_oriel()])),
            call(
                "createSlabCutout",
                json!([circle_cutout("slab-001", [2.0, 2.0], 0.5)]),
            ),
            call(
                "editSlabOutline",
                json!([outline_edit(
                    None,
                    json!({ "kind": "offsetAll", "distance": 0.5 })
                )]),
            ),
            call(
                "editSlabOutline",
                json!([outline_edit(
                    Some(0),
                    json!({ "kind": "offsetAll", "distance": -0.1 })
                )]),
            ),
            call(
                "editSlabOutline",
                json!([outline_edit(
                    None,
                    json!({ "kind": "offsetAll", "distance": -3.0 })
                )]),
            ),
            call(
                "editSlabOutline",
                json!([outline_edit(
                    None,
                    json!({ "kind": "offsetAll", "distance": -2.75 })
                )]),
            ),
            call("undo", json!([])),
            call("redo", json!([])),
        ],
    );
}

#[test]
fn decke_kante_kruemmen() {
    check_parity(
        "decke-kante-kruemmen",
        "„Kante krümmen“ (#311) in einer Decke von 6 × 4 m mit einer Aussparung: eine Kante des \
         Umrisses durch einen Punkt außen, eine Kante der Aussparung, die Kante des Umrisses \
         wieder gerade, ein Punkt auf ihrer Linie jenseits ihrer Enden (Fehler), Rückgängig und \
         Wiederholen.",
        &[
            call(
                "createSlab",
                json!([slab(&[[0.0, 0.0], [6.0, 0.0], [6.0, 4.0], [0.0, 4.0]])]),
            ),
            call(
                "createSlabCutout",
                json!([cutout(
                    "slab-001",
                    &[[1.0, 1.0], [2.0, 1.0], [2.0, 2.0], [1.0, 2.0]]
                )]),
            ),
            call(
                "editSlabOutline",
                json!([outline_edit(
                    None,
                    json!({ "kind": "curveEdge", "edge": 1, "through": [7.0, 2.0] })
                )]),
            ),
            call(
                "editSlabOutline",
                json!([outline_edit(
                    Some(0),
                    json!({ "kind": "curveEdge", "edge": 0, "through": [1.5, 0.8] })
                )]),
            ),
            call(
                "editSlabOutline",
                json!([outline_edit(
                    None,
                    json!({ "kind": "curveEdge", "edge": 1, "through": [6.0, 3.0] })
                )]),
            ),
            call(
                "editSlabOutline",
                json!([outline_edit(
                    None,
                    json!({ "kind": "curveEdge", "edge": 1, "through": [6.0, 5.0] })
                )]),
            ),
            call("undo", json!([])),
            call("redo", json!([])),
        ],
    );
}

#[test]
fn kantenwinkel_setzen() {
    check_parity(
        "kantenwinkel-setzen",
        "„Kantenwinkel setzen“ (#313) in einer Decke von 6 × 4 m mit einer Aussparung: 30° an \
         einer Kante des Umrisses, -15° an einer Kante der Aussparung, ein Punkt in die geneigte \
         Kante (beide Teile behalten den Winkel), ihr unterer Teil versetzt (das Verbindungsstück \
         bleibt senkrecht), 85° (Fehler), 0° (wieder senkrecht), Rückgängig und Wiederholen.",
        &[
            call(
                "createSlab",
                json!([slab(&[[0.0, 0.0], [6.0, 0.0], [6.0, 4.0], [0.0, 4.0]])]),
            ),
            call(
                "createSlabCutout",
                json!([cutout(
                    "slab-001",
                    &[[1.0, 1.0], [2.0, 1.0], [2.0, 2.0], [1.0, 2.0]]
                )]),
            ),
            call(
                "editSlabOutline",
                json!([outline_edit(
                    None,
                    json!({ "kind": "setEdgeAngle", "edge": 1, "angle": 30.0 })
                )]),
            ),
            call(
                "editSlabOutline",
                json!([outline_edit(
                    Some(0),
                    json!({ "kind": "setEdgeAngle", "edge": 0, "angle": -15.0 })
                )]),
            ),
            call(
                "editSlabOutline",
                json!([outline_edit(
                    None,
                    json!({ "kind": "insertPoint", "edge": 1, "point": [6.0, 2.0] })
                )]),
            ),
            call(
                "editSlabOutline",
                json!([outline_edit(
                    None,
                    json!({ "kind": "offsetEdge", "edge": 1, "distance": 0.5 })
                )]),
            ),
            call(
                "editSlabOutline",
                json!([outline_edit(
                    None,
                    json!({ "kind": "setEdgeAngle", "edge": 3, "angle": 85.0 })
                )]),
            ),
            call(
                "editSlabOutline",
                json!([outline_edit(
                    None,
                    json!({ "kind": "setEdgeAngle", "edge": 3, "angle": 0.0 })
                )]),
            ),
            call("undo", json!([])),
            call("redo", json!([])),
        ],
    );
}

#[test]
fn kantenwinkel_setzen_im_dialog() {
    check_parity(
        "kantenwinkel-setzen-im-dialog",
        "„Kantenwinkel setzen“ (#322) aus dem Einstellungsdialog in einer Decke von 6 × 4 m mit          einer Aussparung: 30° und -20° an Kanten des Umrisses und 15° an einer Kante der          Aussparung in einer Änderung, dann die 30° ohne Winkel (wieder senkrecht) und ein Winkel          von 85° dazu (Fehler, nichts ändert sich), Rückgängig und Wiederholen.",
        &[
            call(
                "createSlab",
                json!([slab(&[[0.0, 0.0], [6.0, 0.0], [6.0, 4.0], [0.0, 4.0]])]),
            ),
            call(
                "createSlabCutout",
                json!([cutout(
                    "slab-001",
                    &[[1.0, 1.0], [2.0, 1.0], [2.0, 2.0], [1.0, 2.0]]
                )]),
            ),
            call(
                "editSlabOutline",
                json!([outline_edit(
                    None,
                    json!({ "kind": "setEdgeAngles", "angles": [
                        { "ring": { "kind": "outline" }, "edge": 1, "angle": 30.0 },
                        { "ring": { "kind": "outline" }, "edge": 3, "angle": -20.0 },
                        { "ring": { "kind": "cutout", "index": 0 }, "edge": 2, "angle": 15.0 }
                    ] })
                )]),
            ),
            call(
                "editSlabOutline",
                json!([outline_edit(
                    None,
                    json!({ "kind": "setEdgeAngles", "angles": [
                        { "ring": { "kind": "outline" }, "edge": 1, "angle": null }
                    ] })
                )]),
            ),
            call(
                "editSlabOutline",
                json!([outline_edit(
                    None,
                    json!({ "kind": "setEdgeAngles", "angles": [
                        { "ring": { "kind": "outline" }, "edge": 0, "angle": 10.0 },
                        { "ring": { "kind": "outline" }, "edge": 2, "angle": 85.0 }
                    ] })
                )]),
            ),
            call("undo", json!([])),
            call("redo", json!([])),
        ],
    );
}

#[test]
fn aussparung_mit_boegen() {
    check_parity(
        "aussparung-mit-boegen",
        "„Aussparung anlegen“ mit Bögen (#308) in einer Decke von 6 × 4 m mit einem halbrunden \
         Erker (Radius 1): ein Kreis innen, ein zweiter, der ihn überlappt (verschmilzt), ein \
         Rechteck im Erker, dann ein Kreis auf dem Bogen des Erkers, der das Rechteck \
         aufnimmt und zur Einbuchtung wird, und ein Kreis über den Rand (Fehler), Rückgängig \
         und Wiederholen.",
        &[
            call(
                "createSlab",
                json!([slab_with_bulges(&[
                    ([0.0, 0.0], 0.0),
                    ([6.0, 0.0], 0.0),
                    ([6.0, 1.0], 1.0),
                    ([6.0, 3.0], 0.0),
                    ([6.0, 4.0], 0.0),
                    ([0.0, 4.0], 0.0)
                ])]),
            ),
            call(
                "createSlabCutout",
                json!([circle_cutout("slab-001", [2.0, 2.0], 0.5)]),
            ),
            call(
                "createSlabCutout",
                json!([circle_cutout("slab-001", [2.5, 2.0], 0.5)]),
            ),
            call(
                "createSlabCutout",
                json!([cutout(
                    "slab-001",
                    &[[6.2, 1.8], [6.6, 1.8], [6.6, 2.2], [6.2, 2.2]]
                )]),
            ),
            call(
                "createSlabCutout",
                json!([circle_cutout("slab-001", [6.0, 2.0], 1.0)]),
            ),
            call(
                "createSlabCutout",
                json!([circle_cutout("slab-001", [0.2, 2.0], 0.5)]),
            ),
            call("undo", json!([])),
            call("redo", json!([])),
        ],
    );
}

#[test]
fn decke_verschieben() {
    check_parity(
        "decke-verschieben",
        "„Verschieben“ einer Decke (#306): ihr Umriss geht mit, die Decke daneben bleibt; dann eine fehlende Decke (Fehler).",
        &[
            call(
                "createSlab",
                json!([slab(&[[0.0, 0.0], [4.0, 0.0], [4.0, 2.0], [0.0, 2.0]])]),
            ),
            call(
                "createSlab",
                json!([slab(&[[6.0, 0.0], [9.0, 0.0], [9.0, 2.0], [6.0, 2.0]])]),
            ),
            call("moveObjects", json!([["slab-001"], [1.0, 0.5]])),
            call("moveObjects", json!([["slab-007"], [1.0, 0.5]])),
        ],
    );
}

#[test]
fn decke_drehen() {
    check_parity(
        "decke-drehen",
        "„Drehen“ einer Decke (#306) um 90° um ihren ersten Punkt, dann einer Kopie um 45°.",
        &[
            call(
                "createSlab",
                json!([slab(&[[0.0, 0.0], [4.0, 0.0], [4.0, 2.0], [0.0, 2.0]])]),
            ),
            call(
                "transformObjects",
                json!([{
                    "entityIds": ["slab-001"],
                    "transformation": { "kind": "rotate", "centre": [0.0, 0.0], "angle": 90.0 },
                    "copies": 0,
                }]),
            ),
            call(
                "transformObjects",
                json!([{
                    "entityIds": ["slab-001"],
                    "transformation": { "kind": "rotate", "centre": [1.0, 1.0], "angle": 45.0 },
                    "copies": 1,
                }]),
            ),
        ],
    );
}

#[test]
fn decke_spiegeln() {
    check_parity(
        "decke-spiegeln",
        "„Spiegeln“ einer Decke (#306) an einer senkrechten Achse: die Punkte behalten ihre Reihenfolge; dann eine gespiegelte Kopie.",
        &[
            call(
                "createSlab",
                json!([slab(&[
                    [0.0, 0.0],
                    [4.0, 0.0],
                    [4.0, 2.0],
                    [2.0, 2.0],
                    [2.0, 3.0],
                    [0.0, 3.0]
                ])]),
            ),
            call(
                "transformObjects",
                json!([{
                    "entityIds": ["slab-001"],
                    "transformation": { "kind": "mirror", "axis": [[0.0, 0.0], [0.0, 1.0]] },
                    "copies": 0,
                }]),
            ),
            call(
                "transformObjects",
                json!([{
                    "entityIds": ["slab-001"],
                    "transformation": { "kind": "mirror", "axis": [[5.0, 0.0], [5.0, 1.0]] },
                    "copies": 1,
                }]),
            ),
        ],
    );
}

#[test]
fn einstellungen_aendern_bezugsgeschoss() {
    let rectangle = [[0.0, 0.0], [4.0, 0.0], [4.0, 3.0], [0.0, 3.0]];
    check_parity(
        "einstellungen-aendern-bezugsgeschoss",
        "„Einstellungen ändern“ mit dem Bezugsgeschoss (#324): ein Obergeschoss angelegt, eine \
         Wand und eine Decke angelegt, die Wand auf das Obergeschoss gesetzt (der Versatz bleibt), \
         beide zurück auf das Erdgeschoss, ein Geschoss, das es nicht gibt (Fehler), die Decke \
         auf ihr eigenes Geschoss (keine Änderung), Rückgängig und Wiederholen.",
        &[
            call(
                "changeStoreys",
                json!([[
                    { "id": "storey-ground", "name": "Erdgeschoss", "elevation": 0.0, "height": 3.0 },
                    { "id": null, "name": "Obergeschoss", "elevation": 3.0, "height": 3.0 }
                ]]),
            ),
            call("createWall", json!([wall([0.0, 0.0], [4.0, 0.0])])),
            call("createSlab", json!([slab(&rectangle)])),
            call(
                "changeObjectParameters",
                json!([["wall-001"], [{ "key": "baseStorey", "value": "storey-001" }]]),
            ),
            call(
                "changeObjectParameters",
                json!([
                    ["wall-001", "slab-001"],
                    [{ "key": "baseStorey", "value": "storey-ground" }]
                ]),
            ),
            call(
                "changeObjectParameters",
                json!([["wall-001"], [{ "key": "baseStorey", "value": "storey-attic" }]]),
            ),
            call(
                "changeObjectParameters",
                json!([["slab-001"], [{ "key": "baseStorey", "value": "storey-ground" }]]),
            ),
            call("undo", json!([])),
            call("redo", json!([])),
        ],
    );
}

#[test]
fn geschosse_aendern_mit_fenster() {
    check_parity(
        "geschosse-aendern-mit-fenster",
        "„Geschosse ändern“ mit Fenster und Tür: ein Obergeschoss mit einer Wand, darin ein \
         Fenster und eine Tür; das Erdgeschoss wird höher, das Obergeschoss steigt mit seinen \
         Öffnungen, dann Rückgängig und Wiederholen.",
        &[
            call(
                "changeStoreys",
                json!([[
                    { "id": "storey-ground", "name": "Erdgeschoss", "elevation": 0.0, "height": 3.0 },
                    { "id": null, "name": "Obergeschoss", "elevation": 3.0, "height": 3.0 }
                ]]),
            ),
            call("createWall", json!([wall([0.0, 0.0], [6.0, 0.0])])),
            call(
                "changeObjectParameters",
                json!([["wall-001"], [{ "key": "baseStorey", "value": "storey-001" }]]),
            ),
            call(
                "createWindow",
                json!([window("wall-001", 1.5, "center", "left")]),
            ),
            call(
                "createDoor",
                json!([door("wall-001", 4.0, "left", "right")]),
            ),
            call(
                "changeStoreys",
                json!([[
                    { "id": "storey-ground", "name": "Erdgeschoss", "elevation": 0.0, "height": 3.4 },
                    { "id": "storey-001", "name": "Obergeschoss", "elevation": 3.4, "height": 3.0 }
                ]]),
            ),
            call("undo", json!([])),
            call("redo", json!([])),
        ],
    );
}

#[test]
fn geschosse_und_ihre_views() {
    let ground =
        json!({ "id": "storey-ground", "name": "Erdgeschoss", "elevation": 0.0, "height": 3.0 });
    let upper = |id: serde_json::Value, name: &str| json!({ "id": id, "name": name, "elevation": 3.0, "height": 3.0 });
    check_parity(
        "geschosse-und-ihre-views",
        "Die Grundriss-View je Geschoss (#577): nach einem Model Commit ein Obergeschoss dazu, \
         umbenannt, gelöscht und zurückgeholt, dann gelöscht und neu angelegt (neue Nummer), \
         schließlich auf einem Branch noch ein Dachgeschoss mit Branch IDs.",
        &[
            call("modelCommit", json!(["Neues Projekt", ""])),
            call(
                "changeStoreys",
                json!([[ground, upper(json!(null), "Obergeschoss")]]),
            ),
            call("workingChanges", json!([])),
            call(
                "changeStoreys",
                json!([[ground, upper(json!("storey-001"), "1. OG")]]),
            ),
            call("changeStoreys", json!([[ground]])),
            call("undo", json!([])),
            call("redo", json!([])),
            call(
                "changeStoreys",
                json!([[ground, upper(json!(null), "Obergeschoss")]]),
            ),
            call("modelCommit", json!(["Obergeschoss", ""])),
            call("createBranch", json!(["dach-variante", "dv"])),
            call(
                "changeStoreys",
                json!([[
                    ground,
                    upper(json!("storey-002"), "Obergeschoss"),
                    { "id": null, "name": "Dachgeschoss", "elevation": 6.0, "height": 3.0 }
                ]]),
            ),
        ],
    );
}

/// `component`, a wall or slab as the UI sends it, with `settings` after its parameters.
fn with_settings(
    mut component: serde_json::Value,
    settings: &[serde_json::Value],
) -> serde_json::Value {
    component["parameters"]
        .as_array_mut()
        .expect("the parameters are a list")
        .extend(settings.iter().cloned());
    component
}

#[test]
fn linientyp_der_voreinstellung_fehlt() {
    check_parity(
        "linientyp-der-voreinstellung-fehlt",
        "„Wand anlegen“ und „Decke anlegen“ mit einem Linientyp, den es im Projekt nicht gibt \
         (#471): die Kontur fällt auf den ersten durchgehenden zurück, die Schichtlinien der Wand \
         auf die ihres Aufbaus, jeweils mit Hinweis.",
        &[
            call(
                "createWall",
                json!([with_settings(
                    wall([0.0, 0.0], [4.0, 0.0]),
                    &[
                        json!({ "key": "cutContourLineTypeRef", "value": "line-type-099" }),
                        json!({ "key": "boundaryLineTypeRef", "value": "line-type-098" }),
                    ],
                )]),
            ),
            call(
                "createSlab",
                json!([with_settings(
                    slab(&[[0.0, 0.0], [4.0, 0.0], [4.0, 3.0], [0.0, 3.0]]),
                    &[json!({ "key": "cutContourLineTypeRef", "value": "line-type-099" })],
                )]),
            ),
        ],
    );
}

#[test]
fn attribut_der_voreinstellung_fehlt() {
    let slab_with = |x: f64, parameters: serde_json::Value| {
        let mut slab = slab(&[[x, 0.0], [x + 4.0, 0.0], [x + 4.0, 3.0], [x, 3.0]]);
        slab["parameters"] = parameters;
        slab
    };
    check_parity(
        "attribut-der-voreinstellung-fehlt",
        "„Wand anlegen“ und „Decke anlegen“ mit Verweisen, die es im Projekt nicht gibt (#478): \
         die Seiten der Wand ohne Oberfläche, die Decke auf dem ersten Layer und ohne Baustoff, \
         eine zweite statt mit Aufbau mit der Standarddicke, jeweils mit Hinweis.",
        &[
            call(
                "createWall",
                json!([with_settings(
                    wall([0.0, 5.0], [4.0, 5.0]),
                    &[
                        json!({ "key": "separateSides", "value": true }),
                        json!({ "key": "sideSurfaces.left", "value": "surface-098" }),
                        json!({ "key": "sideSurfaces.right", "value": "surface-099" }),
                    ],
                )]),
            ),
            call(
                "createSlab",
                json!([slab_with(
                    0.0,
                    json!([
                        { "key": "structure", "value": "thickness" },
                        { "key": "thickness", "value": 0.3 },
                        { "key": "materialRef", "value": "material-099" },
                        { "key": "layerRef", "value": "layer-099" }
                    ])
                )]),
            ),
            call(
                "createSlab",
                json!([slab_with(
                    6.0,
                    json!([
                        { "key": "structure", "value": "assembly" },
                        { "key": "thickness", "value": 0.3 },
                        { "key": "assemblyRef", "value": "assembly-099" }
                    ])
                )]),
            ),
        ],
    );
}

#[test]
fn oberes_geschoss_der_voreinstellung() {
    check_parity(
        "oberes-geschoss-der-voreinstellung",
        "„Wand anlegen“ mit einem oberen Geschoss aus den Voreinstellungen (#323): eines, das es \
         im Projekt nicht gibt (die Wand hat keines und ihre eigene Höhe, mit Hinweis, ohne \
         Versatz oben), dann ein Obergeschoss, eine Wand bis zu ihm mit beiden Versätzen, und \
         „Wände anlegen“ mit dem fehlenden (ein Hinweis für beide).",
        &[
            call(
                "createWall",
                json!([with_settings(
                    wall([0.0, 0.0], [4.0, 0.0]),
                    &[
                        json!({ "key": "topStorey", "value": "storey-099" }),
                        json!({ "key": "topOffset", "value": -0.2 }),
                    ],
                )]),
            ),
            call(
                "changeStoreys",
                json!([[
                    { "id": "storey-ground", "name": "Erdgeschoss", "elevation": 0.0, "height": 3.0 },
                    { "id": null, "name": "Obergeschoss", "elevation": 3.0, "height": 3.0 }
                ]]),
            ),
            call(
                "createWall",
                json!([with_settings(
                    wall([0.0, 2.0], [4.0, 2.0]),
                    &[
                        json!({ "key": "baseOffset", "value": 0.1 }),
                        json!({ "key": "topStorey", "value": "storey-001" }),
                        json!({ "key": "topOffset", "value": -0.2 }),
                    ],
                )]),
            ),
            call(
                "createWalls",
                json!([
                    [
                        with_settings(
                            wall([0.0, 4.0], [4.0, 4.0]),
                            &[json!({ "key": "topStorey", "value": "storey-099" })],
                        ),
                        with_settings(
                            wall([4.0, 4.0], [4.0, 7.0]),
                            &[json!({ "key": "topStorey", "value": "storey-099" })],
                        ),
                    ],
                    "open"
                ]),
            ),
        ],
    );
}

/// The layers of an Assembly as the UI sends them, `thicknesses` in metres, the first the core.
fn assembly_layers(thicknesses: &[f64]) -> serde_json::Value {
    thicknesses
        .iter()
        .enumerate()
        .map(|(index, thickness)| {
            json!([
                { "key": "materialRef", "value": "material-001" },
                { "key": "thickness", "value": thickness },
                { "key": "kind", "value": if index == 0 { "core" } else { "finish" } },
            ])
        })
        .collect()
}

#[test]
fn aufbau_des_projekts() {
    let change_layers = |thicknesses: &[f64]| {
        call(
            "changeCadAttributes",
            json!([[{
                "action": "change",
                "id": "assembly-003",
                "settings": [{ "key": "layers", "value": assembly_layers(thicknesses) }],
            }]]),
        )
    };
    let assembly = json!([
        { "key": "structure", "value": "assembly" },
        { "key": "assemblyRef", "value": "assembly-003" },
        { "key": "referenceSide", "value": "layer" },
        { "key": "referenceLayerBoundary", "value": 1 },
    ]);
    let mut assembly_wall = wall([0.0, 0.0], [4.0, 0.0]);
    assembly_wall["parameters"] = assembly.clone();
    assembly_wall = with_settings(assembly_wall, &[json!({ "key": "height", "value": 2.8 })]);
    let mut assembly_slab = slab(&[[0.0, 2.0], [4.0, 2.0], [4.0, 5.0], [0.0, 5.0]]);
    assembly_slab["parameters"] = assembly;
    check_parity(
        "aufbau-des-projekts",
        "Die Dicke eines Aufbaus kommt aus den Attributen des Projekts (#482): ein neuer Aufbau \
         mit drei Schichten, eine Wand und eine Decke mit ihm und mit der Bezugslinie auf seiner \
         ersten Schichtgrenze, eine Wand mit Dicke auf ihn umgestellt, der Aufbau dicker (alle \
         drei folgen), dann mit einer einzigen Schicht (Meldung der Prüfung, die Schichtgrenze \
         gibt es nicht mehr), Rückgängig und Wiederholen.",
        &[
            call(
                "changeCadAttributes",
                json!([[{
                    "action": "create",
                    "kind": "assembly",
                    "settings": [
                        { "key": "name", "value": "Dämmbeton" },
                        { "key": "layers", "value": assembly_layers(&[0.2, 0.16, 0.02]) },
                    ],
                }]]),
            ),
            call("createWall", json!([assembly_wall])),
            call("createSlab", json!([assembly_slab])),
            call("createWall", json!([wall([0.0, 7.0], [4.0, 7.0])])),
            call(
                "changeObjectParameters",
                json!([["wall-002"], [{ "key": "assemblyRef", "value": "assembly-003" }]]),
            ),
            change_layers(&[0.25, 0.2, 0.02]),
            change_layers(&[0.25]),
            call("undo", json!([])),
            call("redo", json!([])),
        ],
    );
}

#[test]
fn einstellungen_aendern_decke() {
    let rectangle = [[0.0, 0.0], [4.0, 0.0], [4.0, 3.0], [0.0, 3.0]];
    check_parity(
        "einstellungen-aendern-decke",
        "„Einstellungen ändern“ an der Decke (#305): zwei Decken angelegt, eine neue Bezugsseite \
         (unten, der Körper bleibt, der Versatz ändert sich), die Funktion beider Decken, eine \
         Schicht ohne Aufbau und ein Abstand ausserhalb der Dicke (Fehler), Rückgängig und \
         Wiederholen, Konturstift und Linientyp der Kontur (#471), ein Linientyp, den es nicht \
         gibt (Fehler), beide wieder leer, eine Oberfläche für alle Seiten (#478), dann „Seiten \
         einzeln“ mit oben und Kanten, eine Oberfläche, die es nicht gibt (Fehler), eine Seite, \
         die die Decke nicht hat (Fehler), zurück zu allen Seiten, eine Seite vor „Seiten einzeln“ \
         aus (Fehler), danach (gilt), und ein Baustoff neben einem Aufbau (Fehler).",
        &[
            call("createSlab", json!([slab(&rectangle)])),
            call(
                "createSlab",
                json!([slab(&[[6.0, 0.0], [9.0, 0.0], [9.0, 2.0], [6.0, 2.0]])]),
            ),
            call(
                "changeObjectParameters",
                json!([["slab-001"], [{ "key": "referenceSide", "value": "bottom" }]]),
            ),
            call(
                "changeObjectParameters",
                json!([
                    ["slab-001", "slab-002"],
                    [{ "key": "function", "value": "flatRoof" }]
                ]),
            ),
            call(
                "changeObjectParameters",
                json!([
                    ["slab-002"],
                    [
                        { "key": "referenceSide", "value": "layer" },
                        { "key": "referenceLayerBoundary", "value": 1 }
                    ]
                ]),
            ),
            call(
                "changeObjectParameters",
                json!([
                    ["slab-002"],
                    [
                        { "key": "referenceSide", "value": "free" },
                        { "key": "referenceOffset", "value": 0.5 }
                    ]
                ]),
            ),
            call(
                "changeObjectParameters",
                json!([["slab-002"], [{ "key": "thickness", "value": 0.4 }]]),
            ),
            call("undo", json!([])),
            call("redo", json!([])),
            call(
                "changeObjectParameters",
                json!([
                    ["slab-001", "slab-002"],
                    [
                        { "key": "cutContourPen", "value": 5 },
                        { "key": "cutContourLineTypeRef", "value": "line-type-002" }
                    ]
                ]),
            ),
            call(
                "changeObjectParameters",
                json!([
                    ["slab-001"],
                    [{ "key": "cutContourLineTypeRef", "value": "line-type-099" }]
                ]),
            ),
            call(
                "changeObjectParameters",
                json!([
                    ["slab-001"],
                    [
                        { "key": "cutContourPen", "value": null },
                        { "key": "cutContourLineTypeRef", "value": null }
                    ]
                ]),
            ),
            call(
                "changeObjectParameters",
                json!([
                    ["slab-001", "slab-002"],
                    [{ "key": "surface", "value": "surface-001" }]
                ]),
            ),
            call(
                "changeObjectParameters",
                json!([
                    ["slab-001"],
                    [
                        { "key": "separateSides", "value": true },
                        { "key": "sideSurfaces.top", "value": "surface-002" },
                        { "key": "sideSurfaces.edge", "value": "surface-001" }
                    ]
                ]),
            ),
            call(
                "changeObjectParameters",
                json!([
                    ["slab-001"],
                    [{ "key": "sideSurfaces.bottom", "value": "surface-099" }]
                ]),
            ),
            call(
                "changeObjectParameters",
                json!([
                    ["slab-001"],
                    [{ "key": "sideSurfaces.left", "value": "surface-001" }]
                ]),
            ),
            call(
                "changeObjectParameters",
                json!([
                    ["slab-001"],
                    [
                        { "key": "surface", "value": "surface-002" },
                        { "key": "separateSides", "value": false }
                    ]
                ]),
            ),
            call(
                "changeObjectParameters",
                json!([
                    ["slab-001"],
                    [
                        { "key": "sideSurfaces.top", "value": "surface-001" },
                        { "key": "separateSides", "value": false }
                    ]
                ]),
            ),
            call(
                "changeObjectParameters",
                json!([
                    ["slab-001"],
                    [
                        { "key": "separateSides", "value": false },
                        { "key": "sideSurfaces.top", "value": "surface-001" }
                    ]
                ]),
            ),
            call(
                "changeObjectParameters",
                json!([
                    ["slab-001"],
                    [
                        { "key": "assemblyRef", "value": "assembly-002" },
                        { "key": "materialRef", "value": "material-001" }
                    ]
                ]),
            ),
        ],
    );
}

/// What the magic wand of the tool *Decke* sends at `point` along `edge`, over the slab
/// `slab_id` or for a new slab 0.25 m thick on Layer `layer-001` (#317).
fn magic_wand(point: [f64; 2], edge: &str, slab_id: Option<&str>) -> serde_json::Value {
    json!({
        "baseStorey": "storey-ground",
        "point": point,
        "edge": edge,
        "slabId": slab_id,
        "parameters": slab(&[])["parameters"],
    })
}

#[test]
fn decke_aus_waenden() {
    check_parity(
        "decke-aus-waenden",
        "„Decke aus Wänden“ (#317, Zauberstab): ein Rechteck aus Wänden von 6 × 4 m, durch eine          Wand mit T-Anschlüssen in zwei Räume geteilt, die rechte Wand zum Halbkreis gekrümmt;          eine Decke an den Innenkanten des linken Raums, eine an den Achsen des rechten, eine an          den Außenkanten, darin eine Aussparung aus dem rechten Raum, dann ein Klick außerhalb          (Fehler), Rückgängig und Wiederholen.",
        &[
            call(
                "createWalls",
                json!([
                    [
                        wall([0.0, 0.0], [6.0, 0.0]),
                        wall([6.0, 0.0], [6.0, 4.0]),
                        wall([6.0, 4.0], [0.0, 4.0]),
                        wall([0.0, 4.0], [0.0, 0.0])
                    ],
                    "closed"
                ]),
            ),
            call(
                "createWall",
                json!([connected(
                    wall([3.0, 0.0], [3.0, 4.0]),
                    json!({
                        "start": [],
                        "end": [],
                        "startOnBody": ["wall-001"],
                        "endOnBody": ["wall-003"],
                    }),
                )]),
            ),
            call(
                "curveWall",
                json!([{ "wallId": "wall-002", "through": [8.0, 2.0] }]),
            ),
            call(
                "createSlabFromWalls",
                json!([magic_wand([1.0, 2.0], "inside", None)]),
            ),
            call(
                "createSlabFromWalls",
                json!([magic_wand([4.5, 2.0], "axis", None)]),
            ),
            call(
                "createSlabFromWalls",
                json!([magic_wand([1.0, 2.0], "outside", None)]),
            ),
            call(
                "createSlabFromWalls",
                json!([magic_wand([4.5, 2.0], "inside", Some("slab-003"))]),
            ),
            call(
                "createSlabFromWalls",
                json!([magic_wand([10.0, 10.0], "inside", None)]),
            ),
            call("undo", json!([])),
            call("redo", json!([])),
        ],
    );
}

/// The polygon `points` as „Polygon addieren/abziehen“ sends it, each `(point, bulge of the
/// piece to the next one)`.
fn polygon_operation(kind: &str, points: &[([f64; 2], f64)]) -> serde_json::Value {
    let ring: Vec<serde_json::Value> = points
        .iter()
        .map(|(point, bulge)| json!({ "point": point, "bulge": bulge }))
        .collect();
    json!({ "kind": kind, "ring": ring })
}

#[test]
fn polygon_addieren() {
    check_parity(
        "polygon-addieren",
        "„Polygon addieren“ (#310) in einer Decke von 6 × 4 m mit einer Aussparung: ein Anbau mit \
         Halbkreis am Rand, ein Polygon über der Aussparung (schließt sie teilweise), ein Polygon \
         an der Aussparung (vergrößert sie), eines abseits (Fehler, die Decke bliebe nicht ein \
         Stück), Rückgängig und Wiederholen.",
        &[
            call(
                "createSlab",
                json!([slab(&[[0.0, 0.0], [6.0, 0.0], [6.0, 4.0], [0.0, 4.0]])]),
            ),
            call(
                "createSlabCutout",
                json!([cutout(
                    "slab-001",
                    &[[1.0, 1.0], [3.0, 1.0], [3.0, 3.0], [1.0, 3.0]]
                )]),
            ),
            call(
                "editSlabOutline",
                json!([outline_edit(
                    None,
                    polygon_operation("addPolygon", &[([6.0, 1.0], 1.0), ([6.0, 3.0], 0.0)])
                )]),
            ),
            call(
                "editSlabOutline",
                json!([outline_edit(
                    None,
                    polygon_operation(
                        "addPolygon",
                        &[
                            ([2.0, 1.5], 0.0),
                            ([4.0, 1.5], 0.0),
                            ([4.0, 2.5], 0.0),
                            ([2.0, 2.5], 0.0)
                        ]
                    )
                )]),
            ),
            call(
                "editSlabOutline",
                json!([outline_edit(
                    Some(0),
                    polygon_operation(
                        "addPolygon",
                        &[
                            ([1.0, 0.5], 0.0),
                            ([1.5, 0.5], 0.0),
                            ([1.5, 1.5], 0.0),
                            ([1.0, 1.5], 0.0)
                        ]
                    )
                )]),
            ),
            call(
                "editSlabOutline",
                json!([outline_edit(
                    None,
                    polygon_operation(
                        "addPolygon",
                        &[([8.0, 0.0], 0.0), ([9.0, 0.0], 0.0), ([9.0, 1.0], 0.0)]
                    )
                )]),
            ),
            call("undo", json!([])),
            call("redo", json!([])),
        ],
    );
}

#[test]
fn polygon_abziehen() {
    check_parity(
        "polygon-abziehen",
        "„Polygon abziehen“ (#310) in einer Decke von 6 × 4 m: ein Rücksprung am Rand, ein Kreis \
         ganz innen (Aussparung), ein Polygon an dieser Aussparung (verkleinert sie), ein \
         Halbkreis am Rand, ein Polygon, das die Decke teilt (Fehler), eines, das sie ganz \
         wegnähme (Fehler), Rückgängig und Wiederholen.",
        &[
            call(
                "createSlab",
                json!([slab(&[[0.0, 0.0], [6.0, 0.0], [6.0, 4.0], [0.0, 4.0]])]),
            ),
            call(
                "editSlabOutline",
                json!([outline_edit(
                    None,
                    polygon_operation(
                        "subtractPolygon",
                        &[
                            ([4.0, -1.0], 0.0),
                            ([7.0, -1.0], 0.0),
                            ([7.0, 1.0], 0.0),
                            ([4.0, 1.0], 0.0)
                        ]
                    )
                )]),
            ),
            call(
                "editSlabOutline",
                json!([outline_edit(
                    None,
                    polygon_operation("subtractPolygon", &[([1.0, 2.0], 1.0), ([3.0, 2.0], 1.0)])
                )]),
            ),
            call(
                "editSlabOutline",
                json!([outline_edit(
                    Some(0),
                    polygon_operation(
                        "subtractPolygon",
                        &[
                            ([2.0, 1.0], 0.0),
                            ([4.0, 1.0], 0.0),
                            ([4.0, 3.0], 0.0),
                            ([2.0, 3.0], 0.0)
                        ]
                    )
                )]),
            ),
            call(
                "editSlabOutline",
                json!([outline_edit(
                    None,
                    polygon_operation("subtractPolygon", &[([2.0, 4.0], 1.0), ([4.0, 4.0], 0.0)])
                )]),
            ),
            call(
                "editSlabOutline",
                json!([outline_edit(
                    None,
                    polygon_operation(
                        "subtractPolygon",
                        &[
                            ([3.5, -1.0], 0.0),
                            ([4.5, -1.0], 0.0),
                            ([4.5, 5.0], 0.0),
                            ([3.5, 5.0], 0.0)
                        ]
                    )
                )]),
            ),
            call(
                "editSlabOutline",
                json!([outline_edit(
                    None,
                    polygon_operation(
                        "subtractPolygon",
                        &[
                            ([-1.0, -1.0], 0.0),
                            ([7.0, -1.0], 0.0),
                            ([7.0, 5.0], 0.0),
                            ([-1.0, 5.0], 0.0)
                        ]
                    )
                )]),
            ),
            call("undo", json!([])),
            call("redo", json!([])),
        ],
    );
}

#[test]
fn kantenwinkel_polygon() {
    check_parity(
        "kantenwinkel-polygon",
        "Kantenwinkel (#313) mit „Polygon addieren/abziehen“ (#310) in einer Decke von 6 × 4 m:          30° an der rechten, -20° an der linken Kante, ein Anbau an der oberen Kante und ein          Rücksprung in der rechten (beide Teile behalten 30°, die Kanten der Polygone bleiben          senkrecht).",
        &[
            call(
                "createSlab",
                json!([slab(&[[0.0, 0.0], [6.0, 0.0], [6.0, 4.0], [0.0, 4.0]])]),
            ),
            call(
                "editSlabOutline",
                json!([outline_edit(
                    None,
                    json!({ "kind": "setEdgeAngle", "edge": 1, "angle": 30.0 })
                )]),
            ),
            call(
                "editSlabOutline",
                json!([outline_edit(
                    None,
                    json!({ "kind": "setEdgeAngle", "edge": 3, "angle": -20.0 })
                )]),
            ),
            call(
                "editSlabOutline",
                json!([outline_edit(
                    None,
                    polygon_operation(
                        "addPolygon",
                        &[
                            ([2.0, 3.0], 0.0),
                            ([4.0, 3.0], 0.0),
                            ([4.0, 5.0], 0.0),
                            ([2.0, 5.0], 0.0)
                        ]
                    )
                )]),
            ),
            call(
                "editSlabOutline",
                json!([outline_edit(
                    None,
                    polygon_operation(
                        "subtractPolygon",
                        &[
                            ([5.0, 1.0], 0.0),
                            ([7.0, 1.0], 0.0),
                            ([7.0, 2.0], 0.0),
                            ([5.0, 2.0], 0.0)
                        ]
                    )
                )]),
            ),
        ],
    );
}

/// „Gefälle setzen“ of the slope `slope` (ratio) from `start` along `direction`, for the
/// layer `layer` or the whole slab, in place of the arrow `index` or as a new one (#314).
fn set_slope(
    index: Option<u32>,
    start: [f64; 2],
    direction: [f64; 2],
    slope: f64,
    layer: Option<u32>,
) -> serde_json::Value {
    json!([{
        "slabId": "slab-001",
        "operation": {
            "kind": "set",
            "index": index,
            "slope": { "start": start, "direction": direction, "slope": slope, "layer": layer },
        },
    }])
}

/// The operation `operation` on the slopes of `slab-001` (#314).
fn slope_operation(operation: serde_json::Value) -> serde_json::Value {
    json!([{ "slabId": "slab-001", "operation": operation }])
}

#[test]
fn gefaelle_setzen() {
    check_parity(
        "gefaelle-setzen",
        "„Gefälle setzen“ (#314): ein Gefälle der ganzen Decke (die Richtung wird auf Länge 1 \
         gebracht), eine Schicht, die die Decke nicht hat (Fehler der Prüfung), eine Richtung \
         ohne Länge (Fehler), dann als Flachdach ein Gefälle unter dem Mindestgefälle an \
         seiner Stelle (Hinweis), Rückgängig und Wiederholen.",
        &[
            call(
                "createSlab",
                json!([slab(&[[0.0, 0.0], [4.0, 0.0], [4.0, 2.0], [0.0, 2.0]])]),
            ),
            call(
                "editSlabSlope",
                set_slope(None, [1.0, 1.0], [2.0, 0.0], 0.02, None),
            ),
            call(
                "editSlabSlope",
                set_slope(Some(0), [1.0, 1.0], [1.0, 0.0], 0.02, Some(2)),
            ),
            call(
                "editSlabSlope",
                set_slope(None, [1.0, 1.0], [0.0, 0.0], 0.02, None),
            ),
            call(
                "changeObjectParameters",
                json!([["slab-001"], [{ "key": "function", "value": "flatRoof" }]]),
            ),
            call(
                "editSlabSlope",
                set_slope(Some(0), [3.0, 0.5], [-1.0, 1.0], 0.01, Some(1)),
            ),
            call("undo", json!([])),
            call("redo", json!([])),
        ],
    );
}

#[test]
fn gefaelle_verschieben() {
    check_parity(
        "gefaelle-verschieben",
        "„Gefälle verschieben“ und „Gefälle drehen“ (#314), dann wandert der Pfeil mit \
         Verschieben, Drehen und Spiegeln der Decke; ein Pfeil, den es nicht gibt (Fehler).",
        &[
            call(
                "createSlab",
                json!([slab(&[[0.0, 0.0], [4.0, 0.0], [4.0, 2.0], [0.0, 2.0]])]),
            ),
            call(
                "editSlabSlope",
                set_slope(None, [1.0, 1.0], [1.0, 0.0], 0.02, None),
            ),
            call(
                "editSlabSlope",
                slope_operation(json!({ "kind": "move", "index": 0, "offset": [0.5, 0.25] })),
            ),
            call(
                "editSlabSlope",
                slope_operation(json!({ "kind": "turn", "index": 0, "direction": [0.0, 3.0] })),
            ),
            call("moveObjects", json!([["slab-001"], [1.0, 0.5]])),
            call(
                "transformObjects",
                json!([{
                    "entityIds": ["slab-001"],
                    "transformation": { "kind": "rotate", "centre": [0.0, 0.0], "angle": 90.0 },
                    "copies": 0,
                }]),
            ),
            call(
                "transformObjects",
                json!([{
                    "entityIds": ["slab-001"],
                    "transformation": { "kind": "mirror", "axis": [[0.0, 0.0], [1.0, 1.0]] },
                    "copies": 0,
                }]),
            ),
            call(
                "editSlabSlope",
                slope_operation(json!({ "kind": "move", "index": 1, "offset": [1.0, 0.0] })),
            ),
        ],
    );
}

#[test]
fn gefaelle_loeschen() {
    check_parity(
        "gefaelle-loeschen",
        "„Gefälle löschen“ (#314): der Pfeil geht und mit ihm `parameters.slopes`; ein zweites \
         Löschen findet keinen Pfeil (Fehler); Rückgängig bringt ihn zurück.",
        &[
            call(
                "createSlab",
                json!([slab(&[[0.0, 0.0], [4.0, 0.0], [4.0, 2.0], [0.0, 2.0]])]),
            ),
            call(
                "editSlabSlope",
                set_slope(None, [2.0, 1.0], [0.0, -1.0], 0.03, None),
            ),
            call(
                "editSlabSlope",
                slope_operation(json!({ "kind": "delete", "index": 0 })),
            ),
            call(
                "editSlabSlope",
                slope_operation(json!({ "kind": "delete", "index": 0 })),
            ),
            call("undo", json!([])),
        ],
    );
}

#[test]
fn teilungslinie_setzen() {
    check_parity(
        "teilungslinie-setzen",
        "„Teilungslinie setzen“ (#315): eine Kehle quer durch die Decke, je Hälfte ein Pfeil zur \
         Kehle hin (gültig), ein steilerer zweiter Pfeil (ungleiche Höhe an der Teilungslinie, \
         Fehler), eine Teilungslinie über den Umriss hinaus und eine im Freien endende \
         (Fehler), eine ohne Länge (Fehler), dann wandert die Teilungslinie mit dem Verschieben \
         der Decke; Löschen der Teilungslinie mit zwei Pfeilen (Fehler), Rückgängig und \
         Wiederholen.",
        &[
            call(
                "createSlab",
                json!([slab(&[[0.0, 0.0], [4.0, 0.0], [4.0, 2.0], [0.0, 2.0]])]),
            ),
            call(
                "editSlabSlope",
                slope_operation(json!({
                    "kind": "setDivider", "index": null, "from": [2.0, 0.0], "to": [2.0, 2.0]
                })),
            ),
            call(
                "editSlabSlope",
                set_slope(None, [0.0, 1.0], [1.0, 0.0], 0.02, None),
            ),
            call(
                "editSlabSlope",
                set_slope(None, [4.0, 1.0], [-1.0, 0.0], 0.02, None),
            ),
            call(
                "editSlabSlope",
                set_slope(Some(1), [4.0, 1.0], [-1.0, 0.0], 0.03, None),
            ),
            call(
                "editSlabSlope",
                slope_operation(json!({
                    "kind": "setDivider", "index": null, "from": [1.0, 0.0], "to": [1.0, 3.0]
                })),
            ),
            call(
                "editSlabSlope",
                slope_operation(json!({
                    "kind": "setDivider", "index": null, "from": [3.0, 0.0], "to": [3.0, 1.0]
                })),
            ),
            call(
                "editSlabSlope",
                slope_operation(json!({
                    "kind": "setDivider", "index": null, "from": [1.0, 1.0], "to": [1.0, 1.0]
                })),
            ),
            call("moveObjects", json!([["slab-001"], [1.0, 0.5]])),
            call(
                "editSlabSlope",
                slope_operation(json!({ "kind": "deleteDivider", "index": 0 })),
            ),
            call("undo", json!([])),
            call("redo", json!([])),
        ],
    );
}

/// `slab-001` of 4 × 2 m from the origin with a valley across it at x = 2.
fn slab_with_a_valley() -> [(String, serde_json::Value); 2] {
    [
        call(
            "createSlab",
            json!([slab(&[[0.0, 0.0], [4.0, 0.0], [4.0, 2.0], [0.0, 2.0]])]),
        ),
        call(
            "editSlabSlope",
            slope_operation(json!({
                "kind": "setDivider", "index": null, "from": [2.0, 0.0], "to": [2.0, 2.0]
            })),
        ),
    ]
}

#[test]
fn teilungslinie_verschieben() {
    let [slab, valley] = slab_with_a_valley();
    check_parity(
        "teilungslinie-verschieben",
        "„Teilungslinie verschieben“ (#315): die Kehle um 0,5 m (gültig), dann über den Umriss \
         hinaus (Fehler der Prüfung), eine Teilungslinie, die die Decke nicht hat (Fehler), \
         Rückgängig und Wiederholen.",
        &[
            slab,
            valley,
            call(
                "editSlabSlope",
                slope_operation(json!({ "kind": "moveDivider", "index": 0, "offset": [0.5, 0.0] })),
            ),
            call(
                "editSlabSlope",
                slope_operation(json!({ "kind": "moveDivider", "index": 0, "offset": [5.0, 0.0] })),
            ),
            call(
                "editSlabSlope",
                slope_operation(json!({ "kind": "moveDivider", "index": 1, "offset": [0.5, 0.0] })),
            ),
            call("undo", json!([])),
            call("redo", json!([])),
        ],
    );
}

#[test]
fn teilungslinie_loeschen() {
    let [slab, valley] = slab_with_a_valley();
    check_parity(
        "teilungslinie-loeschen",
        "„Teilungslinie löschen“ (#315): eine zweite Teilungslinie, die auf der Kehle endet; \
         die Kehle löschen lässt sie im Freien enden (Fehler der Prüfung), erst die zweite, \
         dann die Kehle löschen (gültig), eine Teilungslinie, die die Decke nicht mehr hat \
         (Fehler), Rückgängig und Wiederholen.",
        &[
            slab,
            valley,
            call(
                "editSlabSlope",
                slope_operation(json!({
                    "kind": "setDivider", "index": null, "from": [0.0, 1.0], "to": [2.0, 1.0]
                })),
            ),
            call(
                "editSlabSlope",
                slope_operation(json!({ "kind": "deleteDivider", "index": 0 })),
            ),
            call(
                "editSlabSlope",
                slope_operation(json!({ "kind": "deleteDivider", "index": 1 })),
            ),
            call(
                "editSlabSlope",
                slope_operation(json!({ "kind": "deleteDivider", "index": 0 })),
            ),
            call(
                "editSlabSlope",
                slope_operation(json!({ "kind": "deleteDivider", "index": 0 })),
            ),
            call("undo", json!([])),
            call("redo", json!([])),
        ],
    );
}

#[test]
fn teilungslinie_drehen() {
    let [slab, valley] = slab_with_a_valley();
    check_parity(
        "teilungslinie-drehen",
        "„Teilungslinie drehen“ (US 50): die Kehle um ihren Anfang, ihr Ende geht an eine \
         andere Stelle des Umrisses (gültig), dann um ihr Ende über den Umriss hinaus (Fehler \
         der Prüfung), um einen Punkt, der kein Ende ist (Fehler), und ohne Länge (Fehler), \
         Rückgängig und Wiederholen.",
        &[
            slab,
            valley,
            call(
                "editSlabSlope",
                slope_operation(json!({
                    "kind": "turnDivider", "index": 0, "centre": [2.0, 0.0], "to": [3.0, 2.0]
                })),
            ),
            call(
                "editSlabSlope",
                slope_operation(json!({
                    "kind": "turnDivider", "index": 0, "centre": [3.0, 2.0], "to": [5.0, 0.0]
                })),
            ),
            call(
                "editSlabSlope",
                slope_operation(json!({
                    "kind": "turnDivider", "index": 0, "centre": [1.0, 1.0], "to": [1.0, 2.0]
                })),
            ),
            call(
                "editSlabSlope",
                slope_operation(json!({
                    "kind": "turnDivider", "index": 0, "centre": [2.0, 0.0], "to": [2.0, 0.0]
                })),
            ),
            call("undo", json!([])),
            call("redo", json!([])),
        ],
    );
}

#[test]
fn einfuegen() {
    check_parity(
        "einfuegen",
        "„Kopieren“ und „Einfügen“ (#325): Einfügen ohne Ablage (Fehler), zwei verknüpfte Wände          und eine Decke kopiert und auf demselben Geschoss deckungsgleich eingefügt, eine Wand          ausgeschnitten (Kopieren und Löschen) und zweimal eingefügt, Rückgängig und          Wiederholen, dann ein fehlendes Bauteil und ein fehlendes Geschoss (Fehler).",
        &[
            call("pasteFromClipboard", json!(["storey-ground"])),
            call(
                "createWalls",
                json!([
                    [wall([0.0, 0.0], [4.0, 0.0]), wall([4.0, 0.0], [4.0, 3.0])],
                    "open"
                ]),
            ),
            call(
                "createSlab",
                json!([slab(&[[6.0, 0.0], [9.0, 0.0], [9.0, 2.0], [6.0, 2.0]])]),
            ),
            call(
                "copyToClipboard",
                json!([["wall-001", "wall-002", "slab-001"]]),
            ),
            call("pasteFromClipboard", json!(["storey-ground"])),
            call("copyToClipboard", json!([["wall-001"]])),
            call("deleteObjects", json!([["wall-001"]])),
            call("pasteFromClipboard", json!(["storey-ground"])),
            call("pasteFromClipboard", json!(["storey-ground"])),
            call("undo", json!([])),
            call("redo", json!([])),
            call("copyToClipboard", json!([["wall-009"]])),
            call("pasteFromClipboard", json!(["storey-cellar"])),
        ],
    );
}

#[test]
fn geschoss_mit_oeffnungen() {
    check_parity(
        "geschoss-mit-oeffnungen",
        "Wände mit Tür und Fenster auf andere Geschosse (#654): „Auf Geschoss kopieren“ nimmt \
         die Öffnungen als Kopien mit eigenen Werten mit, die Brüstung ab Projektnull bleibt auf \
         ihrer Höhe; die Kopie geändert, „Einfügen“ der Wand aus der Ablage, „Auf Geschoss \
         verschieben“ mit ihren Öffnungen, Rückgängig und Wiederholen.",
        &[
            call(
                "changeStoreys",
                json!([[
                    { "id": "storey-ground", "name": "Erdgeschoss", "elevation": 0.0, "height": 1.0 },
                    { "id": null, "name": "Obergeschoss", "elevation": 1.0, "height": 3.0 }
                ]]),
            ),
            call("createWall", json!([wall([0.0, 0.0], [6.0, 0.0])])),
            call(
                "createDoor",
                json!([door("wall-001", 1.0, "left", "right")]),
            ),
            call(
                "createWindow",
                json!([window_with(
                    "wall-001",
                    4.0,
                    json!([{ "key": "heightReference", "value": "projectZero" }])
                )]),
            ),
            call("copyToClipboard", json!([["wall-001"]])),
            call(
                "moveToStoreys",
                json!([["wall-001", "door-001"], ["storey-001"], true]),
            ),
            change_window("window-002", json!([{ "key": "width", "value": 0.8 }])),
            call("deleteObjects", json!([["wall-002"]])),
            call("pasteFromClipboard", json!(["storey-001"])),
            call("deleteObjects", json!([["wall-003"]])),
            call(
                "moveToStoreys",
                json!([["wall-001"], ["storey-001"], false]),
            ),
            call("undo", json!([])),
            call("redo", json!([])),
        ],
    );
}

#[test]
fn tuer_oberkante_decke() {
    let mut raised = slab(&[[0.0, 0.0], [4.0, 0.0], [4.0, 3.0], [0.0, 3.0]]);
    raised["parameters"]
        .as_array_mut()
        .unwrap()
        .push(json!({ "key": "baseOffset", "value": 0.1 }));
    check_parity(
        "tuer-oberkante-decke",
        "Schwelle der Tür ab Oberkante der Decke (#348): eine Decke mit der Oberkante 0,10 m, \
         eine Tür in einer Wand über ihr (Bezug Oberkante Decke, der Standard einer neuen Tür) \
         und eine in einer Wand ohne Decke darunter (Wandunterkante), die Schwellenhöhe 0,02 m, \
         der Bezug zurück auf Wandunterkante, Rückgängig.",
        &[
            call("createSlab", json!([raised])),
            call("createWall", json!([wall([0.5, 1.0], [3.5, 1.0])])),
            call("createWall", json!([wall([6.0, 1.0], [9.0, 1.0])])),
            call("createDoor", json!([door("wall-001", 1.5, "left", "left")])),
            call("createDoor", json!([door("wall-002", 1.5, "left", "left")])),
            change_window(
                "door-001",
                json!([{ "key": "thresholdHeight", "value": 0.02 }]),
            ),
            change_window(
                "door-001",
                json!([{ "key": "heightReference", "value": "wallBase" }]),
            ),
            call("undo", json!([])),
        ],
    );
}

#[test]
fn tuer_decke_darueber() {
    let with_top = |points: &[[f64; 2]], top: f64| {
        let mut slab = slab(points);
        slab["parameters"]
            .as_array_mut()
            .unwrap()
            .push(json!({ "key": "baseOffset", "value": top }));
        slab
    };
    check_parity(
        "tuer-decke-darueber",
        "Decke unter der Tür (#448): zuerst je eine Decke über den beiden Wänden (Oberkante          3,00 m über Wänden von 2,80 m), dann eine Decke mit der Oberkante 0,10 m unter der          ersten Wand; die Tür in der ersten Wand steht auf der unteren Decke, die in der zweiten          ohne Decke darunter auf der Wandunterkante.",
        &[
            call(
                "createSlab",
                json!([with_top(
                    &[[0.0, 0.0], [4.0, 0.0], [4.0, 3.0], [0.0, 3.0]],
                    3.0
                )]),
            ),
            call(
                "createSlab",
                json!([with_top(
                    &[[5.5, 0.0], [9.5, 0.0], [9.5, 3.0], [5.5, 3.0]],
                    3.0
                )]),
            ),
            call(
                "createSlab",
                json!([with_top(
                    &[[0.0, 0.0], [4.0, 0.0], [4.0, 3.0], [0.0, 3.0]],
                    0.1
                )]),
            ),
            call("createWall", json!([wall([0.5, 1.0], [3.5, 1.0])])),
            call("createWall", json!([wall([6.0, 1.0], [9.0, 1.0])])),
            call("createDoor", json!([door("wall-001", 1.5, "left", "left")])),
            call("createDoor", json!([door("wall-002", 1.5, "left", "left")])),
        ],
    );
}

/// „Attribute ändern“ that creates the Window Type `name` with `settings` and no code.
fn create_window_type(name: &str, settings: serde_json::Value) -> (String, serde_json::Value) {
    let mut list = vec![json!({ "key": "name", "value": name })];
    list.extend(settings.as_array().unwrap().iter().cloned());
    call(
        "changeCadAttributes",
        json!([[{ "action": "create", "kind": "windowType", "settings": list }]]),
    )
}

#[test]
fn fenstertyp_anlegen() {
    check_parity(
        "fenstertyp-anlegen",
        "Fenstertypen (#344): zwei Typen ohne Kürzel (nach dem Standardsatz F04, F05), einer mit dem Kürzel F01 \
         (blockiert), ein Fenster mit Typ aus den Voreinstellungen und seiner Laibung, dann eine \
         Änderung am Typ, Rückgängig.",
        &[
            call("createWall", json!([wall([0.0, 0.0], [6.0, 0.0])])),
            create_window_type(
                "Holz-Metall",
                json!([
                    { "key": "frame.depth", "value": 0.09 },
                    { "key": "interiorAngle", "value": 10 }
                ]),
            ),
            create_window_type("Festverglasung", json!([])),
            create_window_type("Kopie", json!([{ "key": "code", "value": "F01" }])),
            call(
                "createWindow",
                json!([window_with(
                    "wall-001",
                    1.5,
                    json!([{ "key": "typeRef", "value": "window-type-004" }])
                )]),
            ),
            call(
                "changeCadAttributes",
                json!([[{
                    "action": "change",
                    "id": "window-type-004",
                    "settings": [{ "key": "frame.depth", "value": 0.12 }],
                }]]),
            ),
            call("undo", json!([])),
        ],
    );
}

#[test]
fn fenstertyp_zuweisen() {
    check_parity(
        "fenstertyp-zuweisen",
        "Typ zuweisen (#344): ein Fenster ohne Typ bekommt den Typ mit Laibung, ein Typ, den es \
         nicht gibt (blockiert), dann kein Typ: das Fenster behält die Werte seines Typs.",
        &[
            call("createWall", json!([wall([0.0, 0.0], [6.0, 0.0])])),
            create_window_type(
                "Holz-Metall",
                json!([{ "key": "interiorAngle", "value": 10 }]),
            ),
            call(
                "createWindow",
                json!([window("wall-001", 1.5, "center", "left")]),
            ),
            change_window(
                "window-001",
                json!([{ "key": "typeRef", "value": "window-type-004" }]),
            ),
            change_window(
                "window-001",
                json!([{ "key": "typeRef", "value": "window-type-009" }]),
            ),
            change_window("window-001", json!([{ "key": "typeRef", "value": null }])),
        ],
    );
}

#[test]
fn baustoff_eines_details() {
    let material = json!([{ "key": "frame.materialRef", "value": "material-001" }]);
    let missing = json!([{ "key": "glazing.materialRef", "value": "material-099" }]);
    check_parity(
        "baustoff-eines-details",
        "Baustoff eines Details (#638): ein Baustoff steht nur im Rahmen eines Fensters und eines \
         Fenstertyps; ihn löschen (blockiert), dann ein Fenster und ein Typ mit einem Baustoff, \
         den es nicht gibt (blockiert).",
        &[
            call("createWall", json!([wall([0.0, 0.0], [6.0, 0.0])])),
            create_window_type("Holz", material.clone()),
            call(
                "createWindow",
                json!([window_with("wall-001", 1.5, material)]),
            ),
            call(
                "changeCadAttributes",
                json!([[{ "action": "delete", "id": "material-001" }]]),
            ),
            change_window("window-001", missing.clone()),
            create_window_type("Glas fehlt", missing),
        ],
    );
}

#[test]
fn fenstertyp_loeschen() {
    check_parity(
        "fenstertyp-loeschen",
        "Typ löschen und Standardsatz (#346): das neue Projekt bringt F01–F03 und T01–T03 mit, \
         zwei Fenster nennen F01; F01 löschen (die Fenster behalten seine Werte und verlieren den \
         Typ), ein Typ, den es nicht gibt (blockiert), dann einen unbenutzten Typ löschen, \
         Rückgängig.",
        &[
            call("createWall", json!([wall([0.0, 0.0], [6.0, 0.0])])),
            call(
                "createWindow",
                json!([window("wall-001", 1.5, "center", "left")]),
            ),
            call(
                "createWindow",
                json!([window("wall-001", 4.0, "center", "left")]),
            ),
            change_window(
                "window-001",
                json!([{ "key": "typeRef", "value": "window-type-001" }]),
            ),
            change_window(
                "window-002",
                json!([{ "key": "typeRef", "value": "window-type-001" }]),
            ),
            call(
                "changeCadAttributes",
                json!([[{ "action": "delete", "id": "window-type-001" }]]),
            ),
            call(
                "changeCadAttributes",
                json!([[{ "action": "delete", "id": "window-type-009" }]]),
            ),
            call(
                "changeCadAttributes",
                json!([[{ "action": "delete", "id": "door-type-003" }]]),
            ),
            call("undo", json!([])),
        ],
    );
}

/// The wall `wall-001` from (0, 0) to (6, 0), the Window Type „F04 Holz-Metall“ (after the
/// F01–F03 of the standard set) with a frame 9 cm deep and a reveal of 10° inside, and two
/// windows of it at 1.5 m and 4.5 m (#345).
fn two_windows_of_a_type() -> Vec<(String, serde_json::Value)> {
    let typed = json!([{ "key": "typeRef", "value": "window-type-004" }]);
    vec![
        call("createWall", json!([wall([0.0, 0.0], [6.0, 0.0])])),
        create_window_type(
            "Holz-Metall",
            json!([
                { "key": "frame.depth", "value": 0.09 },
                { "key": "interiorAngle", "value": 10 }
            ]),
        ),
        call(
            "createWindow",
            json!([window_with("wall-001", 1.5, typed.clone())]),
        ),
        call("createWindow", json!([window_with("wall-001", 4.5, typed)])),
    ]
}

/// A value of the type of `window-001`, `key`, for „In Typ übernehmen“ and „Auf Typ
/// zurücksetzen“.
fn type_value(key: &str) -> serde_json::Value {
    json!([{ "entityId": "window-001", "key": key }])
}

#[test]
fn typ_uebernehmen() {
    let mut calls = two_windows_of_a_type();
    calls.extend([
        change_window(
            "window-001",
            json!([{ "key": "interiorAngle", "value": 20 }]),
        ),
        call("takeIntoType", type_value("interiorAngle")),
        call("undo", json!([])),
        call("redo", json!([])),
        call("takeIntoType", type_value("width")),
    ]);
    check_parity(
        "typ-uebernehmen",
        "In Typ übernehmen (#345): ein Fenster überschreibt die Laibung innen seines Typs, der \
         Wert geht in den Typ (Typ und Fenster in einer Änderung), auch das andere Fenster \
         bekommt ihn; Rückgängig, Wiederholen; die Breite ist kein Wert des Typs.",
        &calls,
    );
}

#[test]
fn typ_zuruecksetzen() {
    let mut calls = two_windows_of_a_type();
    calls.extend([
        change_window(
            "window-001",
            json!([{ "key": "interiorAngle", "value": 20 }]),
        ),
        call("resetToType", type_value("interiorAngle")),
        call("undo", json!([])),
        call("redo", json!([])),
    ]);
    check_parity(
        "typ-zuruecksetzen",
        "Auf Typ zurücksetzen (#345): ein Fenster überschreibt die Laibung innen seines Typs \
         und setzt sie zurück; Rückgängig, Wiederholen.",
        &calls,
    );
}

#[test]
fn als_typ_speichern() {
    check_parity(
        "als-typ-speichern",
        "Als Typ speichern (#345): ein Fenster ohne Typ mit Laibung wird der Typ F01, ein \
         zweites Mal F02; Rückgängig.",
        &[
            call("createWall", json!([wall([0.0, 0.0], [6.0, 0.0])])),
            call(
                "createWindow",
                json!([window("wall-001", 1.5, "center", "left")]),
            ),
            change_window(
                "window-001",
                json!([{ "key": "interiorAngle", "value": 15 }]),
            ),
            call(
                "saveAsType",
                json!([{ "entityId": "window-001", "name": "Holz-Metall" }]),
            ),
            call(
                "saveAsType",
                json!([{ "entityId": "window-001", "name": "Kopie" }]),
            ),
            call("undo", json!([])),
        ],
    );
}

#[test]
fn working_changes() {
    check_parity(
        "working-changes",
        "Working Changes (#357): eine Wand, Model Commit (ohne Titel abgelehnt), die Höhe auf \
         3 m; die Working Changes nennen die Wand mit dem Parameter vorher und nachher, nach \
         Rückgängig keine mehr.",
        &[
            call("createWall", json!([wall([0.0, 0.0], [4.0, 0.0])])),
            call("modelCommit", json!(["  ", "Vier Meter lang."])),
            call("modelCommit", json!(["Erste Wand", "Vier Meter lang."])),
            call("workingChanges", json!([])),
            call(
                "changeObjectParameters",
                json!([["wall-001"], [{ "key": "height", "value": 3.0 }]]),
            ),
            call("workingChanges", json!([])),
            call("undo", json!([])),
            call("workingChanges", json!([])),
        ],
    );
}

#[test]
fn working_changes_lage_und_anschluesse() {
    check_parity(
        "working-changes-lage-und-anschluesse",
        "Working Changes mit Lage und Anschlüssen (#375): zwei verknüpfte Wände und eine dritte, \
         Model Commit; die dritte verschoben, eine Wand schließt das Ende der zweiten an das der \
         dritten an, eine weitere stößt an die Körper der ersten und der dritten. Die \
         Working Changes nennen Achse und Anschlüsse mit Bezeichnung und Art.",
        &[
            call(
                "createWalls",
                json!([
                    [wall([0.0, 0.0], [4.0, 0.0]), wall([4.0, 0.0], [4.0, 3.0])],
                    "open"
                ]),
            ),
            call("createWall", json!([wall([0.0, 5.0], [4.0, 5.0])])),
            call("modelCommit", json!(["Drei Wände", ""])),
            call("moveObjects", json!([["wall-003"], [0.0, -1.0]])),
            call(
                "createWall",
                json!([connected(
                    wall([4.0, 3.0], [4.0, 4.0]),
                    json!({
                        "start": [{ "wallId": "wall-002", "end": "end" }],
                        "end": [{ "wallId": "wall-003", "end": "end" }],
                    }),
                )]),
            ),
            call(
                "createWall",
                json!([connected(
                    wall([2.0, 4.0], [2.0, 0.0]),
                    json!({
                        "start": [],
                        "end": [],
                        "startOnBody": ["wall-003"],
                        "endOnBody": ["wall-001"],
                    }),
                )]),
            ),
            call("workingChanges", json!([])),
        ],
    );
}

#[test]
fn branch_anlegen_wechseln() {
    check_parity(
        "branch-anlegen-wechseln",
        "Model Branches (#360): vor dem ersten Commit nur main; eine Wand, Model Commit, Branch \
         variante mit ungültigem und gültigem Namen, dort eine zweite Wand committet; eine \
         Änderung sperrt den Wechsel, nach Rückgängig zeigt main eine Wand ohne Undo Steps, \
         variante wieder beide.",
        &[
            call("branches", json!([])),
            call("createBranch", json!(["variante"])),
            call("createWall", json!([wall([0.0, 0.0], [4.0, 0.0])])),
            call("modelCommit", json!(["Erste Wand", ""])),
            call("createBranch", json!(["neue variante"])),
            call("createBranch", json!(["main"])),
            call("createBranch", json!(["variante"])),
            call("createWall", json!([wall([0.0, 3.0], [4.0, 3.0])])),
            call("modelCommit", json!(["Zweite Wand", ""])),
            call(
                "changeObjectParameters",
                json!([["wall-001"], [{ "key": "height", "value": 3.0 }]]),
            ),
            call("switchBranch", json!(["main"])),
            call("undo", json!([])),
            call("switchBranch", json!(["main"])),
            call("branches", json!([])),
            call("workingChanges", json!([])),
            call("switchBranch", json!(["variante"])),
        ],
    );
}

#[test]
fn branch_kuerzel() {
    check_parity(
        "branch-kuerzel",
        "Branch Code (#455): Vorschlag aus dem Namen, ein Branch mit Kürzel und seinem eigenen \
         Commit, ein falsches und ein vergebenes Kürzel, der Vorschlag mit Ziffer auf main, ein \
         Branch mit dem Vorschlag, Kürzel ändern (nicht auf main) und der Verlauf.",
        &[
            call("createWall", json!([wall([0.0, 0.0], [4.0, 0.0])])),
            call("modelCommit", json!(["Erste Wand", ""])),
            call("suggestBranchCode", json!(["dach-variante"])),
            call("suggestBranchCode", json!(["dachvariante"])),
            call("createBranch", json!(["dach-variante", "dv"])),
            call("createBranch", json!(["dach-variante", "DV"])),
            call("checkBranchCode", json!(["DV", null])),
            call("checkBranchCode", json!(["DV", "dach-variante"])),
            call("checkBranchCode", json!(["1A", null])),
            call("switchBranch", json!(["main"])),
            call("suggestBranchCode", json!(["dach-variante"])),
            call("createBranch", json!(["keller", "DV"])),
            call("createBranch", json!(["keller", null])),
            call("setBranchCode", json!(["keller", "KX"])),
            call("setBranchCode", json!(["keller", "DV"])),
            call("setBranchCode", json!(["main", "MA"])),
            call("setBranchCode", json!(["dach-variante", "DX"])),
            call("branches", json!([])),
            call("history", json!([0, 10])),
        ],
    );
}

#[test]
fn wand_im_branch() {
    check_parity(
        "wand-im-branch",
        "Branch ID beim Zeichnen im Branch (#456): im Branch dachvariante mit Kürzel DV bekommen \
         eine Wand und ihr Fenster Branch IDs aus der festen Zufallsfolge, das Fenster zeigt mit \
         hostRef auf die Branch ID der Wand; zurück auf main bekommt die nächste Wand die nächste \
         Main ID.",
        &[
            call("createWall", json!([wall([0.0, 0.0], [4.0, 0.0])])),
            call("modelCommit", json!(["Erste Wand", ""])),
            call("createBranch", json!(["dachvariante", "DV"])),
            call("createWall", json!([wall([0.0, 3.0], [4.0, 3.0])])),
            call(
                "createWindow",
                json!([window("wall~DV-m23ynw", 2.0, "center", "left")]),
            ),
            call("workingChanges", json!([])),
            call("switchBranch", json!(["main", { "kind": "discard" }])),
            call("createWall", json!([wall([0.0, 6.0], [4.0, 6.0])])),
        ],
    );
}

#[test]
fn verlauf() {
    check_parity(
        "verlauf",
        "Verlauf (#362): vor dem ersten Commit leer; eine Wand mit Titel und Beschreibung, Branch \r
         variante mit einer zweiten Wand, dann der Verlauf als ganze Liste und seitenweise.",
        &[
            call("history", json!([0, 10])),
            call("createWall", json!([wall([0.0, 0.0], [4.0, 0.0])])),
            call("modelCommit", json!(["Erste Wand", "Außenwand Süd."])),
            call("createBranch", json!(["variante"])),
            call("createWall", json!([wall([0.0, 3.0], [4.0, 3.0])])),
            call("modelCommit", json!(["Zweite Wand", ""])),
            call("history", json!([0, 10])),
            call("history", json!([0, 1])),
            call("history", json!([1, 1])),
            call("history", json!([2, 1])),
        ],
    );
}

#[test]
fn remote_verbinden_push_fetch() {
    check_parity(
        "remote-verbinden-push-fetch",
        "Remote (#405): ohne Remote kein Push; eine Wand committet, mit einem leeren Repository \
         verbunden (Push von main mit Upstream); eine zweite Wand committet ist ↑1, Push und \
         Fetch bringen ↑0 ↓0 und origin/main am neuen Commit; ein zweites Verbinden lehnt das \
         nicht mehr leere Repository ab.",
        &[
            call("remote", json!([])),
            call("pushRemote", json!([])),
            call("fetchRemote", json!([])),
            call("createWall", json!([wall([0.0, 0.0], [4.0, 0.0])])),
            call("modelCommit", json!(["Erste Wand", ""])),
            call("connectRemote", json!(["<remote>"])),
            call("remote", json!([])),
            call("createWall", json!([wall([0.0, 3.0], [4.0, 3.0])])),
            call("modelCommit", json!(["Zweite Wand", ""])),
            call("branches", json!([])),
            call("pushRemote", json!([])),
            call("fetchRemote", json!([])),
            call("history", json!([0, 10])),
            call("connectRemote", json!(["<remote>"])),
        ],
    );
}

#[test]
fn remote_pull_gesperrt_und_nichts_zu_tun() {
    check_parity(
        "remote-pull",
        "Pull (#406): ohne Remote nichts zu holen; eine Wand committet und verbunden, Pull hat \
         nichts zu tun; eine zweite Wand als Working Change sperrt den Pull, Verwerfen gibt ihn \
         frei; ein neuer Branch ohne Upstream hat nichts zu holen.",
        &[
            call("pullRemote", json!([null])),
            call("createWall", json!([wall([0.0, 0.0], [4.0, 0.0])])),
            call("modelCommit", json!(["Erste Wand", ""])),
            call("connectRemote", json!(["<remote>"])),
            call("pullRemote", json!([null])),
            call("createWall", json!([wall([0.0, 3.0], [4.0, 3.0])])),
            call("pullRemote", json!([null])),
            call("pullRemote", json!([{ "kind": "discard" }])),
            call("workingChanges", json!([])),
            call("createBranch", json!(["variante"])),
            call("pullRemote", json!([null])),
        ],
    );
}

#[test]
fn branch_loeschen_und_wechseln_mit_working_changes() {
    check_parity(
        "branch-loeschen-wechseln-mit-changes",
        "Wechseln mit Working Changes und Branch löschen (#361): Wand, Commit, Branch variante          mit zweiter Wand im Commit; zurück auf main mit einer Höhenänderung, die den Wechsel          sperrt; verwerfen wechselt und lässt main unverändert; ein Wechsel mit Commit hält die          Änderung auf variante fest; main und der aktuelle Branch lassen sich nicht löschen,          variante hat einen Commit, der sonst nirgends steht, und wird gelöscht.",
        &[
            call("createWall", json!([wall([0.0, 0.0], [4.0, 0.0])])),
            call("modelCommit", json!(["Erste Wand", ""])),
            call("createBranch", json!(["variante"])),
            call("createWall", json!([wall([0.0, 3.0], [4.0, 3.0])])),
            call("modelCommit", json!(["Zweite Wand", ""])),
            call("switchBranch", json!(["main"])),
            call(
                "changeObjectParameters",
                json!([["wall-001"], [{ "key": "height", "value": 3.0 }]]),
            ),
            call("switchBranch", json!(["variante"])),
            call("switchBranch", json!(["variante", { "kind": "discard" }])),
            call("workingChanges", json!([])),
            call(
                "changeObjectParameters",
                json!([["wall-001"], [{ "key": "height", "value": 3.0 }]]),
            ),
            call(
                "switchBranch",
                json!(["main", { "kind": "commit", "title": "Höher", "description": "" }]),
            ),
            call("workingChanges", json!([])),
            call("switchBranch", json!(["main", { "kind": "discard" }])),
            call("deleteBranch", json!(["main"])),
            call("unmergedCommits", json!(["variante"])),
            call("unmergedCommits", json!(["main"])),
            call("switchBranch", json!(["variante"])),
            call("deleteBranch", json!(["variante"])),
            call("switchBranch", json!(["main"])),
            call("deleteBranch", json!(["variante"])),
            call("branches", json!([])),
        ],
    );
}

#[test]
fn merge_ohne_widerspruch() {
    check_parity(
        "merge-ohne-widerspruch",
        "Merge ohne Widerspruch (#363): eine Wand, Model Commit; in variante 0.3 m dick, in main          3 m hoch, je committet. main in main mergen gibt es nicht; der Merge von variante zeigt          die Höhe in Schritt 1 und die Dicke in Schritt 2, „Alle ohne Widerspruch übernehmen“          wartet auf Schritt 1, nach „Alle behalten“ ergibt es die Wand mit beiden; der Abschluss          lädt sie ohne Undo Steps, danach läuft kein Merge und es gibt keine Working Changes.",
        &[
            call("createWall", json!([wall([0.0, 0.0], [4.0, 0.0])])),
            call("modelCommit", json!(["Erste Wand", ""])),
            call("createBranch", json!(["variante"])),
            call(
                "changeObjectParameters",
                json!([["wall-001"], [{ "key": "thickness", "value": 0.3 }]]),
            ),
            call("modelCommit", json!(["Dicker", ""])),
            call("switchBranch", json!(["main"])),
            call(
                "changeObjectParameters",
                json!([["wall-001"], [{ "key": "height", "value": 3.0 }]]),
            ),
            call("modelCommit", json!(["Höher", ""])),
            call("mergeStart", json!(["main"])),
            call("mergeStart", json!(["variante"])),
            call("mergeTakeAllWithoutConflict", json!([])),
            call("mergeKeepAll", json!([])),
            call("mergeTakeAllWithoutConflict", json!([])),
            call("mergeFinish", json!([])),
            call("mergeState", json!([])),
            call("workingChanges", json!([])),
        ],
    );
}

#[test]
fn merge_schritt_1() {
    check_parity(
        "merge-schritt-1",
        "Merge Schritt 1 (#364): wie bei „Merge ohne Widerspruch“, aber die Höhe von main wird in Schritt 1 zurückgenommen (der Eintrag ist danach entschieden, die Wand steht im Ergebnis wie im gemeinsamen Stand, nur mit der Dicke von variante), dann wieder behalten (die Antwort ist änderbar), schließlich zurückgenommen und abgeschlossen. Eine Antwort auf einen Eintrag, den es nicht gibt, wird abgewiesen.",
        &[
            call("createWall", json!([wall([0.0, 0.0], [4.0, 0.0])])),
            call("modelCommit", json!(["Erste Wand", ""])),
            call("createBranch", json!(["variante"])),
            call(
                "changeObjectParameters",
                json!([["wall-001"], [{ "key": "thickness", "value": 0.3 }]]),
            ),
            call("modelCommit", json!(["Dicker", ""])),
            call("switchBranch", json!(["main"])),
            call(
                "changeObjectParameters",
                json!([["wall-001"], [{ "key": "height", "value": 3.0 }]]),
            ),
            call("modelCommit", json!(["Höher", ""])),
            call("mergeStart", json!(["variante"])),
            call("mergeAnswer", json!(["chg:wall-001", "revert"])),
            call("mergeAnswer", json!(["chg:wall-001", "keep"])),
            call("mergeAnswer", json!(["chg:wall-999", "revert"])),
            call("mergeAnswer", json!(["chg:wall-001", "revert"])),
            call("mergeAnswer", json!(["chg:wall-001", "take"])),
            call("mergeFinish", json!([])),
            call("mergeState", json!([])),
        ],
    );
}

#[test]
fn merge_mit_widerspruch() {
    check_parity(
        "merge-mit-widerspruch",
        "Merge mit Widerspruch (#365): eine Wand, Model Commit; in variante 3.2 m hoch und \
         0.3 m dick, in main 3 m hoch, je committet. Nach „Alle behalten“ zeigt Schritt 2 die \
         Höhe als Widerspruch; „Alle ohne Widerspruch übernehmen“ lässt ihn offen, die Wand als \
         Ganzes übernehmen geht nicht, und es gibt noch kein Ergebnis. „Wie Ziel“, dann „wie \
         hereinkommend“ an der Höhe ergibt die Wand mit Höhe und Dicke aus variante; „zurücknehmen“ \
         in Schritt 1 lässt den Widerspruch verschwinden, nur noch „übernehmen“; wieder \
         „behalten“ und „wie hereinkommend“, dann der Abschluss.",
        &[
            call("createWall", json!([wall([0.0, 0.0], [4.0, 0.0])])),
            call("modelCommit", json!(["Erste Wand", ""])),
            call("createBranch", json!(["variante"])),
            call(
                "changeObjectParameters",
                json!([["wall-001"], [{ "key": "height", "value": 3.2 }, { "key": "thickness", "value": 0.3 }]]),
            ),
            call("modelCommit", json!(["Höher und dicker", ""])),
            call("switchBranch", json!(["main"])),
            call(
                "changeObjectParameters",
                json!([["wall-001"], [{ "key": "height", "value": 3.0 }]]),
            ),
            call("modelCommit", json!(["Höher", ""])),
            call("mergeStart", json!(["variante"])),
            call("mergeKeepAll", json!([])),
            call("mergeTakeAllWithoutConflict", json!([])),
            call("mergeAnswer", json!(["chg:wall-001", "take"])),
            call(
                "mergeAnswer",
                json!(["chg:wall-001|parameters.height", "target"]),
            ),
            call(
                "mergeAnswer",
                json!(["chg:wall-001|parameters.height", "incoming"]),
            ),
            call("mergeAnswer", json!(["chg:wall-001", "revert"])),
            call("mergeAnswer", json!(["chg:wall-001", "keep"])),
            call(
                "mergeAnswer",
                json!(["chg:wall-001|parameters.height", "incoming"]),
            ),
            call("mergeFinish", json!([])),
        ],
    );
}

#[test]
fn merge_geloescht_gegen_geaendert() {
    check_parity(
        "merge-geloescht-gegen-geaendert",
        "Merge gelöscht gegen geändert (#366): eine Wand mit Fenster, Model Commit; variante \
         schiebt das Fenster und setzt ein zweites dazu, main löscht die Wand, je committet. \
         Nach „Alle behalten“ fragt Schritt 2 einmal an der Wand (nicht pro Fenster), \
         „Alle ohne Widerspruch übernehmen“ lässt die Frage offen; „gelöscht lassen“ ergibt \
         ein Ergebnis ohne Wand, „wiederherstellen“ die Wand mit beiden Fenstern wie in \
         variante, dann der Abschluss. Die Grundrisse zeigen die Frage offen, nach „gelöscht \
         lassen“ und nach „wiederherstellen“ (#354).",
        &[
            call("createWall", json!([wall([0.0, 0.0], [6.0, 0.0])])),
            call(
                "createWindow",
                json!([window("wall-001", 2.0, "center", "left")]),
            ),
            call("modelCommit", json!(["Wand mit Fenster", ""])),
            call("createBranch", json!(["variante"])),
            call(
                "moveOpenings",
                json!([[{ "entityId": "window-001", "centerDistance": 3.0 }]]),
            ),
            call(
                "createWindow",
                json!([window("wall-001", 4.8, "center", "left")]),
            ),
            call(
                "modelCommit",
                json!(["Fenster verschoben, zweites Fenster", ""]),
            ),
            call("switchBranch", json!(["main"])),
            call("deleteObjects", json!([["wall-001"]])),
            call("modelCommit", json!(["Wand gelöscht", ""])),
            call("mergeStart", json!(["variante"])),
            call("mergeKeepAll", json!([])),
            call("mergeTakeAllWithoutConflict", json!([])),
            call("mergeScene", json!(["storey-ground"])),
            call("mergeAnswer", json!(["res:wall-001", "skip"])),
            call("mergeScene", json!(["storey-ground"])),
            call("mergeAnswer", json!(["res:wall-001", "take"])),
            call("mergeScene", json!(["storey-ground"])),
            call("mergeFinish", json!([])),
            call("mergeState", json!([])),
        ],
    );
}

#[test]
fn merge_abgebrochen_durch_aenderung() {
    check_parity(
        "merge-abgebrochen-durch-aenderung",
        "Eine Änderung im aktuellen Branch bricht den Merge ab, mit Hinweis (#354): eine Wand, \
         Model Commit; variante 0.3 m dick, main 3 m hoch, je committet. Während des Merge ist \
         eine Höhe 0 blockiert und der Merge läuft weiter; 3.2 m geht durch, der Hinweis nennt \
         den Abbruch, und es läuft kein Merge mehr.",
        &[
            call("createWall", json!([wall([0.0, 0.0], [4.0, 0.0])])),
            call("modelCommit", json!(["Erste Wand", ""])),
            call("createBranch", json!(["variante"])),
            call(
                "changeObjectParameters",
                json!([["wall-001"], [{ "key": "thickness", "value": 0.3 }]]),
            ),
            call("modelCommit", json!(["Dicker", ""])),
            call("switchBranch", json!(["main"])),
            call(
                "changeObjectParameters",
                json!([["wall-001"], [{ "key": "height", "value": 3.0 }]]),
            ),
            call("modelCommit", json!(["Höher", ""])),
            call("mergeStart", json!(["variante"])),
            call("mergeKeepAll", json!([])),
            call(
                "changeObjectParameters",
                json!([["wall-001"], [{ "key": "height", "value": 0.0 }]]),
            ),
            call("mergeState", json!([])),
            call(
                "changeObjectParameters",
                json!([["wall-001"], [{ "key": "height", "value": 3.2 }]]),
            ),
            call("mergeState", json!([])),
        ],
    );
}

#[test]
fn merge_grundrisse() {
    check_parity(
        "merge-grundrisse",
        "Grundrisse des Merge (#368): zwei Wände, Model Commit; in variante wall-002 gelöscht, in          main wall-001 3 m hoch und wall-003 neu, je committet. Die Färbung pro Bauteil gegen          den gemeinsamen Stand: vor jeder Antwort, nach „zurücknehmen“ der Höhe (wie im          gemeinsamen Stand, ohne Farbe) und „behalten“ von wall-003 (grau), nach „Alle ohne          Widerspruch übernehmen“ mit dem Ergebnis. Ein unbekannter Storey ist ein Fehler.",
        &[
            call("createWall", json!([wall([0.0, 0.0], [4.0, 0.0])])),
            call("createWall", json!([wall([0.0, 3.0], [4.0, 3.0])])),
            call("modelCommit", json!(["Zwei Wände", ""])),
            call("createBranch", json!(["variante"])),
            call("deleteObjects", json!([["wall-002"]])),
            call("modelCommit", json!(["Ohne wall-002", ""])),
            call("switchBranch", json!(["main"])),
            call(
                "changeObjectParameters",
                json!([["wall-001"], [{ "key": "height", "value": 3.0 }]]),
            ),
            call("createWall", json!([wall([0.0, 6.0], [4.0, 6.0])])),
            call("modelCommit", json!(["Höher, wall-003", ""])),
            call("mergeStart", json!(["variante"])),
            call("mergeScene", json!(["storey-ground"])),
            call("mergeScene", json!(["storey-x"])),
            call("mergeAnswer", json!(["chg:wall-001", "revert"])),
            call("mergeAnswer", json!(["new:wall-003", "keep"])),
            call("mergeScene", json!(["storey-ground"])),
            call("mergeTakeAllWithoutConflict", json!([])),
            call("mergeScene", json!(["storey-ground"])),
        ],
    );
}

#[test]
fn branch_floor_plan() {
    check_parity(
        "branch-grundriss",
        "Grundriss eines Storey auf einem anderen Branch (#385): zwei Wände, Model Commit; in          variante wall-001 3 m hoch und wall-002 gelöscht, committet; zurück auf main wall-003          als Working Change. Die View auf variante zeigt den Stand des letzten Commits von          variante, die auf main den seines letzten Commits ohne die Working Changes, beide ohne          Checkout (main bleibt aktuell). Ein unbekannter Branch und ein Storey, den der Stand          nicht hat, sind Fehler.",
        &[
            call("createWall", json!([wall([0.0, 0.0], [4.0, 0.0])])),
            call("createWall", json!([wall([0.0, 3.0], [4.0, 3.0])])),
            call("modelCommit", json!(["Zwei Wände", ""])),
            call("createBranch", json!(["variante"])),
            call(
                "changeObjectParameters",
                json!([["wall-001"], [{ "key": "height", "value": 3.0 }]]),
            ),
            call("deleteObjects", json!([["wall-002"]])),
            call("modelCommit", json!(["Höher, ohne wall-002", ""])),
            call("switchBranch", json!(["main"])),
            call("createWall", json!([wall([0.0, 6.0], [4.0, 6.0])])),
            call("branchScene", json!(["variante", "storey-ground", null])),
            call("branchScene", json!(["main", "storey-ground", null])),
            call("branches", json!([])),
            call("branchScene", json!(["skizze", "storey-ground", null])),
            call("branchScene", json!(["variante", "storey-x", null])),
        ],
    );
}

#[test]
fn branch_names() {
    check_parity(
        "branch-namen",
        "Was der nur lesbare Einstellungsdialog einer View auf einem Branch nennt (#472): eine \
         Wand, Model Commit; in variante ein Dachgeschoss und eine Layer-Kombination, committet; \
         zurück auf main. Die Parameterliste und die CAD-Attribute von variante nennen beide, die \
         von main nicht. Ein unbekannter Branch und ein Werkzeug ohne Parameterliste sind Fehler.",
        &[
            call("createWall", json!([wall([0.0, 0.0], [4.0, 0.0])])),
            call("modelCommit", json!(["Eine Wand", ""])),
            call("createBranch", json!(["variante"])),
            call(
                "changeStoreys",
                json!([[
                    { "id": "storey-ground", "name": "Erdgeschoss", "elevation": 0.0, "height": 3.0 },
                    { "id": null, "name": "Dachgeschoss", "elevation": 3.0, "height": 3.0 }
                ]]),
            ),
            call(
                "changeCadAttributes",
                json!([
                    [{
                        "action": "create",
                        "kind": "layerCombination",
                        "settings": [
                            { "key": "name", "value": "Nur Rohbau" },
                            { "key": "layers", "value": [] }
                        ]
                    }],
                    null
                ]),
            ),
            call("modelCommit", json!(["Dachgeschoss und Kombination", ""])),
            call("switchBranch", json!(["main"])),
            call("branchParameterList", json!(["variante", "wall"])),
            call("branchParameterList", json!(["main", "wall"])),
            call("branchCadAttributes", json!(["variante"])),
            call("branchCadAttributes", json!(["main"])),
            call("branchParameterList", json!(["skizze", "wall"])),
            call("branchCadAttributes", json!(["skizze"])),
            call("branchParameterList", json!(["variante", "roof"])),
        ],
    );
}

#[test]
fn take_over_from_branch() {
    check_parity(
        "uebernehmen",
        "Aus Branch übernehmen (#389): zwei Wände, Model Commit; in variante wall-001 3 m hoch \
         und eine neue wall-003, committet; zurück auf main eine andere neue wall-003, committet. \
         Aus einem unbekannten Branch und aus dem aktuellen ist ein Fehler. wall-001 und die \
         neue Wand wall~VA-m23ynw aus variante übernehmen ersetzt wall-001 und gibt der neuen Wand \
         auf main im selben Undo Step „Aus Branch übernehmen“ ihre Main ID (wall-004, \
         `branchId` wall~VA-m23ynw), da sie dort zum ersten Mal ankommt; Rückgängig nimmt es \
         zurück, gibt die Nummer aber nicht frei. Kopieren in der View auf variante und Einfügen \
         gibt eine Kopie mit der nächsten Main ID (wall-005).",
        &[
            call("createWall", json!([wall([0.0, 0.0], [4.0, 0.0])])),
            call("createWall", json!([wall([0.0, 3.0], [4.0, 3.0])])),
            call("modelCommit", json!(["Zwei Wände", ""])),
            call("createBranch", json!(["variante"])),
            call(
                "changeObjectParameters",
                json!([["wall-001"], [{ "key": "height", "value": 3.0 }]]),
            ),
            call("createWall", json!([wall([0.0, 6.0], [4.0, 6.0])])),
            call("modelCommit", json!(["Höher, neue Wand", ""])),
            call("switchBranch", json!(["main"])),
            call("createWall", json!([wall([0.0, 9.0], [4.0, 9.0])])),
            call("modelCommit", json!(["Andere neue Wand", ""])),
            call("takeOverFromBranch", json!(["skizze", ["wall-001"]])),
            call("takeOverFromBranch", json!(["main", ["wall-001"]])),
            call(
                "takeOverFromBranch",
                json!(["variante", ["wall-001", "wall~VA-m23ynw"]]),
            ),
            call("undo", json!([])),
            call("branchCopyToClipboard", json!(["variante", ["wall-001"]])),
            call("pasteFromClipboard", json!(["storey-ground"])),
        ],
    );
}

#[test]
fn branch_3d_and_comments() {
    check_parity(
        "branch-3d-kommentare",
        "3D-Ansicht und Kommentare eines Branch (#393): zwei Wände, Model Commit; in variante          wall-002 gelöscht und ein Kommentar an wall-001, committet; zurück auf main ein          Kommentar an wall-002 als Working Change. Die 3D-View auf variante zeigt den Stand          ihres letzten Commits (ohne wall-002), die Kommentare von variante den einen Thread          des Commits, die von main keinen (der Thread der Arbeitskopie gehört noch nicht dazu).          Ein unbekannter Branch ist ein Fehler.",
        &[
            call("createWall", json!([wall([0.0, 0.0], [4.0, 0.0])])),
            call("createWall", json!([wall([0.0, 3.0], [4.0, 3.0])])),
            call("modelCommit", json!(["Zwei Wände", ""])),
            call("createBranch", json!(["variante"])),
            call("deleteObjects", json!([["wall-002"]])),
            call("createComment", json!([["wall-001"], "Höhe prüfen"])),
            call("modelCommit", json!(["Ohne wall-002, mit Kommentar", ""])),
            call("switchBranch", json!(["main"])),
            call(
                "createComment",
                json!([["wall-002"], "Nur in der Arbeitskopie"]),
            ),
            call("branchModelScene", json!(["variante"])),
            call("branchModelScene", json!(["main"])),
            call("branchCommentThreads", json!(["variante"])),
            call("branchCommentThreads", json!(["main"])),
            call("commentThreads", json!([])),
            call("branchModelScene", json!(["skizze"])),
            call("branchCommentThreads", json!(["skizze"])),
        ],
    );
}

#[test]
fn merge_3d() {
    check_parity(
        "merge-3d",
        "3D-Ansicht des Merge (#379): zwei Wände, Model Commit; in variante wall-002 gelöscht, in \
         main wall-001 3 m hoch und wall-003 neu, je committet. Ohne Merge ein Fehler. Die \
         Färbung pro Bauteil gegen den gemeinsamen Stand in der 3D-Szene jeder Seite: vor jeder \
         Antwort (das Ergebnis noch keins), nach „zurücknehmen“ der Höhe und „behalten“ von \
         wall-003 (grau), nach „Alle ohne Widerspruch übernehmen“ mit dem Ergebnis.",
        &[
            call("createWall", json!([wall([0.0, 0.0], [4.0, 0.0])])),
            call("createWall", json!([wall([0.0, 3.0], [4.0, 3.0])])),
            call("modelCommit", json!(["Zwei Wände", ""])),
            call("createBranch", json!(["variante"])),
            call("deleteObjects", json!([["wall-002"]])),
            call("modelCommit", json!(["Ohne wall-002", ""])),
            call("switchBranch", json!(["main"])),
            call(
                "changeObjectParameters",
                json!([["wall-001"], [{ "key": "height", "value": 3.0 }]]),
            ),
            call("createWall", json!([wall([0.0, 6.0], [4.0, 6.0])])),
            call("modelCommit", json!(["Höher, wall-003", ""])),
            call("mergeModelScene", json!(["target"])),
            call("mergeStart", json!(["variante"])),
            call("mergeModelScene", json!(["target"])),
            call("mergeModelScene", json!(["incoming"])),
            call("mergeModelScene", json!(["result"])),
            call("mergeAnswer", json!(["chg:wall-001", "revert"])),
            call("mergeAnswer", json!(["new:wall-003", "keep"])),
            call("mergeModelScene", json!(["target"])),
            call("mergeTakeAllWithoutConflict", json!([])),
            call("mergeModelScene", json!(["incoming"])),
            call("mergeModelScene", json!(["result"])),
        ],
    );
}

#[test]
fn merge_ergebnis_nachbessern() {
    check_parity(
        "merge-ergebnis-nachbessern",
        "Ergebnis prüfen und nachbessern (#369): eine 4 m lange Wand mit einem Fenster bei 2 m,          Model Commit; in variante endet die Wand bei 2,5 m, in main sitzt das Fenster bei 3.2 m,          je committet. Im Ergebnis des Merge berührt das Fenster seine Wand nicht mehr (ADR 0018):          ein Fehler, der den Abschluss sperrt; die Wand hat keinen Fehler zum Nachbessern. „Einpassen“ behebt ihn,          dann geht der Abschluss.",
        &[
            call("createWall", json!([wall([0.0, 0.0], [4.0, 0.0])])),
            call(
                "createWindow",
                json!([window("wall-001", 2.0, "center", "left")]),
            ),
            call("modelCommit", json!(["Wand mit Fenster", ""])),
            call("createBranch", json!(["variante"])),
            call(
                "moveCorner",
                json!([{ "corner": { "wallId": "wall-001", "end": "end" }, "target": [2.5, 0.0] }]),
            ),
            call("modelCommit", json!(["Kürzer", ""])),
            call("switchBranch", json!(["main"])),
            call(
                "moveOpenings",
                json!([[{ "entityId": "window-001", "centerDistance": 3.2 }]]),
            ),
            call("modelCommit", json!(["Fenster ans Ende", ""])),
            call("mergeStart", json!(["variante"])),
            call("mergeKeepAll", json!([])),
            call("mergeTakeAllWithoutConflict", json!([])),
            call("mergeFinish", json!([])),
            call("mergeFix", json!(["wall-001", { "kind": "omit" }])),
            call("mergeFix", json!(["window-001", { "kind": "fit" }])),
            call("mergeFinish", json!([])),
            call("workingChanges", json!([])),
        ],
    );
}

#[test]
fn merge_nach_main_mit_wechsel() {
    check_parity(
        "merge-nach-main-mit-wechsel",
        "Merge nach main mit Wechsel auf die Main ID (#458, ADR 0019): eine Wand, Model Commit;          in variante (Kürzel VA) eine zweite Wand mit Fenster und ein Kommentar an ihr,          committet; in main eine andere Wand (wall-002), committet. Der Tab Merge zeigt bis zum          Abschluss nur die Branch IDs; der Abschluss gibt der Wand aus variante wall-003, ihrem          Fenster window-001 und dem Kommentar comment-001, Hosts vor Subblöcken, mit hostRef          und objectRefs, und nennt das im Merge-Commit; eine neue Wand zählt danach weiter          (wall-004).",
        &[
            call("createWall", json!([wall([0.0, 0.0], [4.0, 0.0])])),
            call("modelCommit", json!(["Erste Wand", ""])),
            call("createBranch", json!(["variante", "VA"])),
            call("createWall", json!([wall([0.0, 3.0], [4.0, 3.0])])),
            call(
                "createWindow",
                json!([window("wall~VA-m23ynw", 2.0, "center", "left")]),
            ),
            call("createComment", json!([["wall~VA-m23ynw"], "Höhe prüfen"])),
            call("modelCommit", json!(["Nordwand mit Fenster", ""])),
            call("switchBranch", json!(["main"])),
            call("createWall", json!([wall([0.0, 6.0], [4.0, 6.0])])),
            call("modelCommit", json!(["Gartenwand", ""])),
            call("mergeStart", json!(["variante"])),
            call("mergeKeepAll", json!([])),
            call("mergeTakeAllWithoutConflict", json!([])),
            call("mergeFinish", json!([])),
            call("commentThreads", json!([])),
            call("workingChanges", json!([])),
            call("history", json!([0, 1])),
            call("createWall", json!([wall([0.0, 9.0], [4.0, 9.0])])),
        ],
    );
}

#[test]
fn kommentar_anlegen() {
    check_parity(
        "kommentar-anlegen",
        "Kommentar an Bauteil heften (#383): eine Wand, Model Commit; Kommentare ohne Bauteil, an          einem fehlenden Bauteil und ohne Text abgelehnt; ein Kommentar an der Wand mit dem Autor          der Git-Konfiguration ist ein Working Change, Rückgängig nimmt ihn zurück, Wiederholen          bringt ihn wieder, ein zweiter bekommt comment-002.",
        &[
            call("createWall", json!([wall([0.0, 0.0], [4.0, 0.0])])),
            call("modelCommit", json!(["Erste Wand", ""])),
            call("commentThreads", json!([])),
            call("createComment", json!([[], "Höhe?"])),
            call("createComment", json!([["wall-009"], "Höhe?"])),
            call("createComment", json!([["wall-001"], "  "])),
            call("createComment", json!([["wall-001"], "Brüstung prüfen"])),
            call("commentThreads", json!([])),
            call("workingChanges", json!([])),
            call("undo", json!([])),
            call("commentThreads", json!([])),
            call("redo", json!([])),
            call("createComment", json!([["wall-001", "wall-001"], "Höhe?"])),
            call("commentThreads", json!([])),
        ],
    );
}

#[test]
fn vergleich_working_changes() {
    check_parity(
        "vergleich-working-changes",
        "Compare Mode im Grundriss (#386): drei Wände, in der zweiten ein Fenster, Model Commit; \
         die erste Wand 3 m hoch, die zweite mit ihrem Fenster gelöscht, eine neue Wand. Der \
         Vergleich mit dem letzten Commit nennt die Änderungen und färbt die erste Wand \
         geändert, die neue hinzugefügt, die zweite und ihr Fenster gelöscht (aus dem Commit \
         gezeichnet, wie die alte erste Wand); nach Rückgängig ist die neue Wand fort.",
        &[
            call("createWall", json!([wall([0.0, 0.0], [4.0, 0.0])])),
            call("createWall", json!([wall([0.0, 3.0], [4.0, 3.0])])),
            call("createWall", json!([wall([0.0, 6.0], [4.0, 6.0])])),
            call(
                "createWindow",
                json!([window("wall-002", 2.0, "center", "left")]),
            ),
            call("modelCommit", json!(["Drei Wände", ""])),
            call(
                "compareScene",
                json!(["storey-ground", last_commit(), null, null]),
            ),
            call(
                "changeObjectParameters",
                json!([["wall-001"], [{ "key": "height", "value": 3.0 }]]),
            ),
            call("deleteObjects", json!([["wall-002"]])),
            call("createWall", json!([wall([0.0, 9.0], [4.0, 9.0])])),
            call(
                "compareScene",
                json!(["storey-ground", last_commit(), null, null]),
            ),
            call("undo", json!([])),
            call(
                "compareScene",
                json!(["storey-ground", last_commit(), null, null]),
            ),
            call(
                "compareScene",
                json!(["storey-x", last_commit(), null, null]),
            ),
        ],
    );
}

#[test]
fn vergleich_gegen_branch() {
    check_parity(
        "vergleich-gegen-branch",
        "Compare Mode gegen einen Branch (#394): drei Wände, Model Commit; in variante die erste \
         Wand 3 m hoch und die dritte gelöscht, committet; zurück auf main eine neue Wand als \
         Working Change. main gegen variante: die erste Wand geändert, die dritte und die neue \
         hinzugefügt. Die View auf variante gegen den letzten Commit von main: die erste Wand \
         geändert, die dritte gelöscht, ohne die Working Changes von main, ebenso ihre 3D-View. \
         Ein unbekannter Branch als Basis und ein Storey, den variante nicht hat, sind Fehler.",
        &[
            call("createWall", json!([wall([0.0, 0.0], [4.0, 0.0])])),
            call("createWall", json!([wall([0.0, 3.0], [4.0, 3.0])])),
            call("createWall", json!([wall([0.0, 6.0], [4.0, 6.0])])),
            call("modelCommit", json!(["Drei Wände", ""])),
            call("createBranch", json!(["variante"])),
            call(
                "changeObjectParameters",
                json!([["wall-001"], [{ "key": "height", "value": 3.0 }]]),
            ),
            call("deleteObjects", json!([["wall-003"]])),
            call("modelCommit", json!(["Höher, ohne wall-003", ""])),
            call("switchBranch", json!(["main"])),
            call("createWall", json!([wall([0.0, 9.0], [4.0, 9.0])])),
            call(
                "compareScene",
                json!(["storey-ground", { "kind": "branch", "name": "variante" }, null, null]),
            ),
            call(
                "compareModelScene",
                json!([{ "kind": "branch", "name": "variante" }, null]),
            ),
            call(
                "compareScene",
                json!(["storey-ground", last_commit(), "variante", null]),
            ),
            call("compareModelScene", json!([last_commit(), "variante"])),
            call(
                "compareScene",
                json!(["storey-ground", { "kind": "branch", "name": "skizze" }, null, null]),
            ),
            call(
                "compareScene",
                json!(["storey-x", last_commit(), "variante", null]),
            ),
        ],
    );
}

#[test]
fn kommentar_antworten() {
    check_parity(
        "kommentar-antworten",
        "Threads (#387): eine Wand, ein Kommentar; Antworten an einen fehlenden Thread, ohne Text und an eine Wand abgelehnt; zwei Antworten nach Zeit, Erledigt und Wieder öffnen je ein Undo Step, Rückgängig und Wiederholen; Thread bleibt nach dem Löschen der Wand.",
        &[
            call("createWall", json!([wall([0.0, 0.0], [4.0, 0.0])])),
            call("createComment", json!([["wall-001"], "Höhe?"])),
            call("replyToComment", json!(["comment-009", "Ja"])),
            call("replyToComment", json!(["wall-001", "Ja"])),
            call("replyToComment", json!(["comment-001", "  "])),
            call("replyToComment", json!(["comment-001", "Ja, 2.60"])),
            call("replyToComment", json!(["comment-001", "Danke"])),
            call("commentThreads", json!([])),
            call("resolveComment", json!(["comment-001", true])),
            call("commentThreads", json!([])),
            call("resolveComment", json!(["comment-009", true])),
            call("resolveComment", json!(["comment-001", false])),
            call("commentThreads", json!([])),
            call("undo", json!([])),
            call("commentThreads", json!([])),
            call("redo", json!([])),
            call("deleteObjects", json!([["wall-001"]])),
            call("replyToComment", json!(["comment-001", "Wand weg"])),
            call("commentThreads", json!([])),
        ],
    );
}

#[test]
fn notiz_anlegen() {
    check_parity(
        "notiz-anlegen",
        "Notizblock (#384): Model Commit; eine Notiz ohne Titel abgelehnt; eine Notiz mit dem Autor der Git-Konfiguration ist ein Working Change, Ändern und Löschen je ein Undo Step, Rückgängig und Wiederholen, eine zweite Notiz bekommt note-002.",
        &[
            call("modelCommit", json!(["Leer", ""])),
            call("notes", json!([])),
            call("createNote", json!(["  ", "Text"])),
            call("createNote", json!(["Besprechung", "Erster Entwurf"])),
            call("notes", json!([])),
            call("workingChanges", json!([])),
            call(
                "changeNote",
                json!(["note-001", "Termin", "Zweiter Entwurf"]),
            ),
            call("changeNote", json!(["note-009", "Termin", ""])),
            call("changeNote", json!(["note-001", "", ""])),
            call("notes", json!([])),
            call("undo", json!([])),
            call("notes", json!([])),
            call("redo", json!([])),
            call("deleteNote", json!(["note-001"])),
            call("deleteNote", json!(["note-001"])),
            call("notes", json!([])),
            call("undo", json!([])),
            call("createNote", json!(["Zweite", ""])),
            call("notes", json!([])),
        ],
    );
}

#[test]
fn merge_kommentare() {
    check_parity(
        "merge-kommentare",
        "Kommentare im Merge (#395): eine Wand mit Kommentar, Model Commit; in variante eine Antwort, Erledigt und eine zweite Wand mit Kommentar, in main eine andere Antwort und eine andere zweite Wand mit Kommentar, je committet. Der Thread ist ein Eintrag ohne Host, die Antworten beider Branches kommen ohne Widerspruch zusammen, Erledigt kommt aus variante; die hereinkommende Wand wird wall-003, ihr Kommentar comment-003 und zeigt auf wall-003. Nach dem Abschluss gibt es drei Threads und keine Working Changes. Seit #456 haben Wand und Kommentar aus variante Branch IDs und werden nicht umnummeriert.",
        &[
            call("createWall", json!([wall([0.0, 0.0], [4.0, 0.0])])),
            call("createComment", json!([["wall-001"], "Brüstung prüfen"])),
            call("modelCommit", json!(["Kommentar", ""])),
            call("createBranch", json!(["variante"])),
            call(
                "replyToComment",
                json!(["comment-001", "In variante geprüft"]),
            ),
            call("resolveComment", json!(["comment-001", true])),
            call("createWall", json!([wall([0.0, 3.0], [4.0, 3.0])])),
            call("createComment", json!([["wall~VA-m23ynw"], "Dämmung?"])),
            call("modelCommit", json!(["Geprüft", ""])),
            call("switchBranch", json!(["main"])),
            call(
                "replyToComment",
                json!(["comment-001", "Auf main nachgemessen"]),
            ),
            call("createWall", json!([wall([0.0, 6.0], [4.0, 6.0])])),
            call("createComment", json!([["wall-002"], "Putz?"])),
            call("modelCommit", json!(["Nachgemessen", ""])),
            call("mergeStart", json!(["variante"])),
            call("mergeKeepAll", json!([])),
            call("mergeTakeAllWithoutConflict", json!([])),
            call("mergeFinish", json!([])),
            call("commentThreads", json!([])),
            call("workingChanges", json!([])),
        ],
    );
}

#[test]
fn vergleich_3d() {
    check_parity(
        "vergleich-3d",
        "Compare Mode in 3D (#390): drei Wände, in der zweiten ein Fenster, Model Commit; die          erste Wand 3 m hoch, die zweite mit ihrem Fenster gelöscht, eine neue Wand. Die          Färbung pro Bauteil in der 3D-Szene wie im Grundriss: die erste Wand geändert, die neue          hinzugefügt, die zweite und ihr Fenster gelöscht (aus dem Commit gezeichnet, wie die          alte erste Wand); nach Rückgängig ist die neue Wand fort.",
        &[
            call("createWall", json!([wall([0.0, 0.0], [4.0, 0.0])])),
            call("createWall", json!([wall([0.0, 3.0], [4.0, 3.0])])),
            call("createWall", json!([wall([0.0, 6.0], [4.0, 6.0])])),
            call(
                "createWindow",
                json!([window("wall-002", 2.0, "center", "left")]),
            ),
            call("modelCommit", json!(["Drei Wände", ""])),
            call("compareModelScene", json!([last_commit(), null])),
            call(
                "changeObjectParameters",
                json!([["wall-001"], [{ "key": "height", "value": 3.0 }]]),
            ),
            call("deleteObjects", json!([["wall-002"]])),
            call("createWall", json!([wall([0.0, 9.0], [4.0, 9.0])])),
            call("compareModelScene", json!([last_commit(), null])),
            call("undo", json!([])),
            call("compareModelScene", json!([last_commit(), null])),
        ],
    );
}

#[test]
fn kommentar_mit_issue_verknuepfen() {
    check_parity(
        "kommentar-issue",
        "Comment Thread mit Issue verknüpfen (#414) ohne GitHub: ein Issue, das nicht in der Liste von GitHub steht, und ein fehlender Thread werden abgelehnt; Verknüpfung lösen an einem nicht verknüpften Thread ist ein Undo Step, an einem fehlenden Thread abgelehnt, Rückgängig nimmt es zurück.",
        &[
            call("createWall", json!([wall([0.0, 0.0], [4.0, 0.0])])),
            call("createComment", json!([["wall-001"], "Höhe?"])),
            call("linkCommentToIssue", json!(["comment-001", 12])),
            call("linkCommentToIssue", json!(["comment-009", 12])),
            call("unlinkCommentFromIssue", json!(["comment-009"])),
            call("unlinkCommentFromIssue", json!(["wall-001"])),
            call("unlinkCommentFromIssue", json!(["comment-001"])),
            call("commentThreads", json!([])),
            call("undo", json!([])),
            call("commentThreads", json!([])),
        ],
    );
}

/// `door` as a sliding door (#442): the tool's hinge quadrant gives the direction.
fn sliding_door(wall: &str, distance: f64, hinge: &str, swing: &str) -> serde_json::Value {
    let mut door = door(wall, distance, hinge, swing);
    door["parameters"]
        .as_array_mut()
        .unwrap()
        .push(json!({ "key": "doorKind", "value": "sliding" }));
    door
}

#[test]
fn schiebetuer() {
    check_parity(
        "schiebetuer",
        "Schiebetür vor der Wand (#442): eine Schiebetür nach links und eine nach rechts über          das Wandende (Warnung slideBeyondWall), Überdeckung ändern, Bandseite und Aufschlag-         symbol gelten nicht (ungültig), Spiegeln tauscht die Richtung, Aufschlag wechseln die          Wandseite, eine Schiebetür in eine gegenläufige Wand (Richtung tauscht), wieder          Drehflügeltür mit einer Schieberichtung (ungültig), Rückgängig.",
        &[
            call("createWall", json!([wall([0.0, 0.0], [6.0, 0.0])])),
            call("createWall", json!([wall([6.0, 3.0], [0.0, 3.0])])),
            call(
                "createDoor",
                json!([sliding_door("wall-001", 3.0, "left", "left")]),
            ),
            call(
                "createDoor",
                json!([sliding_door("wall-001", 5.0, "right", "right")]),
            ),
            change_door(json!([{ "key": "overlap", "value": 0.1 }])),
            change_door(json!([{ "key": "hingeSide", "value": "right" }])),
            change_door(json!([{ "key": "swingSymbol.angle", "value": 45.0 }])),
            flip_openings(&["door-001"], "hinge"),
            flip_openings(&["door-001", "door-002"], "swing"),
            call(
                "rehostOpening",
                json!([{ "entityId": "door-002", "hostRef": "wall-002", "centerDistance": 3.0 }]),
            ),
            change_door(json!([
                { "key": "doorKind", "value": "single" },
                { "key": "slideTo", "value": "right" }
            ])),
            change_door(json!([{ "key": "doorKind", "value": "single" }])),
            call("undo", json!([])),
        ],
    );
}

/// `sliding_door` running into its wall (#443).
fn pocket_door(wall: &str, distance: f64, hinge: &str) -> serde_json::Value {
    let mut door = sliding_door(wall, distance, hinge, "left");
    door["parameters"]
        .as_array_mut()
        .unwrap()
        .push(json!({ "key": "slidingKind", "value": "pocket" }));
    door
}

#[test]
fn taschenschiebetuer() {
    let mut thin = wall([0.0, 3.0], [6.0, 3.0]);
    thin["parameters"][1]["value"] = json!(0.05);
    check_parity(
        "taschenschiebetuer",
        "Schiebetür in die Wand (#443): eine Schiebetür vor der Wand wird zur Taschentür, ihre \
         Tasche überschneidet nach dem Verschieben ein Fenster (pocketOverlap, blockiert), die \
         Richtung zum Anfang, die Tasche ragt über den Wandanfang (protrudes, keine Warnung \
         slideBeyondWall), In Wand einpassen holt sie hinein, eine Taschentür in einer zu dünnen \
         Wand (wallTooThinForPocket, blockiert), Rückgängig.",
        &[
            call("createWall", json!([wall([0.0, 0.0], [6.0, 0.0])])),
            call("createWall", json!([thin])),
            call(
                "createDoor",
                json!([sliding_door("wall-001", 2.0, "right", "left")]),
            ),
            call(
                "createWindow",
                json!([window("wall-001", 4.5, "center", "left")]),
            ),
            change_door(json!([{ "key": "slidingKind", "value": "pocket" }])),
            call(
                "moveOpenings",
                json!([[{ "entityId": "door-001", "centerDistance": 3.0 }]]),
            ),
            change_door(json!([{ "key": "slideTo", "value": "left" }])),
            call(
                "moveOpenings",
                json!([[{ "entityId": "door-001", "centerDistance": 0.8 }]]),
            ),
            call("fitOpenings", json!([["door-001"]])),
            call("createDoor", json!([pocket_door("wall-002", 3.0, "right")])),
            call("undo", json!([])),
        ],
    );
}

/// A window of the window tool in `wall` with its exterior on the right and `parameters` after
/// the standard ones, as the UI sends a corner window (#441).
fn corner_window(wall: &str, distance: f64, parameters: serde_json::Value) -> serde_json::Value {
    let mut window = window(wall, distance, "center", "right");
    let list = window["parameters"].as_array_mut().unwrap();
    list.extend(parameters.as_array().unwrap().iter().cloned());
    window
}

#[test]
fn eckfenster() {
    check_parity(
        "eckfenster",
        "Eckfenster (#441): ein Fenster an der verknüpften Ecke zweier Wände (zweiter Schenkel \
         0,8 m, Eckpfosten), dasselbe als Ganzglasecke, die Teilung des zweiten Schenkels mit \
         einem Pfosten und ein Pfosten außerhalb des Rahmens (blockiert), ein Schenkel ohne \
         Breite (blockiert), das Fenster nicht mehr an der Ecke (blockiert), ein Eckfenster am \
         unverknüpften Wandende und ein Fenster in der Partnerwand über dem zweiten Schenkel \
         (blockiert), Rückgängig.",
        &[
            call("createWall", json!([wall([0.0, 0.0], [4.0, 0.0])])),
            call(
                "createWall",
                json!([connected(
                    wall([4.0, 0.0], [4.0, 3.0]),
                    json!({ "start": [{ "wallId": "wall-001", "end": "end" }], "end": [] }),
                )]),
            ),
            call(
                "createWindow",
                json!([corner_window(
                    "wall-001",
                    3.5,
                    json!([
                        { "key": "corner", "value": true },
                        { "key": "corner.end", "value": "end" },
                        { "key": "corner.legWidth", "value": 0.8 }
                    ])
                )]),
            ),
            change_window(
                "window-001",
                json!([{ "key": "corner.post", "value": false }]),
            ),
            change_window(
                "window-001",
                json!([{ "key": "corner.post", "value": true }]),
            ),
            change_window(
                "window-001",
                json!([
                    { "key": "corner.division", "value": true },
                    bars("corner.division.mullions", &[[0.4, 0.06]])
                ]),
            ),
            change_window(
                "window-001",
                json!([bars("corner.division.mullions", &[[5.0, 0.06]])]),
            ),
            change_window(
                "window-001",
                json!([{ "key": "corner.legWidth", "value": 0.0 }]),
            ),
            change_window("window-001", json!([{ "key": "width", "value": 0.8 }])),
            call(
                "createWindow",
                json!([corner_window(
                    "wall-002",
                    2.5,
                    json!([
                        { "key": "corner", "value": true },
                        { "key": "corner.end", "value": "end" }
                    ])
                )]),
            ),
            call(
                "createWindow",
                json!([window("wall-002", 0.5, "center", "left")]),
            ),
            call("undo", json!([])),
        ],
    );
}

#[test]
fn eckfenster_partnerwand() {
    check_parity(
        "eckfenster-partnerwand",
        "Eckfenster und Partnerwand (Review M5.1): die Partnerwand löschen, krümmen und von der \
         Ecke lösen ist blockiert, weil das Eckfenster seine Ecke verlöre \
         (cornerWithoutConnection); eine Partnerwand ohne Eckfenster lässt sich löschen.",
        &[
            call("createWall", json!([wall([0.0, 0.0], [4.0, 0.0])])),
            call(
                "createWall",
                json!([connected(
                    wall([4.0, 0.0], [4.0, 3.0]),
                    json!({ "start": [{ "wallId": "wall-001", "end": "end" }], "end": [] }),
                )]),
            ),
            call(
                "createWindow",
                json!([corner_window(
                    "wall-001",
                    3.5,
                    json!([
                        { "key": "corner", "value": true },
                        { "key": "corner.end", "value": "end" },
                        { "key": "corner.legWidth", "value": 0.8 }
                    ])
                )]),
            ),
            call("deleteObjects", json!([["wall-002"]])),
            call(
                "curveWall",
                json!([{ "wallId": "wall-002", "through": [4.5, 1.5] }]),
            ),
            call(
                "moveCorner",
                json!([{
                    "corner": { "wallId": "wall-002", "end": "start" },
                    "target": [5.0, 0.5],
                    "staying": ["wall-001"]
                }]),
            ),
            call("deleteObjects", json!([["window-001"]])),
            call("deleteObjects", json!([["wall-002"]])),
        ],
    );
}

#[test]
fn oberflaeche_aller_seiten_neben_einer_seite() {
    let slab_at = |x: f64| slab(&[[x, 0.0], [x + 4.0, 0.0], [x + 4.0, 3.0], [x, 3.0]]);
    // What the Pipette saves of a component with both.
    let both = json!([
        { "key": "surface", "value": "surface-001" },
        { "key": "separateSides", "value": true },
        { "key": "sideSurfaces.top", "value": "surface-002" }
    ]);
    check_parity(
        "oberflaeche-aller-seiten-neben-einer-seite",
        "„Spritze“ mit Voreinstellungen, die eine Oberfläche für alle Seiten und eine für oben \
         haben (Review M5.2): jede Seite ohne eigene bekommt die gemeinsame, an Wand und Decke; \
         noch einmal ändert nichts, ebenso an einem Bauteil, das selbst beide hat und schon so \
         aussieht. Voreinstellungen mit nur einer Seite nehmen ihm die gemeinsame Oberfläche.",
        &[
            call("createWall", json!([wall([0.0, 5.0], [4.0, 5.0])])),
            call("createWall", json!([wall([0.0, 7.0], [4.0, 7.0])])),
            call("createSlab", json!([slab_at(0.0)])),
            call("createSlab", json!([slab_at(6.0)])),
            call("saveToolPresets", json!(["wall", both])),
            call("saveToolPresets", json!(["slab", both])),
            call("sprayToolPresets", json!(["wall-001"])),
            call("sprayToolPresets", json!(["wall-001"])),
            call("sprayToolPresets", json!(["wall-002"])),
            call("sprayToolPresets", json!(["slab-001"])),
            call("sprayToolPresets", json!(["slab-001"])),
            call("sprayToolPresets", json!(["slab-002"])),
            call("objectParameters", json!([["wall-002"]])),
            call("objectParameters", json!([["slab-002"]])),
            call(
                "changeObjectParameters",
                json!([
                    ["wall-002"],
                    [{ "key": "separateSides", "value": false }, { "key": "surface", "value": "surface-001" }]
                ]),
            ),
            call(
                "changeObjectParameters",
                json!([
                    ["slab-002"],
                    [{ "key": "separateSides", "value": false }, { "key": "surface", "value": "surface-001" }]
                ]),
            ),
            call(
                "changeObjectParameters",
                json!([["wall-002"], [{ "key": "sideSurfaces.top", "value": "surface-002" }]]),
            ),
            call(
                "changeObjectParameters",
                json!([["slab-002"], [{ "key": "sideSurfaces.top", "value": "surface-002" }]]),
            ),
            call("sprayToolPresets", json!(["wall-002"])),
            call("sprayToolPresets", json!(["slab-002"])),
            call("objectParameters", json!([["wall-002"]])),
            call("objectParameters", json!([["slab-002"]])),
            call(
                "saveToolPresets",
                json!(["wall", [
                    { "key": "surface", "value": null },
                    { "key": "separateSides", "value": true },
                    { "key": "sideSurfaces.left", "value": null },
                    { "key": "sideSurfaces.right", "value": null },
                    { "key": "sideSurfaces.start", "value": null },
                    { "key": "sideSurfaces.end", "value": null },
                    { "key": "sideSurfaces.top", "value": "surface-001" },
                    { "key": "sideSurfaces.bottom", "value": null }
                ]]),
            ),
            call(
                "saveToolPresets",
                json!(["slab", [
                    { "key": "surface", "value": null },
                    { "key": "separateSides", "value": true },
                    { "key": "sideSurfaces.top", "value": "surface-001" },
                    { "key": "sideSurfaces.bottom", "value": null },
                    { "key": "sideSurfaces.edge", "value": null }
                ]]),
            ),
            call("sprayToolPresets", json!(["wall-002"])),
            call("sprayToolPresets", json!(["slab-002"])),
            call("objectParameters", json!([["wall-002"]])),
            call("objectParameters", json!([["slab-002"]])),
        ],
    );
}

#[test]
fn freeforms_go_into_a_block_and_out_of_it() {
    let into = |ids: &[&str], host: serde_json::Value| {
        call(
            "moveIntoBlock",
            json!([{ "entityIds": ids, "hostRef": host }]),
        )
    };
    let list = || call("componentList", json!([]));
    let freeform = |id: &str, place: &str, at: &str| {
        let layer = "layer-001";
        json!({ "id": id, "objectType": "freeform", "layerRef": layer, place: at })
    };
    check_parity_with_freeforms(
        "in-block-aufnehmen",
        "„In Block aufnehmen“ und „Aus Block lösen“ (#642): Freiformen gehen mit allem, was in \
         ihnen sitzt, in eine Wand und in eine andere Freiform und wieder heraus auf das Geschoss \
         des obersten Blocks, je in einem Undo Step. Derselbe Host ist keine Änderung; das \
         Bauteil selbst, sein Nachfahre und ein unbekannter Host sind Fehler, ein Host auf einem \
         gesperrten Layer blockiert.",
        &[
            freeform("freeform-001", "storeyId", "storey-ground"),
            freeform("freeform-002", "hostId", "freeform-001"),
            freeform("freeform-003", "storeyId", "storey-ground"),
        ],
        &[
            call("createWall", json!([wall([0.0, 0.0], [4.0, 0.0])])),
            into(&["freeform-001", "freeform-002"], json!("wall-001")),
            list(),
            call("workingChanges", json!([])),
            into(&["freeform-001"], json!("wall-001")),
            into(&["freeform-003"], json!("freeform-002")),
            list(),
            into(&["freeform-001"], json!("freeform-003")),
            into(&["freeform-003"], json!("freeform-003")),
            into(&["freeform-003"], json!("wall-009")),
            into(&["wall-001"], serde_json::Value::Null),
            into(
                &["freeform-002", "freeform-003", "freeform-001"],
                serde_json::Value::Null,
            ),
            list(),
            into(&["freeform-001"], serde_json::Value::Null),
            call("undo", json!([])),
            call("undo", json!([])),
            list(),
            call("redo", json!([])),
            into(&["freeform-003"], serde_json::Value::Null),
            // The wall goes onto a Layer of its own, so that its lock is one of the host alone.
            call(
                "changeCadAttributes",
                json!([[{
                    "action": "create",
                    "kind": "layer",
                    "settings": [
                        { "key": "name", "value": "Tragwerk" },
                        { "key": "visible", "value": true },
                    ],
                }]]),
            ),
            call(
                "changeObjectParameters",
                json!([["wall-001"], [{ "key": "layerRef", "value": "layer-002" }]]),
            ),
            call(
                "changeCadAttributes",
                json!([
                    [{
                        "action": "change",
                        "id": "layer-002",
                        "settings": [{ "key": "locked", "value": true }],
                    }],
                    "Layer sperren",
                ]),
            ),
            into(&["freeform-003"], json!("wall-001")),
            into(&["freeform-001"], serde_json::Value::Null),
            list(),
        ],
    );
}

/// Shows the View or Saved View `id` with `setting` (#581).
fn draw_with(id: &str, setting: Value) -> (String, Value) {
    call("changeSavedView", json!([id, [setting]]))
}

/// The setting of a view that names the entry `id` of `kind`.
fn combination(kind: &str, id: &str) -> Value {
    json!({ "setting": "combination", "kind": kind, "id": id })
}

#[test]
fn modellansichtsoptionen() {
    check_parity(
        "modellansichtsoptionen",
        "Modellansichtsoptionen (#588): „Übersicht“ wählen (ohne Wirkung auf die Wand ohne \
         Aufbau), dann beide mitgelieferten Einträge löschen (blockiert).",
        &[
            call("createWall", json!([wall([0.0, 0.0], [4.0, 0.0])])),
            draw_with(
                "view-001",
                combination("modelViewOptions", "model-view-options-002"),
            ),
            call(
                "changeCadAttributes",
                json!([[
                    { "action": "delete", "id": "model-view-options-001" },
                    { "action": "delete", "id": "model-view-options-002" },
                ]]),
            ),
        ],
    );
}

#[test]
fn fenster_und_tueren_vereinfacht() {
    let leaves = |kind: &str| json!([{ "key": "doorKind", "value": kind }]);
    check_parity(
        "fenster-und-tueren-vereinfacht",
        "Fenster und Türen vereinfacht oder detailliert (#589): ein Fenster, eine einflügelige \
         und eine zweiflügelige Tür in „Übersicht“, in „Detailliert“ und mit eigenen \
         Modellansichtsoptionen, die nur die Türen vereinfachen.",
        &[
            call("createWall", json!([wall([0.0, 0.0], [8.0, 0.0])])),
            call(
                "createWindow",
                json!([window("wall-001", 1.5, "center", "left")]),
            ),
            call(
                "createDoor",
                json!([door_with("wall-001", 3.5, leaves("single"))]),
            ),
            call(
                "createDoor",
                json!([door_with("wall-001", 6.0, leaves("double"))]),
            ),
            draw_with(
                "view-001",
                combination("modelViewOptions", "model-view-options-002"),
            ),
            draw_with(
                "view-001",
                combination("modelViewOptions", "model-view-options-001"),
            ),
            call(
                "changeCadAttributes",
                json!([[{
                    "action": "create",
                    "kind": "modelViewOptions",
                    "settings": [
                        { "key": "name", "value": "Türen vereinfacht" },
                        { "key": "door.display", "value": "simplified" },
                    ],
                }]]),
            ),
            draw_with(
                "view-001",
                combination("modelViewOptions", "model-view-options-003"),
            ),
        ],
    );
}

#[test]
fn umbau_filter() {
    let text = |key: &str, value: &str| json!({ "key": key, "value": value });
    check_parity(
        "umbau-filter",
        "Umbau-Filter (#587): zwei Wände, eine davon Abbruch, mit „Alle“ in den Farben der \
         Stifte, in SIA-Farben, in Graustufen mit gestricheltem Abbruch und mit einem eigenen \
         Filter, der nur den Stift des Abbruchs setzt.",
        &[
            call("createWall", json!([wall([0.0, 0.0], [4.0, 0.0])])),
            call("createWall", json!([wall([0.0, 3.0], [4.0, 3.0])])),
            call(
                "changeObjectParameters",
                json!([["wall-002"], [text("renovationStatus", "demolish")]]),
            ),
            draw_with(
                "view-001",
                combination("renovationFilter", "renovation-filter-001"),
            ),
            draw_with(
                "view-001",
                combination("renovationFilter", "renovation-filter-010"),
            ),
            draw_with(
                "view-001",
                combination("renovationFilter", "renovation-filter-004"),
            ),
            call(
                "changeCadAttributes",
                json!([[{
                    "action": "create",
                    "kind": "renovationFilter",
                    "settings": [
                        { "key": "name", "value": "Abbruch mit Stift 2" },
                        { "key": "demolish.pen", "value": 2 },
                    ],
                }]]),
            ),
            draw_with(
                "view-001",
                combination("renovationFilter", "renovation-filter-011"),
            ),
        ],
    );
}

#[test]
fn umbau_filter_fenster() {
    let status = |id: &str, value: &str| {
        call(
            "changeObjectParameters",
            json!([[id], [{ "key": "renovationStatus", "value": value }]]),
        )
    };
    let draw = |filter: &str| draw_with("view-001", combination("renovationFilter", filter));
    check_parity(
        "umbau-filter-fenster",
        "Umbau-Filter (#587): ein neues Fenster in einer Bestandswand fehlt mit „Abbruch und \
         Bestand“ samt seinem Loch, als Abbruch ist es wieder da und fehlt mit „Neu und \
         Bestand“; „Alle“ zeigt beides.",
        &[
            call("createWall", json!([wall([0.0, 0.0], [8.0, 0.0])])),
            call(
                "createWindow",
                json!([window("wall-001", 1.5, "center", "left")]),
            ),
            status("wall-001", "existing"),
            draw("renovation-filter-003"),
            status("window-001", "demolish"),
            draw("renovation-filter-002"),
            draw("renovation-filter-001"),
        ],
    );
}

#[test]
fn saved_view_anlegen() {
    let ground =
        json!({ "id": "storey-ground", "name": "Erdgeschoss", "elevation": 0.0, "height": 3.0 });
    let upper = json!({ "id": null, "name": "Obergeschoss", "elevation": 3.0, "height": 3.0 });
    let saved_view = |view: &str, name: &str, scale: f64| {
        call(
            "createSavedView",
            json!([{ "viewId": view, "name": name, "scale": scale }]),
        )
    };
    check_parity(
        "saved-view-anlegen",
        "Saved Views (#580): Model Commit; ohne Name, ohne View und mit Maßstab 0 abgelehnt; zwei Saved Views derselben View mit eigenem Maßstab sind Working Changes und je ein Undo Step, Rückgängig und Wiederholen, die nächste bekommt eine neue Nummer; ein gelöschtes Geschoss nimmt die Saved Views seiner View mit.",
        &[
            call("changeStoreys", json!([[ground, upper]])),
            call("modelCommit", json!(["Leer", ""])),
            saved_view("view-001", "  ", 50.0),
            saved_view("view-009", "Umbau", 50.0),
            saved_view("view-001", "Umbau", 0.0),
            saved_view("view-001", "Umbau 1:50", 50.0),
            saved_view("view-001", "Detail", 12.5),
            call("workingChanges", json!([])),
            call("undo", json!([])),
            call("redo", json!([])),
            call("undo", json!([])),
            saved_view("view-002", "Oben", 200.0),
            call("changeStoreys", json!([[ground]])),
            call("undo", json!([])),
        ],
    );
}

#[test]
fn override_regeln() {
    let text = |key: &str, value: &str| json!({ "key": key, "value": value });
    let set = |name: &str, field: &str, value: &str| {
        let criterion = [
            text("field", field),
            text("operator", "is"),
            text("value", value),
        ];
        json!({
            "action": "create",
            "kind": "criteriaSet",
            "settings": [text("name", name), { "key": "criteria", "value": [criterion] }],
        })
    };
    let rule = |name: &str, set: &str, look: [Value; 2]| {
        let [first, second] = look;
        json!({
            "action": "create",
            "kind": "overrideRule",
            "settings": [text("name", name), text("criteriaSetRef", set), first, second],
        })
    };
    let rules = |ids: &[&str]| json!({ "setting": "overrideRules", "ids": ids });
    check_parity(
        "override-regeln",
        "Override-Regeln (#590): zwei Wände, eine Regel für beide und eine für die erste, in \
         beiden Reihenfolgen, eine unbekannte ist abgelehnt; das Kriterien-Set der zweiten \
         trifft dann die andere Wand; eine Regel blendet sie aus; ohne ihr Kriterien-Set trifft \
         sie nichts, mit einer Warnung.",
        &[
            call("createWall", json!([wall([0.0, 0.0], [4.0, 0.0])])),
            call("createWall", json!([wall([0.0, 3.0], [4.0, 3.0])])),
            call(
                "changeCadAttributes",
                json!([[
                    set("Wände", "type", "wall"),
                    set("Eine Wand", "id", "wall-001"),
                ]]),
            ),
            call(
                "changeCadAttributes",
                json!([[
                    rule(
                        "Grau gestrichelt",
                        "criteria-001",
                        [
                            text("color", "#999999"),
                            text("lineTypeRef", "line-type-002")
                        ],
                    ),
                    rule(
                        "Schwarz gefüllt",
                        "criteria-002",
                        [text("color", "#000000"), text("fill", "#222222")],
                    ),
                ]]),
            ),
            draw_with(
                "view-001",
                rules(&["override-rule-001", "override-rule-002"]),
            ),
            draw_with(
                "view-001",
                rules(&["override-rule-001", "override-rule-099"]),
            ),
            draw_with(
                "view-001",
                rules(&["override-rule-002", "override-rule-001"]),
            ),
            call(
                "changeCadAttributes",
                json!([[{
                    "action": "change",
                    "id": "criteria-002",
                    "settings": [{ "key": "criteria", "value": [[
                        text("field", "id"),
                        text("operator", "is"),
                        text("value", "wall-002"),
                    ]] }],
                }, {
                    "action": "change",
                    "id": "override-rule-002",
                    "settings": [text("visibility", "hidden")],
                }]]),
            ),
            draw_with("view-001", rules(&["override-rule-002"])),
            call(
                "changeCadAttributes",
                json!([[{ "action": "delete", "id": "criteria-002" }]]),
            ),
            draw_with("view-001", rules(&[])),
        ],
    );
}

#[test]
fn saved_view_speichern() {
    let set = |id: &str, scale: f64| {
        call(
            "changeSavedView",
            json!([id, [{ "setting": "scale", "value": scale }]]),
        )
    };
    let saved = |id: &str| call("saveSavedView", json!([id]));
    check_parity(
        "saved-view-speichern",
        "Ändern heißt speichern (#581): Saved View und Model Commit; ohne Änderung, mit fremder ID und mit Maßstab 0 abgelehnt; umgestellt ist sie ungespeichert, ohne Working Change und Undo Step, mit dem gespeicherten Wert nicht mehr; Zurücksetzen; Speichern ist eine Änderung und ein Undo Step; eine neue Umstellung bleibt über Rückgängig und geht mit dem Speichern.",
        &[
            call(
                "createSavedView",
                json!([{ "viewId": "view-001", "name": "Umbau", "scale": 50.0 }]),
            ),
            call("modelCommit", json!(["Start", ""])),
            saved("saved-view-001"),
            saved("saved-view-009"),
            set("saved-view-009", 20.0),
            set("saved-view-001", 0.0),
            set("saved-view-001", 20.0),
            call("workingChanges", json!([])),
            set("saved-view-001", 50.0),
            set("saved-view-001", 10.0),
            call("resetSavedView", json!(["saved-view-001"])),
            set("saved-view-001", 20.0),
            saved("saved-view-001"),
            call("workingChanges", json!([])),
            set("saved-view-001", 10.0),
            call("undo", json!([])),
            saved("saved-view-001"),
        ],
    );
}

#[test]
fn saved_view_ausschnitt() {
    let region = |x: f64, y: f64, width: f64| json!({ "center": [x, y], "width": width });
    let set = |id: &str, region: Value| {
        call(
            "changeSavedView",
            json!([id, [{ "setting": "region", "value": region }]]),
        )
    };
    let create = |name: &str, region: Value| {
        call(
            "createSavedView",
            json!([{ "viewId": "view-001", "name": name, "scale": 50.0, "region": region }]),
        )
    };
    let saved = |id: &str| call("saveSavedView", json!([id]));
    check_parity(
        "saved-view-ausschnitt",
        "Ausschnitt in der Saved View (#584): eine mit dem Ausschnitt des Grundrisses, eine mit Breite 0 abgelehnt, eine ohne; Model Commit; ein übernommener Ausschnitt ist ungespeichert, mit dem gespeicherten Wert nicht mehr; Breite 0 und die View eines Geschosses abgelehnt; Speichern, Working Changes, Rückgängig; ohne Ausschnitt wieder die ganze View.",
        &[
            create("Bad", region(4.0, 3.0, 12.0)),
            create("Leer", region(4.0, 3.0, 0.0)),
            create("Übersicht", Value::Null),
            call("modelCommit", json!(["Start", ""])),
            set("saved-view-001", region(2.5, -1.25, 7.5)),
            set("saved-view-001", region(4.0, 3.0, 12.0)),
            saved("saved-view-001"),
            set("saved-view-001", region(0.0, 0.0, -1.0)),
            set("view-001", region(0.0, 0.0, 4.0)),
            set("saved-view-001", region(2.5, -1.25, 7.5)),
            saved("saved-view-001"),
            call("workingChanges", json!([])),
            call("undo", json!([])),
            set("saved-view-001", Value::Null),
            saved("saved-view-001"),
            call("workingChanges", json!([])),
        ],
    );
}

/// The mock keeps the open Saved Views and what each is drawn with like the backend (#583).
#[test]
fn the_mock_draws_each_open_saved_view_with_its_own_pen_set() {
    let set = |id: &str, pen_set: Value| {
        call(
            "changeSavedView",
            json!([id, [{ "setting": "combination", "kind": "penSet", "id": pen_set }]]),
        )
    };
    let create = |name: &str, combinations: Value| {
        call(
            "createSavedView",
            json!([{ "viewId": "view-001", "name": name, "scale": 50.0, "combinations": combinations }]),
        )
    };
    let open = |id: &str| call("openSavedView", json!([id]));
    let close = |id: &str| call("closeSavedView", json!([id]));
    check_parity(
        "saved-view-stiftset",
        "Stiftset in der Saved View (#583): eine Saved View mit dem Stiftset des Grundrisses, eine mit unbekanntem abgelehnt, eine ohne; Öffnen gibt jeder ihre Szene, eine unbekannte nicht; ein Stiftset gilt nur in seiner Saved View und ist ungespeichert, ein unbekanntes und eine Art, die eine Saved View nicht hat, sind abgelehnt; am Grundriss lässt es sich wählen, aber weder Maßstab noch Speichern; Speichern, Rückgängig, zurück auf den Standard; Schließen verwirft Ungespeichertes.",
        &[
            create("Umbau", json!([{ "kind": "penSet", "id": "pen-set-002" }])),
            create("Fremd", json!([{ "kind": "penSet", "id": "pen-set-999" }])),
            create("Übersicht", json!([])),
            open("saved-view-009"),
            open("saved-view-002"),
            open("saved-view-001"),
            set("saved-view-002", json!("pen-set-003")),
            set("saved-view-002", json!("pen-set-999")),
            call(
                "changeSavedView",
                json!(["saved-view-002", [{ "setting": "combination", "kind": "layer", "id": "layer-001" }]]),
            ),
            set("view-001", json!("pen-set-004")),
            call(
                "changeSavedView",
                json!(["view-001", [{ "setting": "scale", "value": 50.0 }]]),
            ),
            call("saveSavedView", json!(["view-001"])),
            call("saveSavedView", json!(["saved-view-002"])),
            call("undo", json!([])),
            set("saved-view-001", Value::Null),
            close("saved-view-001"),
            close("saved-view-009"),
            open("saved-view-001"),
        ],
    );
}

/// The mock shows each view with its own Umbau-Filter, Modellansichtsoptionen, Override-Regeln and
/// style like the backend (#593).
#[test]
fn the_mock_draws_each_view_with_its_own_filter_rules_and_style() {
    let text = |key: &str, value: &str| json!({ "key": key, "value": value });
    let rule = |name: &str, colour: &str| {
        json!({
            "action": "create",
            "kind": "overrideRule",
            "settings": [
                text("name", name),
                text("criteriaSetRef", "criteria-001"),
                text("color", colour)
            ]
        })
    };
    let rules = |ids: &[&str]| json!({ "setting": "overrideRules", "ids": ids });
    let style = |value: &str| json!({ "setting": "style", "value": value });
    let compare = |saved_view: Value| {
        call(
            "compareScene",
            json!(["storey-ground", last_commit(), null, saved_view]),
        )
    };
    check_parity(
        "saved-view-darstellung",
        "Umbau-Filter, Modellansichtsoptionen, Override-Regeln und Stil in der Saved View \
         (#593): eine neue und eine abzubrechende Wand, zwei Regeln für alle Wände. „Umbau \
         1:50“ blendet den Abbruch aus und zeichnet die Wand rot, nur mit Linien; mit \
         unbekannter Regel wird keine angelegt. Übersicht zeigt daneben alles, der Grundriss \
         nur Abbruch und Bestand. Jede Regel zählt einmal, die spätere gewinnt, eine unbekannte \
         ist abgelehnt; Speichern schreibt nur die Saved View; Vergleich und Grundriss von main \
         folgen ihr, 3D hat seinen eigenen Filter. Ein geänderter Filter ändert sie, eine \
         gelöschte Regel fehlt ihr mit einer Warnung; Rückgängig.",
        &[
            call("createWall", json!([wall([0.0, 0.0], [4.0, 0.0])])),
            call("createWall", json!([wall([0.0, 3.0], [4.0, 3.0])])),
            call(
                "changeObjectParameters",
                json!([["wall-002"], [text("renovationStatus", "demolish")]]),
            ),
            call(
                "changeCadAttributes",
                json!([[{
                    "action": "create",
                    "kind": "criteriaSet",
                    "settings": [
                        text("name", "Wände"),
                        {
                            "key": "criteria",
                            "value": [[
                                text("field", "type"),
                                text("operator", "is"),
                                text("value", "wall")
                            ]]
                        }
                    ]
                }]]),
            ),
            call(
                "changeCadAttributes",
                json!([[rule("Rot", "#ff0000"), rule("Blau", "#0000ff")]]),
            ),
            call(
                "createSavedView",
                json!([{
                    "viewId": "view-001",
                    "name": "Fremd",
                    "scale": 50.0,
                    "overrideRules": ["override-rule-009"]
                }]),
            ),
            call(
                "createSavedView",
                json!([{
                    "viewId": "view-001",
                    "name": "Umbau 1:50",
                    "scale": 50.0,
                    "combinations": [
                        { "kind": "renovationFilter", "id": "renovation-filter-002" },
                        { "kind": "modelViewOptions", "id": "model-view-options-002" }
                    ],
                    "overrideRules": ["override-rule-001"],
                    "displayStyle": "wireframe"
                }]),
            ),
            call(
                "createSavedView",
                json!([{ "viewId": "view-001", "name": "Übersicht", "scale": 100.0 }]),
            ),
            call("modelCommit", json!(["Start", ""])),
            call("openSavedView", json!(["saved-view-001"])),
            call("openSavedView", json!(["saved-view-002"])),
            draw_with(
                "view-001",
                combination("renovationFilter", "renovation-filter-003"),
            ),
            draw_with(
                "saved-view-002",
                rules(&[
                    "override-rule-001",
                    "override-rule-002",
                    "override-rule-001",
                ]),
            ),
            draw_with(
                "saved-view-002",
                rules(&["override-rule-002", "override-rule-001"]),
            ),
            draw_with("saved-view-002", rules(&["override-rule-009"])),
            draw_with("saved-view-002", style("wireframe")),
            call("saveSavedView", json!(["saved-view-002"])),
            call("workingChanges", json!([])),
            draw_with("saved-view-002", style("hiddenLine")),
            draw_with("saved-view-002", rules(&[])),
            call("resetSavedView", json!(["saved-view-002"])),
            call(
                "changeObjectParameters",
                json!([["wall-001", "wall-002"], [{ "key": "height", "value": 3.0 }]]),
            ),
            compare(json!("saved-view-001")),
            compare(json!("saved-view-002")),
            compare(Value::Null),
            call(
                "branchScene",
                json!(["main", "storey-ground", "saved-view-001"]),
            ),
            call("branchScene", json!(["main", "storey-ground", null])),
            call(
                "changeCadAttributes",
                json!([[{
                    "action": "change",
                    "id": "renovation-filter-002",
                    "settings": [{ "key": "demolish.visible", "value": true }]
                }]]),
            ),
            call(
                "changeCadAttributes",
                json!([[{ "action": "delete", "id": "override-rule-001" }]]),
            ),
            call("undo", json!([])),
        ],
    );
}

/// The mock gives a Saved View own values, edits them and makes entries of them like the backend
/// (#594).
#[test]
fn the_mock_gives_a_saved_view_values_of_its_own() {
    let text = |key: &str, value: &str| json!({ "key": key, "value": value });
    let id = "saved-view-001";
    let use_own = |id: &str, kind: &str| call("useOwnSettings", json!([id, kind]));
    let own = |kind: &str, entries: Value| {
        draw_with(
            id,
            json!({ "setting": "own", "kind": kind, "entries": entries }),
        )
    };
    let save_as = |kind: &str, names: &[&str]| call("saveAsCombination", json!([id, kind, names]));
    let hides_existing = json!([[{ "key": "existing.visible", "value": false }]]);
    check_parity(
        "saved-view-eigene-werte",
        "Eigene Einstellungen einer Saved View (#594): eine neue und eine abzubrechende Wand. \
         Ohne eigene Werte lässt sich keiner ändern; „Eigene Einstellungen“ beginnt mit dem \
         gewählten Umbau-Filter, ein zweites Mal, für einen Grundriss und für eine Art, die eine \
         Saved View nicht hat, ist es abgelehnt. Ein geänderter Wert ist ungespeichert, ein \
         Name und eine unbekannte Angabe sind abgelehnt; Speichern, Duplizieren, eine neue Saved \
         View mit denselben Werten. „Als Kombination speichern…“ braucht einen Namen. Eigene \
         Override-Regeln: erst keine, dann eine, daraus eine Regel des Projekts; Rückgängig.",
        &[
            call("createWall", json!([wall([0.0, 0.0], [4.0, 0.0])])),
            call("createWall", json!([wall([0.0, 3.0], [4.0, 3.0])])),
            call(
                "changeObjectParameters",
                json!([["wall-002"], [text("renovationStatus", "demolish")]]),
            ),
            call(
                "changeCadAttributes",
                json!([[{
                    "action": "create",
                    "kind": "criteriaSet",
                    "settings": [
                        text("name", "Wände"),
                        {
                            "key": "criteria",
                            "value": [[
                                text("field", "type"),
                                text("operator", "is"),
                                text("value", "wall")
                            ]]
                        }
                    ]
                }]]),
            ),
            call(
                "createSavedView",
                json!([{ "viewId": "view-001", "name": "Umbau", "scale": 50.0 }]),
            ),
            call("modelCommit", json!(["Start", ""])),
            call("openSavedView", json!([id])),
            own("renovationFilter", hides_existing.clone()),
            draw_with(id, combination("renovationFilter", "renovation-filter-002")),
            use_own(id, "renovationFilter"),
            use_own(id, "renovationFilter"),
            use_own(id, "layer"),
            use_own("view-001", "renovationFilter"),
            own(
                "renovationFilter",
                json!([[
                    { "key": "new.visible", "value": false },
                    { "key": "demolish.visible", "value": true }
                ]]),
            ),
            own("renovationFilter", json!([])),
            own("renovationFilter", json!([[text("name", "Bad")]])),
            own(
                "renovationFilter",
                json!([[{ "key": "height", "value": 3.0 }]]),
            ),
            call("saveSavedView", json!([id])),
            call("duplicateSavedView", json!([id])),
            call(
                "createSavedView",
                json!([{
                    "viewId": "view-001",
                    "name": "Abbruch",
                    "scale": 100.0,
                    "ownOf": id
                }]),
            ),
            save_as("renovationFilter", &[" "]),
            save_as("renovationFilter", &["Nur Abbruch"]),
            save_as("renovationFilter", &["Nur Abbruch"]),
            use_own(id, "overrideRule"),
            save_as("overrideRule", &[]),
            own(
                "overrideRule",
                json!([[
                    text("name", "Rot"),
                    text("criteriaSetRef", "criteria-001"),
                    text("color", "#ff0000")
                ]]),
            ),
            save_as("overrideRule", &["Wände rot"]),
            call("workingChanges", json!([])),
            call("undo", json!([])),
            call("undo", json!([])),
            call("undo", json!([])),
        ],
    );
}

/// The mock shows each open Saved View with its Layer Combination like the backend (#599).
#[test]
fn the_mock_shows_each_open_saved_view_by_its_layer_combination() {
    let row = |layer: &str, visible: bool, wireframe: bool, group: f64| {
        json!([
            { "key": "layerRef", "value": layer },
            { "key": "visible", "value": visible },
            { "key": "locked", "value": false },
            { "key": "wireframe", "value": wireframe },
            { "key": "intersectionGroup", "value": group }
        ])
    };
    let combination = |name: &str, facing: Value| {
        json!({
            "action": "create",
            "kind": "layerCombination",
            "settings": [
                { "key": "name", "value": name },
                { "key": "layers", "value": [row("layer-001", true, false, 1.0), facing] }
            ]
        })
    };
    let on_layer_002 = |mut wall: Value| {
        let parameters = wall["parameters"].as_array_mut().expect("a list");
        parameters.push(json!({ "key": "layerRef", "value": "layer-002" }));
        wall
    };
    let create = |name: &str, combinations: Value| {
        call(
            "createSavedView",
            json!([{ "viewId": "view-001", "name": name, "scale": 50.0, "combinations": combinations }]),
        )
    };
    let set = |id: &str, combination: &str| {
        call(
            "changeSavedView",
            json!([id, [{ "setting": "combination", "kind": "layerCombination", "id": combination }]]),
        )
    };
    let compare = |saved_view: Value| {
        call(
            "compareScene",
            json!(["storey-ground", last_commit(), null, saved_view]),
        )
    };
    check_parity(
        "saved-view-layer-kombination",
        "Layer-Kombination in der Saved View (#599): zwei Wände auf zwei Layern mit einer Ecke; „Tragwerk“ blendet den zweiten Layer aus, „Getrennt“ zeigt ihn in Verschneidungsgruppe 0. Umbau zeigt „Tragwerk“, Übersicht erst die Layer des Projekts, dann „Getrennt“, eine unbekannte ist abgelehnt; der Grundriss des Geschosses bleibt. Vergleich und Grundriss von main lassen weg, was die Saved View ausblendet, eine unbekannte Saved View ist ein Fehler. Eine geänderte Kombination ändert die Saved View, ohne sie gelten die Layer des Projekts mit einer Warnung; Rückgängig.",
        &[
            call(
                "changeCadAttributes",
                json!([[{
                    "action": "create",
                    "kind": "layer",
                    "settings": [
                        { "key": "name", "value": "Vorsatzschale" },
                        { "key": "visible", "value": true }
                    ]
                }]]),
            ),
            call("createWall", json!([wall([0.0, 0.0], [4.0, 0.0])])),
            call(
                "createWall",
                json!([on_layer_002(connected(
                    wall([4.0, 0.0], [4.0, 3.0]),
                    json!({ "start": [{ "wallId": "wall-001", "end": "end" }], "end": [] }),
                ))]),
            ),
            call(
                "changeCadAttributes",
                json!([[
                    combination("Tragwerk", row("layer-002", false, false, 1.0)),
                    combination("Getrennt", row("layer-002", true, true, 0.0))
                ]]),
            ),
            create(
                "Umbau",
                json!([{ "kind": "layerCombination", "id": "layer-combination-001" }]),
            ),
            create("Übersicht", json!([])),
            call("modelCommit", json!(["Start", ""])),
            call("openSavedView", json!(["saved-view-001"])),
            call("openSavedView", json!(["saved-view-002"])),
            set("saved-view-002", "layer-combination-002"),
            set("saved-view-002", "layer-combination-009"),
            call(
                "changeObjectParameters",
                json!([["wall-001", "wall-002"], [{ "key": "height", "value": 3.0 }]]),
            ),
            compare(json!("saved-view-001")),
            compare(json!("saved-view-002")),
            compare(Value::Null),
            compare(json!("saved-view-009")),
            call(
                "branchScene",
                json!(["main", "storey-ground", "saved-view-001"]),
            ),
            call(
                "branchScene",
                json!(["main", "storey-ground", "saved-view-009"]),
            ),
            call(
                "changeCadAttributes",
                json!([[{
                    "action": "change",
                    "id": "layer-combination-001",
                    "settings": [{
                        "key": "layers",
                        "value": [
                            row("layer-001", false, false, 1.0),
                            row("layer-002", true, false, 1.0)
                        ]
                    }]
                }]]),
            ),
            call(
                "changeCadAttributes",
                json!([[{ "action": "delete", "id": "layer-combination-001" }]]),
            ),
            call("undo", json!([])),
        ],
    );
}

#[test]
fn saved_view_umbenennen_duplizieren_loeschen() {
    let rename = |id: &str, name: &str| call("renameSavedView", json!([id, name]));
    let duplicate = |id: &str| call("duplicateSavedView", json!([id]));
    let delete = |id: &str| call("deleteSavedView", json!([id]));
    check_parity(
        "saved-view-umbenennen-duplizieren-loeschen",
        "Saved View umbenennen, duplizieren und löschen (#582): Saved View und Model Commit; eine View, ein leerer und der gleiche Name abgelehnt; umbenannt mit etwas Ungespeichertem, das bleibt; zwei Kopien mit eigener ID und eigenem Namen, wie gespeichert; gelöscht, Rückgängig bringt sie wie gespeichert zurück; die nächste Kopie bekommt eine neue Nummer.",
        &[
            call(
                "createSavedView",
                json!([{ "viewId": "view-001", "name": "Umbau", "scale": 50.0 }]),
            ),
            call("modelCommit", json!(["Start", ""])),
            rename("view-001", "Bad"),
            rename("saved-view-001", "  "),
            rename("saved-view-001", "Umbau"),
            duplicate("view-001"),
            delete("view-001"),
            call(
                "changeSavedView",
                json!(["saved-view-001", [{ "setting": "scale", "value": 20.0 }]]),
            ),
            rename("saved-view-001", "Bad"),
            duplicate("saved-view-001"),
            duplicate("saved-view-002"),
            call("workingChanges", json!([])),
            delete("saved-view-001"),
            delete("saved-view-003"),
            call("workingChanges", json!([])),
            call("undo", json!([])),
            call("undo", json!([])),
            call("redo", json!([])),
            duplicate("saved-view-002"),
        ],
    );
}

#[test]
fn view_overrides() {
    let text = |key: &str, value: &str| json!({ "key": key, "value": value });
    // The state after a change, and how the plans draw it.
    let drawn = || draw_with("view-001", json!({ "setting": "overrideRules", "ids": [] }));
    check_parity(
        "view-overrides",
        "View Overrides (#591): zwei Wände, die erste rot und gestrichelt, dann mit Stift und \
         ausgeblendet; Geometrie, eine unbekannte View und keine Farbe werden abgelehnt; die \
         gelöschte Wand nimmt ihre Darstellung im selben Schritt mit; ein Zurücksetzen; im Merge \
         ein Eintrag je View Override.",
        &[
            call("createWall", json!([wall([0.0, 0.0], [4.0, 0.0])])),
            call("createWall", json!([wall([0.0, 3.0], [4.0, 3.0])])),
            call("modelCommit", json!(["Zwei Wände", ""])),
            call(
                "setViewOverride",
                json!([
                    "view-001",
                    ["wall-001"],
                    [
                        text("lineTypeRef", "line-type-002"),
                        text("color", "#ff0000")
                    ]
                ]),
            ),
            drawn(),
            call("workingChanges", json!([])),
            call(
                "setViewOverride",
                json!([
                    "view-001",
                    ["wall-001", "wall-002"],
                    [{ "key": "pen", "value": 2 }, { "key": "color", "value": null }]
                ]),
            ),
            drawn(),
            call(
                "setViewOverride",
                json!(["view-001", ["wall-001"], [text("visibility", "hidden")]]),
            ),
            call(
                "setViewOverride",
                json!(["view-001", ["wall-001"], [{ "key": "offset", "value": 0.1 }]]),
            ),
            call(
                "setViewOverride",
                json!(["view-009", ["wall-001"], [text("color", "#ff0000")]]),
            ),
            call(
                "setViewOverride",
                json!(["view-001", ["wall-002"], [text("color", "rot")]]),
            ),
            call("deleteObjects", json!([["wall-001"]])),
            call("undo", json!([])),
            call("resetViewOverrides", json!(["view-001", ["wall-001"]])),
            call("resetViewOverrides", json!(["view-001", ["wall-009"]])),
            call("modelCommit", json!(["Stift", ""])),
            call("createBranch", json!(["variante"])),
            call(
                "setViewOverride",
                json!(["view-001", ["wall-001"], [text("fill", "#eeeeee")]]),
            ),
            call("resetViewOverrides", json!(["view-001", ["override-002"]])),
            call("modelCommit", json!(["Füllung", ""])),
            call("switchBranch", json!(["main"])),
            call("mergeStart", json!(["variante"])),
            call("mergeTakeAllWithoutConflict", json!([])),
            call("mergeFinish", json!([])),
            drawn(),
        ],
    );
}

/// Three Storeys, 2.8 m each: `storey-ground`, `storey-001` and `storey-002`, for the stairs.
fn three_storeys() -> (String, serde_json::Value) {
    call(
        "changeStoreys",
        json!([[
            { "id": "storey-ground", "name": "Erdgeschoss", "elevation": 0.0, "height": 2.8 },
            { "id": null, "name": "Obergeschoss", "elevation": 2.8, "height": 2.8 },
            { "id": null, "name": "Dachgeschoss", "elevation": 5.6, "height": 2.8 }
        ]]),
    )
}

/// „Treppe anlegen“ from the ground Storey up to `top` along `line` with `parameters` (#604).
fn stair(
    top: &str,
    line: &[[f64; 2]],
    parameters: serde_json::Value,
) -> (String, serde_json::Value) {
    call(
        "createStair",
        json!([{
            "baseStorey": "storey-ground",
            "topStorey": top,
            "walkingLine": line,
            "parameters": parameters,
        }]),
    )
}

/// The values of `stair-…`, `number` of the counter.
fn stair_values(number: u32) -> (String, serde_json::Value) {
    call("objectParameters", json!([[format!("stair-{number:03}")]]))
}

/// „Einstellungen ändern“ of `stair-001`.
fn change_stair(settings: serde_json::Value) -> (String, serde_json::Value) {
    call("changeObjectParameters", json!([["stair-001"], settings]))
}

const STRAIGHT_STAIR: [[f64; 2]; 2] = [[1.0, 2.0], [5.2, 2.0]];

/// „Lauflinie bearbeiten“ of the object `id` with `operation` (#610).
fn edit_walking_line(id: &str, operation: serde_json::Value) -> (String, serde_json::Value) {
    call(
        "editWalkingLine",
        json!([{ "stairId": id, "operation": operation }]),
    )
}

/// „Detail fördern“ of the detail `part` of `window`.
fn promote(window: &str, part: &str) -> (String, serde_json::Value) {
    call("promotePart", json!([{ "entityId": window, "part": part }]))
}

/// „Einstellungen ändern“ of `ids` by one value.
fn set(
    ids: &[&str],
    key: &str,
    value: impl Into<serde_json::Value>,
) -> (String, serde_json::Value) {
    call(
        "changeObjectParameters",
        json!([ids, [{ "key": key, "value": value.into() }]]),
    )
}

/// `wall-001` 8 m long and in it `window-001` with an inner sill.
fn wall_with_sill() -> [(String, serde_json::Value); 2] {
    let mut with_sill = window("wall-001", 2.0, "center", "left");
    with_sill["parameters"]
        .as_array_mut()
        .expect("the parameters are a list")
        .push(json!({ "key": "sillInterior", "value": true }));
    [
        call("createWall", json!([wall([0.0, 0.0], [8.0, 0.0])])),
        call("createWindow", json!([with_sill])),
    ]
}

/// Two Freiformen on the ground floor.
fn two_freeforms() -> [serde_json::Value; 2] {
    freeforms(["freeform-001", "freeform-002"])
}

/// The Freiformen `ids` on the ground floor.
fn freeforms<const N: usize>(ids: [&str; N]) -> [serde_json::Value; N] {
    ids.map(|id| {
        json!({
            "id": id,
            "objectType": "freeform",
            "layerRef": "layer-001",
            "storeyId": "storey-ground",
        })
    })
}

fn into(id: &str, host: &str) -> (String, serde_json::Value) {
    call(
        "moveIntoBlock",
        json!([{ "entityIds": [id], "hostRef": host }]),
    )
}

#[test]
fn treppe_lauflinie() {
    let insert = |segment: u32, point: [f64; 2]| {
        edit_walking_line(
            "stair-001",
            json!({ "kind": "insertPoint", "segment": segment, "point": point }),
        )
    };
    let move_point = |index: u32, to: [f64; 2]| {
        edit_walking_line(
            "stair-001",
            json!({ "kind": "movePoint", "index": index, "to": to }),
        )
    };
    let delete = |index: u32| {
        edit_walking_line(
            "stair-001",
            json!({ "kind": "deletePoint", "index": index }),
        )
    };
    check_parity(
        "treppe-lauflinie",
        "„Lauflinie bearbeiten“ (#610): Knick einfügen, Punkte verschieben, bis die Treppe um eine \
         Ecke führt, Breite ändern bei liegender Lauflinie; ungültig: ein Punkt und ein Stück, die \
         es nicht gibt, eine Wand; blockiert: zurück auf sich selbst, zwei gleiche Punkte, kein \
         Platz für das Podest. Dann den Knick und den Antritt löschen, die letzten zwei Punkte \
         bleiben; Rückgängig und Wiederholen, auf einem gesperrten Layer blockiert.",
        &[
            three_storeys(),
            call("createWall", json!([wall([0.0, 9.0], [4.0, 9.0])])),
            stair("storey-001", &STRAIGHT_STAIR, json!([])),
            insert(0, [3.5, 2.0]),
            stair_values(1),
            move_point(2, [3.5, 5.0]),
            stair_values(1),
            change_stair(json!([{ "key": "width", "value": 1.2 }])),
            stair_values(1),
            move_point(3, [0.0, 0.0]),
            delete(3),
            insert(2, [0.0, 0.0]),
            edit_walking_line("wall-001", json!({ "kind": "deletePoint", "index": 0 })),
            edit_walking_line("stair-009", json!({ "kind": "deletePoint", "index": 0 })),
            move_point(2, [2.0, 2.0]),
            move_point(1, [1.0, 2.0]),
            insert(0, [1.2, 2.2]),
            insert(1, [3.5, 6.0]),
            delete(1),
            insert(0, [2.0, 3.0]),
            delete(0),
            delete(0),
            delete(1),
            stair_values(1),
            call("undo", json!([])),
            call("redo", json!([])),
            call(
                "changeCadAttributes",
                json!([
                    [{
                        "action": "change",
                        "id": "layer-001",
                        "settings": [{ "key": "locked", "value": true }],
                    }],
                    "Layer sperren",
                ]),
            ),
            move_point(1, [6.0, 6.0]),
        ],
    );
}

#[test]
fn treppe_anlegen() {
    check_parity(
        "treppe-anlegen",
        "„Treppe anlegen“ (#604): gerade, mit einem Podest an der Ecke, um zwei Ecken (die Podeste \
         zu kurz auseinander werden eines) nach der Schrittmaßregel, jede mit ihren berechneten \
         Werten; dann blockiert: ein Punkt, gleiches und fehlendes oberes Geschoss, ein Lauf ohne \
         Platz für sein Podest, eine Lauflinie zurück auf sich selbst, eine Spindel ohne \
         Platz für ihre Säule; ungültig: unbekannt, berechnet, ohne Wirkung, null als Breite. Dann \
         Rückgängig und Wiederholen.",
        &[
            three_storeys(),
            stair("storey-001", &STRAIGHT_STAIR, json!([])),
            stair_values(1),
            stair(
                "storey-001",
                &[[0.0, 5.0], [2.5, 5.0], [2.5, 8.0]],
                json!([
                    { "key": "width", "value": 1.2 },
                    { "key": "walkingLineSide", "value": "left" },
                    { "key": "construction", "value": "stringer" },
                    { "key": "stringer.side", "value": "right" },
                    { "key": "renovationStatus", "value": "existing" }
                ]),
            ),
            stair_values(2),
            stair(
                "storey-002",
                &[[10.0, 0.0], [14.0, 0.0], [14.0, 1.2], [10.0, 1.2]],
                json!([{ "key": "riserMode", "value": "stepRule" }]),
            ),
            stair_values(3),
            stair("storey-001", &[[1.0, 2.0]], json!([])),
            stair("storey-ground", &STRAIGHT_STAIR, json!([])),
            stair("storey-099", &STRAIGHT_STAIR, json!([])),
            stair(
                "storey-001",
                &[[0.0, 0.0], [0.4, 0.0], [0.4, 4.0]],
                json!([]),
            ),
            stair(
                "storey-001",
                &[[0.0, 0.0], [4.0, 0.0], [1.0, 0.0]],
                json!([]),
            ),
            stair(
                "storey-001",
                &[[1.0, 2.0], [1.0, 2.5]],
                json!([{ "key": "form", "value": "spiral" }]),
            ),
            stair(
                "storey-001",
                &STRAIGHT_STAIR,
                json!([{ "key": "height", "value": 3.0 }]),
            ),
            stair(
                "storey-001",
                &STRAIGHT_STAIR,
                json!([{ "key": "riserCount", "value": 15.0 }]),
            ),
            stair(
                "storey-001",
                &STRAIGHT_STAIR,
                json!([{ "key": "stringer.height", "value": 0.4 }]),
            ),
            stair(
                "storey-001",
                &STRAIGHT_STAIR,
                json!([{ "key": "width", "value": 0.0 }]),
            ),
            call("undo", json!([])),
            call("redo", json!([])),
        ],
    );
}

#[test]
fn treppe_in_views() {
    let text = |key: &str, value: &str| json!({ "key": key, "value": value });
    let status = |value: &str| {
        json!([
            text("renovationStatus", value),
            { "key": "handrail.enabled", "value": true },
            { "key": "plan.numbers", "value": true },
        ])
    };
    let filter = |id: &str| draw_with("view-001", combination("renovationFilter", id));
    check_parity(
        "treppe-in-views",
        "Die Treppe in den Views (M24): eine auf Abbruch und eine neue, mit „Alle · Graustufen“ \
         (Abbruch gestrichelt bis zur Bruchlinie), ohne Abbruch, mit „Übersicht“ ohne Handlauf \
         und Stufennummern, als „Nur Linien“, mit Stift, Farbe und Linientyp als View Override, \
         dann ausgeblendet; die gelöschte Treppe nimmt ihn mit.",
        &[
            three_storeys(),
            stair("storey-001", &STRAIGHT_STAIR, status("demolish")),
            stair("storey-001", &[[1.0, 5.0], [5.2, 5.0]], status("new")),
            filter("renovation-filter-004"),
            filter("renovation-filter-002"),
            filter("renovation-filter-001"),
            draw_with(
                "view-001",
                combination("modelViewOptions", "model-view-options-002"),
            ),
            draw_with(
                "view-001",
                json!({ "setting": "style", "value": "wireframe" }),
            ),
            call(
                "setViewOverride",
                json!([
                    "view-001",
                    ["stair-001"],
                    [
                        { "key": "pen", "value": 2 },
                        text("color", "#ff0000"),
                        text("lineTypeRef", "line-type-002"),
                    ],
                ]),
            ),
            filter("renovation-filter-004"),
            call(
                "setViewOverride",
                json!(["view-001", ["stair-001"], [text("visibility", "hidden")]]),
            ),
            filter("renovation-filter-001"),
            call("deleteObjects", json!([["stair-001"]])),
            call("undo", json!([])),
        ],
    );
}

#[test]
fn treppe_voreinstellung_fehlt() {
    check_parity(
        "treppe-voreinstellung-fehlt",
        "„Treppe anlegen“ mit Voreinstellungen, die das Projekt nicht hat (#604): Baustoff der \
         Stufe, des Handlaufs, den sie nicht hat (kein Hinweis), Layer und Linientyp der Kontur; \
         der Hinweis nennt jeden Rückfall.",
        &[
            three_storeys(),
            stair(
                "storey-001",
                &STRAIGHT_STAIR,
                json!([
                    { "key": "tread.materialRef", "value": "material-099" },
                    { "key": "handrail.enabled", "value": false },
                    { "key": "handrail.materialRef", "value": "material-098" },
                    { "key": "layerRef", "value": "layer-099" },
                    { "key": "cutContourLineTypeRef", "value": "line-type-099" }
                ]),
            ),
            stair_values(1),
        ],
    );
}

#[test]
fn treppe_bearbeiten() {
    let transform = |transformation: serde_json::Value, copies: u32| {
        call(
            "transformObjects",
            json!([{
                "entityIds": ["stair-001"],
                "transformation": transformation,
                "copies": copies,
            }]),
        )
    };
    check_parity(
        "treppe-bearbeiten",
        "Eine Treppe bearbeiten (#604): Verschieben, Drehen, Spiegeln (links und rechts tauschen), \
         Erhöhen (nur der Versatz unten), Kopieren, Auf Geschoss kopieren und verschieben \
         (ohne Geschoss für oben gesperrt), zusammen mit einer Wand verschieben, Einstellungen \
         ändern (Breite, Schrittmaß, Auftritt, oberes Geschoss; berechnete und wirkungslose \
         Angaben, ein Wert außerhalb der Grenzen und zu dicke Wangen), Geschosse ändern, Kopieren und Einfügen, Löschen mit einer \
         Wand, Rückgängig und Wiederholen.",
        &[
            three_storeys(),
            stair(
                "storey-001",
                &[[0.0, 0.0], [4.0, 0.0], [4.0, 4.0]],
                json!([
                    { "key": "walkingLineSide", "value": "left" },
                    { "key": "handrail.enabled", "value": true },
                    { "key": "handrail.side", "value": "right" }
                ]),
            ),
            call("moveObjects", json!([["stair-001"], [1.0, 0.5]])),
            transform(
                json!({ "kind": "rotate", "centre": [1.0, 1.0], "angle": 90.0 }),
                0,
            ),
            transform(
                json!({ "kind": "mirror", "axis": [[0.0, 0.0], [0.0, 1.0]] }),
                0,
            ),
            stair_values(1),
            transform(json!({ "kind": "raise", "difference": 0.5 }), 0),
            transform(json!({ "kind": "move", "offset": [6.0, 0.0] }), 2),
            stair_values(3),
            call(
                "moveToStoreys",
                json!([["stair-001"], ["storey-001"], true]),
            ),
            stair_values(4),
            call(
                "moveToStoreys",
                json!([["stair-002"], ["storey-001"], false]),
            ),
            stair_values(2),
            call(
                "moveToStoreys",
                json!([["stair-002"], ["storey-002"], false]),
            ),
            call("createWall", json!([wall([0.0, 9.0], [4.0, 9.0])])),
            call(
                "moveObjects",
                json!([["stair-001", "wall-001"], [0.0, 1.0]]),
            ),
            change_stair(json!([
                { "key": "width", "value": 1.3 },
                { "key": "riserMode", "value": "stepRule" }
            ])),
            change_stair(json!([{ "key": "goingOverride", "value": 0.26 }])),
            stair_values(1),
            change_stair(json!([{ "key": "topStorey", "value": "storey-002" }])),
            stair_values(1),
            change_stair(json!([{ "key": "riserCount", "value": 15.0 }])),
            change_stair(json!([{ "key": "waist.thickness", "value": 0.0 }])),
            change_stair(json!([{ "key": "tread.thickness", "value": 0.3 }])),
            change_stair(json!([{ "key": "riser.thickness", "value": 0.3 }])),
            change_stair(json!([{ "key": "stringer.height", "value": 0.4 }])),
            // Stringers that leave no width for the steps (#607), on one side and on both.
            change_stair(json!([
                { "key": "construction", "value": "stringer" },
                { "key": "stringer.side", "value": "left" },
                { "key": "stringer.thickness", "value": 1.3 }
            ])),
            change_stair(json!([
                { "key": "construction", "value": "stringer" },
                { "key": "stringer.thickness", "value": 0.65 }
            ])),
            change_stair(json!([{ "key": "topStorey", "value": "storey-ground" }])),
            // A higher top Storey gives new risers; one a stair leads to cannot go.
            call(
                "changeStoreys",
                json!([[
                    { "id": "storey-ground", "name": "Erdgeschoss", "elevation": 0.0, "height": 2.8 },
                    { "id": "storey-001", "name": "1. Obergeschoss", "elevation": 2.8, "height": 3.2 },
                    { "id": "storey-002", "name": "2. Obergeschoss", "elevation": 6.0, "height": 2.8 }
                ]]),
            ),
            stair_values(1),
            call(
                "changeStoreys",
                json!([[
                    { "id": "storey-ground", "name": "Erdgeschoss", "elevation": 0.0, "height": 2.8 },
                    { "id": "storey-001", "name": "1. Obergeschoss", "elevation": 2.8, "height": 3.2 }
                ]]),
            ),
            call("copyToClipboard", json!([["stair-001"]])),
            call("pasteFromClipboard", json!(["storey-ground"])),
            stair_values(5),
            call("deleteObjects", json!([["stair-001", "wall-001"]])),
            call("undo", json!([])),
            call("redo", json!([])),
        ],
    );
}

#[test]
fn a_detail_is_promoted_and_taken_back() {
    let list = || call("componentList", json!([]));
    let mut calls = wall_with_sill().to_vec();
    calls.extend([
        call("modelCommit", json!(["Fenster", ""])),
        call("openingDetails", json!(["window-001"])),
        call("openingDetails", json!(["wall-001"])),
        promote("window-001", "frame"),
        list(),
        call("openingDetails", json!(["window-001"])),
        call("workingChanges", json!([])),
        call("modelCommit", json!(["Rahmen gefördert", ""])),
        // The same value at the detail and at its window.
        set(&["part-001"], "frame.depth", 0.09),
        call("workingChanges", json!([])),
        set(&["window-001", "part-001"], "frame.depth", 0.08),
        set(&["part-001"], "description", "Eiche"),
        set(&["part-001"], "glazing.panes", 3),
        set(&["part-001"], "part", "glazing"),
        promote("window-001", "frame"),
        promote("window-001", "sill-exterior"),
        promote("window-001", "leaf"),
        promote("wall-001", "frame"),
        promote("window-001", "sill-interior"),
        set(&["window-001"], "sillInterior", false),
        call("demotePart", json!(["window-001"])),
        call("demotePart", json!(["part-001"])),
        list(),
        call("undo", json!([])),
        call("undo", json!([])),
        // The number of the undone detail is given out.
        promote("window-001", "glazing"),
        call(
            "changeCadAttributes",
            json!([
                [{
                    "action": "change",
                    "id": "layer-001",
                    "settings": [{ "key": "locked", "value": true }],
                }],
                "Layer sperren",
            ]),
        ),
        promote("window-001", "sill-interior"),
        call("demotePart", json!(["part-001"])),
    ]);
    check_parity(
        "detail-foerdern",
        "„Detail fördern“ und „Detail zurücknehmen“ (#647): Der Rahmen von window-001 wird part-001, \
         ein Wert am Detail und am Fenster ist derselbe, und zurückgenommen gehört er wieder dem \
         Fenster. Ein Detail, das das Fenster nicht hat oder schon gefördert ist, ein anderes \
         Bauteil und das Ausschalten einer geförderten Fensterbank sind Fehler; ein gesperrter \
         Layer blockiert.",
        &calls,
    );
}

#[test]
fn treppe_gewendelt_und_spindel() {
    let form = |value: &str| change_stair(json!([{ "key": "form", "value": value }]));
    check_parity(
        "treppe-gewendelt-und-spindel",
        "Gewendelte Stufen und Spindeltreppe (#611): eine L-Treppe mit Podest wird gewendelt, mit \
         ihren berechneten Werten, und als Spindel gesperrt, bis ihr Knick gelöscht ist; dann \
         Drehsinn und Drehwinkel, Spiegeln tauscht den Drehsinn. Gesperrt: ein Stück ohne Platz \
         für die Stufen, zu wenige Steigungen, ein Handlauf an der Säule; ungültig: der Drehwinkel \
         einer Treppe, die keine Spindel ist, und ein unbekannter Drehsinn.",
        &[
            three_storeys(),
            stair(
                "storey-001",
                &[[0.0, 0.0], [2.5, 0.0], [2.5, 2.5]],
                json!([]),
            ),
            change_stair(json!([{ "key": "spiral.angle", "value": 270.0 }])),
            form("winder"),
            stair_values(1),
            form("spiral"),
            edit_walking_line("stair-001", json!({ "kind": "deletePoint", "index": 1 })),
            form("spiral"),
            stair_values(1),
            change_stair(json!([{ "key": "spiral.turn", "value": "up" }])),
            change_stair(json!([
                { "key": "spiral.turn", "value": "right" },
                { "key": "spiral.angle", "value": 270.0 }
            ])),
            stair_values(1),
            change_stair(json!([{ "key": "riserCountOverride", "value": 2.0 }])),
            change_stair(json!([
                { "key": "handrail.enabled", "value": true },
                { "key": "handrail.wallOffset", "value": 0.0 }
            ])),
            call(
                "transformObjects",
                json!([{
                    "entityIds": ["stair-001"],
                    "transformation": { "kind": "mirror", "axis": [[0.0, 0.0], [0.0, 1.0]] },
                    "copies": 0,
                }]),
            ),
            stair_values(1),
            stair(
                "storey-001",
                &[[0.0, 5.0], [0.7, 5.0], [0.7, 9.0]],
                json!([{ "key": "form", "value": "winder" }]),
            ),
            stair(
                "storey-001",
                &[[8.0, 5.0], [8.0, 5.7]],
                json!([
                    { "key": "form", "value": "spiral" },
                    { "key": "construction", "value": "stringer" },
                    { "key": "plan.numbers", "value": true }
                ]),
            ),
            stair_values(2),
        ],
    );
}

#[test]
fn a_deleted_detail_is_taken_back_and_no_id_comes_back() {
    let list = || call("componentList", json!([]));
    let multiply = || {
        call(
            "multiplyOpening",
            json!([{ "entityId": "window-001", "count": 1, "distance": 1.5 }]),
        )
    };
    let delete = |ids: &[&str]| call("deleteObjects", json!([ids]));
    let mut calls = wall_with_sill().to_vec();
    calls.extend([
        promote("window-001", "frame"),
        into("freeform-001", "part-001"),
        into("freeform-002", "freeform-001"),
        call("modelCommit", json!(["Kette", ""])),
        call("demotePart", json!(["part-001"])),
        multiply(),
        list(),
        call("workingChanges", json!([])),
        delete(&["window-002"]),
        multiply(),
        list(),
        call("workingChanges", json!([])),
        delete(&["part-001"]),
        list(),
        call("workingChanges", json!([])),
        promote("window-001", "frame"),
        promote("window-001", "glazing"),
        delete(&["part-005", "part-004"]),
        promote("window-001", "frame"),
        delete(&["window-001"]),
        call("undo", json!([])),
        list(),
        // The Layer of the detail is that of its window.
        call(
            "changeCadAttributes",
            json!([[{
                "action": "create",
                "kind": "layer",
                "settings": [
                    { "key": "name", "value": "Fenster" },
                    { "key": "visible", "value": true },
                ],
            }]]),
        ),
        set(&["window-001"], "layerRef", "layer-002"),
        call(
            "changeCadAttributes",
            json!([
                [{
                    "action": "change",
                    "id": "layer-002",
                    "settings": [{ "key": "locked", "value": true }],
                }],
                "Layer sperren",
            ]),
        ),
        call("createWall", json!([wall([0.0, 4.0], [8.0, 4.0])])),
        into("freeform-005", "part-006"),
        delete(&["part-006"]),
    ]);
    check_parity_with_freeforms(
        "detail-loeschen",
        "Ein gefördertes Detail mit zwei Freiformen ineinander (#647): Zurücknehmen geht nicht, \
         solange etwas darin sitzt; „Öffnung multiplizieren“ nimmt die ganze Kette mit, und nach \
         dem Löschen der Kopie vergibt es keine ID noch einmal. „Löschen“ des Details nimmt es \
         zurück, der Hinweis sagt es; mit seinem Fenster ist es weg.",
        &two_freeforms(),
        &calls,
    );
}

#[test]
fn a_detail_follows_the_type_of_its_window() {
    let of_part = |key: &str| json!([{ "entityId": "part-001", "key": key }]);
    let mut calls = wall_with_sill().to_vec();
    calls.extend([
        call(
            "createWindow",
            json!([window("wall-001", 6.0, "center", "left")]),
        ),
        call(
            "saveAsType",
            json!([{ "entityId": "window-001", "name": "Mit Bank" }]),
        ),
        call(
            "saveAsType",
            json!([{ "entityId": "window-002", "name": "Ohne Bank" }]),
        ),
        promote("window-001", "sill-interior"),
        set(&["part-001"], "sillInterior.thickness", 0.04),
        call("resetToType", of_part("sillInterior.thickness")),
        set(&["part-001"], "sillInterior.thickness", 0.05),
        call("takeIntoType", of_part("sillInterior.thickness")),
        call("takeIntoType", of_part("frame.depth")),
        call("resetToType", of_part("width")),
        set(&["part-001"], "typeRef", serde_json::Value::Null),
        call(
            "saveAsType",
            json!([{ "entityId": "part-001", "name": "Bank" }]),
        ),
        set(&["window-001"], "typeRef", "window-type-005"),
        call("demotePart", json!(["part-001"])),
        set(&["window-001"], "typeRef", "window-type-005"),
    ]);
    check_parity(
        "detail-typ",
        "Ein gefördertes Detail und der Typ seines Fensters (#647): „Auf Typ zurücksetzen“ und \
         „In Typ übernehmen“ gelten für die Werte des Details; ein Typ für das Detail allein und \
         „Als Typ speichern“ verweisen auf das Fenster, ein Typ ohne die geförderte Fensterbank \
         erst nach „Detail zurücknehmen“.",
        &calls,
    );
}

#[test]
fn a_detail_is_found_by_the_layer_and_the_status_of_its_window() {
    let find = |field: &str, value: &str| {
        call(
            "selectByCriteria",
            json!([
                [
                    { "field": "type", "operator": "is", "value": "part" },
                    { "field": field, "operator": "is", "value": value }
                ],
                "storey-ground",
                null
            ]),
        )
    };
    let mut calls = wall_with_sill().to_vec();
    calls.extend([
        promote("window-001", "frame"),
        find("part", "frame"),
        find("part", "glazing"),
        call(
            "changeCadAttributes",
            json!([[{
                "action": "create",
                "kind": "layer",
                "settings": [
                    { "key": "name", "value": "Fenster" },
                    { "key": "visible", "value": true },
                ],
            }]]),
        ),
        find("layer", "layer-002"),
        set(&["window-001"], "layerRef", "layer-002"),
        find("layer", "layer-001"),
        find("layer", "layer-002"),
        find("renovationStatus", "existing"),
        set(&["window-001"], "renovationStatus", "existing"),
        find("renovationStatus", "new"),
        find("renovationStatus", "existing"),
        call(
            "changeCadAttributes",
            json!([
                [{
                    "action": "change",
                    "id": "layer-002",
                    "settings": [{ "key": "locked", "value": true }],
                }],
                "Layer sperren",
            ]),
        ),
        find("part", "frame"),
    ]);
    check_parity(
        "detail-auswaehlen",
        "„Suchen & Auswählen“ findet ein gefördertes Detail nach Layer und Umbau-Status seines \
         Fensters (#650); auf einem gesperrten Layer findet es keines.",
        &calls,
    );
}

#[test]
fn a_door_number_is_given_out_once() {
    let multiply = || {
        call(
            "multiplyOpening",
            json!([{ "entityId": "door-001", "count": 1, "distance": 1.5 }]),
        )
    };
    let create = || call("createDoor", json!([door("wall-001", 6.0, "left", "left")]));
    let delete = |id: &str| call("deleteObjects", json!([[id]]));
    check_parity(
        "tuer-nummern",
        "Die Nummer einer gelöschten Tür kommt nicht wieder (Review M7), weder beim Anlegen noch \
         beim Multiplizieren und beim Kopieren ihrer Wand, auch nicht nach „Rückgängig“.",
        &[
            call("createWall", json!([wall([0.0, 0.0], [8.0, 0.0])])),
            call("createDoor", json!([door("wall-001", 1.0, "left", "left")])),
            multiply(),
            delete("door-002"),
            multiply(),
            delete("door-003"),
            create(),
            delete("door-004"),
            call("undo", json!([])),
            delete("door-004"),
            mirror(&["wall-001"], 9.0, 1),
            create(),
        ],
    );
}

#[test]
fn a_freeform_that_stands_alone_is_copied() {
    let list = || call("componentList", json!([]));
    let copy = |ids: &[&str]| call("copyToClipboard", json!([ids]));
    let paste = || call("pasteFromClipboard", json!(["storey-ground"]));
    check_parity_with_freeforms(
        "freiform-kopieren",
        "„Kopieren“ und „Einfügen“ einer Freiform, die allein steht, mit dem, was in ihr sitzt \
         (Review M7), auch zusammen mit einer Wand; eine, die in einem Bauteil sitzt, geht nur \
         mit ihrem Host.",
        &two_freeforms(),
        &[
            copy(&["freeform-001"]),
            paste(),
            list(),
            into("freeform-002", "freeform-001"),
            copy(&["freeform-002"]),
            copy(&["freeform-001", "freeform-002"]),
            call("deleteObjects", json!([["freeform-001"]])),
            paste(),
            list(),
            call("createWall", json!([wall([0.0, 0.0], [4.0, 0.0])])),
            copy(&["wall-001", "freeform-003"]),
            paste(),
            list(),
            copy(&["freeform-009"]),
            call("undo", json!([])),
            list(),
        ],
    );
}

#[test]
fn a_stair_takes_a_freeform_in_and_along() {
    let list = || call("componentList", json!([]));
    let paste = || call("pasteFromClipboard", json!(["storey-ground"]));
    let delete = |ids: &[&str]| call("deleteObjects", json!([ids]));
    check_parity_with_freeforms(
        "treppe-als-host",
        "Eine Treppe als Host (#603, Review M7): Eine Freiform kommt hinein und wieder heraus, \
         geht beim Kopieren und Einfügen mit und nur mit der Treppe; die Nummern dessen, was mit \
         der Treppe gelöscht wird, kommen nicht wieder, auch zusammen mit einer Wand.",
        &two_freeforms(),
        &[
            three_storeys(),
            stair("storey-001", &STRAIGHT_STAIR, json!([])),
            into("freeform-002", "stair-001"),
            call(
                "moveIntoBlock",
                json!([{ "entityIds": ["freeform-002"], "hostRef": null }]),
            ),
            list(),
            into("freeform-002", "stair-001"),
            call("copyToClipboard", json!([["freeform-002"]])),
            call("copyToClipboard", json!([["stair-001", "freeform-002"]])),
            paste(),
            list(),
            delete(&["stair-002"]),
            paste(),
            list(),
            call("createWall", json!([wall([0.0, 9.0], [4.0, 9.0])])),
            into("freeform-004", "wall-001"),
            delete(&["stair-003", "wall-001"]),
            paste(),
            list(),
            call("undo", json!([])),
            list(),
        ],
    );
}

#[test]
fn copies_of_different_kinds_are_numbered_in_the_order_of_the_selection() {
    let list = || call("componentList", json!([]));
    let transform = |transformation: serde_json::Value, copies: u32| {
        call(
            "transformObjects",
            json!([{
                "entityIds": ["stair-001", "wall-001"],
                "transformation": transformation,
                "copies": copies,
            }]),
        )
    };
    let mut calls = vec![
        three_storeys(),
        stair("storey-001", &STRAIGHT_STAIR, json!([])),
    ];
    calls.extend(wall_with_sill());
    calls.extend([
        promote("window-001", "frame"),
        into("freeform-001", "stair-001"),
        into("freeform-003", "wall-001"),
        call(
            "copyToClipboard",
            json!([["freeform-002", "stair-001", "wall-001"]]),
        ),
        call("pasteFromClipboard", json!(["storey-ground"])),
        list(),
        // What sits in a component listed drops out.
        call(
            "moveToStoreys",
            json!([
                ["stair-001", "freeform-001", "freeform-002", "wall-001"],
                ["storey-ground", "storey-001"],
                true
            ]),
        ),
        list(),
        transform(json!({ "kind": "move", "offset": [0.0, 12.0] }), 2),
        list(),
        mirror(&["stair-001", "wall-001"], 20.0, 1),
        // The sill of the window comes above the cut plane, so the wall is whole in the plan.
        transform(json!({ "kind": "raise", "difference": 0.5 }), 1),
        list(),
    ]);
    check_parity_with_freeforms(
        "kopieren-gemischt",
        "Kopien verschiedener Bauteile (#572): Eine Treppe und eine Wand, in beiden eine \
         Freiform, und eine Freiform, die allein steht, bekommen ihre Nummern in der \
         Reihenfolge der Auswahl, beim Einfügen, beim Kopieren auf Geschosse und bei den Kopien \
         von „Transformieren“.",
        &freeforms(["freeform-001", "freeform-002", "freeform-003"]),
        &calls,
    );
}

#[test]
fn a_copy_keeps_the_values_of_its_original() {
    let values = |id: &str| call("objectParameters", json!([[id]]));
    let raise = |ids: &[&str], difference: f64, copies: u32| {
        call(
            "transformObjects",
            json!([{
                "entityIds": ids,
                "transformation": { "kind": "raise", "difference": difference },
                "copies": copies,
            }]),
        )
    };
    let both = ["wall-001", "slab-001"];
    let to_storey = |storey: &str| call("moveToStoreys", json!([["wall-001"], [storey], true]));
    let mut calls = vec![three_storeys()];
    calls.extend(wall_with_sill());
    calls.extend([
        call(
            "createSlab",
            json!([slab(&[[0.0, 0.0], [8.0, 0.0], [8.0, 5.0], [0.0, 5.0]])]),
        ),
        set(&["wall-001"], "description", "Außen"),
        set(&["wall-001"], "baseOffset", 0.1),
        set(&["slab-001"], "description", "Boden"),
        set(&["slab-001"], "baseOffset", 0.1),
        set(&["wall-001"], "sideSurfaces.start", "surface-001"),
        call("copyToClipboard", json!([both])),
        call("pasteFromClipboard", json!(["storey-001"])),
        values("wall-002"),
        values("slab-002"),
        // Twice as high the second time.
        raise(&both, 0.5, 2),
        values("wall-004"),
        values("slab-004"),
        // The lintel of the window comes below the cut plane.
        raise(&["wall-001"], -1.3, 1),
        values("wall-005"),
        mirror(&["wall-001"], 20.0, 1),
        values("wall-006"),
        mirror(&["wall-001"], 20.0, 0),
        values("wall-001"),
        set(&["wall-001"], "topStorey", "storey-001"),
        to_storey("storey-001"),
        values("wall-007"),
        to_storey("storey-002"),
        // Onto a Storey that has no slab yet.
        call(
            "moveToStoreys",
            json!([["slab-001"], ["storey-002"], false]),
        ),
        values("slab-001"),
    ]);
    check_parity(
        "kopien-werte",
        "Eine Kopie hat die Werte ihres Originals (#572): Beschreibung, Versatz und Oberflächen \
         von Wand und Decke beim Einfügen, Erhöhen, Spiegeln und Kopieren auf ein Geschoss; das \
         obere Geschoss geht mit. Liegt ein Fenster ganz über oder unter der Schnittebene, läuft \
         die Wand im Grundriss durch.",
        &calls,
    );
}

#[test]
fn a_storey_with_components_on_it_stays() {
    let ground = json!({
        "id": "storey-ground", "name": "Erdgeschoss", "elevation": 0.0, "height": 3.0
    });
    let upper = |id: serde_json::Value| json!({ "id": id, "name": "Obergeschoss", "elevation": 3.0, "height": 3.0 });
    check_parity_with_freeforms(
        "geschoss-mit-bauteilen",
        "Ein Geschoss, auf dem Bauteile stehen, lässt sich nicht löschen (#654): Jeder Block \
         darauf ist ein Fehler, der ihn nennt, was in ihm sitzt nicht.",
        &two_freeforms(),
        &[
            call(
                "changeStoreys",
                json!([[ground.clone(), upper(serde_json::Value::Null)]]),
            ),
            call("createWall", json!([wall([0.0, 0.0], [6.0, 0.0])])),
            call("createWall", json!([wall([0.0, 5.0], [6.0, 5.0])])),
            call("createDoor", json!([door("wall-001", 2.0, "left", "left")])),
            call(
                "createSlab",
                json!([slab(&[[0.0, 0.0], [6.0, 0.0], [6.0, 5.0], [0.0, 5.0]])]),
            ),
            into("freeform-002", "wall-001"),
            stair("storey-001", &STRAIGHT_STAIR, json!([])),
            call("changeStoreys", json!([[upper(json!("storey-001"))]])),
            call(
                "changeStoreys",
                json!([[ground.clone(), { "id": "storey-001", "name": " ", "elevation": 3.0, "height": 3.0 }]]),
            ),
            call("changeStoreys", json!([[ground]])),
        ],
    );
}

#[test]
fn a_detail_goes_along_with_its_wall() {
    let list = || call("componentList", json!([]));
    let values = |id: &str| call("objectParameters", json!([[id]]));
    let on_storey =
        |ids: &[&str], copy: bool| call("moveToStoreys", json!([ids, ["storey-001"], copy]));
    let mut calls = vec![call(
        "changeStoreys",
        json!([[
            { "id": "storey-ground", "name": "Erdgeschoss", "elevation": 0.0, "height": 3.0 },
            { "id": null, "name": "Obergeschoss", "elevation": 3.0, "height": 3.0 }
        ]]),
    )];
    calls.extend(wall_with_sill());
    calls.extend([
        call(
            "changeObjectParameters",
            json!([
                ["window-001"],
                [
                    { "key": "frame.sides", "value": "perSide" },
                    { "key": "frame.widths.left", "value": 0.12 },
                ]
            ]),
        ),
        promote("window-001", "frame"),
        set(&["part-001"], "description", "Eiche"),
        into("freeform-001", "part-001"),
        call("modelCommit", json!(["Rahmen gefördert", ""])),
        mirror(&["wall-001"], 9.0, 0),
        values("part-001"),
        call("workingChanges", json!([])),
        mirror(&["wall-001"], 9.0, 0),
        call("workingChanges", json!([])),
        mirror(&["wall-001"], 9.0, 1),
        values("part-002"),
        on_storey(&["wall-001", "part-001"], true),
        list(),
        call("copyToClipboard", json!([["wall-001"]])),
        call("pasteFromClipboard", json!(["storey-001"])),
        on_storey(&["wall-001"], false),
        values("part-004"),
        list(),
        call("workingChanges", json!([])),
    ]);
    check_parity_with_freeforms(
        "detail-kopieren",
        "Ein gefördertes Detail mit einer Freiform darin geht mit seiner Wand (#647): „Spiegeln“ \
         tauscht die Rahmenbreiten am Detail, zweimal gibt den Anfang; die gespiegelte Kopie, \
         „Auf Geschoss kopieren“ und „Einfügen“ geben jedem Bauteil der Kette eine neue ID, und \
         „Auf Geschoss verschieben“ nimmt die Kette mit.",
        &two_freeforms(),
        &calls,
    );
}

/// The Branch ID of the first detail promoted on the branch `variante`.
const PART_ON_VARIANTE: &str = "part~VA-m23ynw";

#[test]
fn a_promoted_detail_in_the_merge() {
    let mut calls = wall_with_sill().to_vec();
    let commit = |name: &str| call("modelCommit", json!([name, ""]));
    let list = || call("componentList", json!([]));
    calls.extend([
        commit("Fenster"),
        call("createBranch", json!(["variante"])),
        promote("window-001", "frame"),
        into("freeform-001", PART_ON_VARIANTE),
        set(&[PART_ON_VARIANTE], "frame.depth", 0.09),
        commit("Rahmen gefördert"),
        // Here only a value of the same frame: a contradiction at the detail.
        call("switchBranch", json!(["main"])),
        set(&["window-001"], "frame.depth", 0.11),
        commit("Rahmen tiefer"),
        call("mergeStart", json!(["variante"])),
        call("mergeKeepAll", json!([])),
        call("mergeTakeAllWithoutConflict", json!([])),
        call(
            "mergeAnswer",
            json!([
                format!("new:{PART_ON_VARIANTE}|parameters.frame.depth"),
                "incoming"
            ]),
        ),
        call("mergeFinish", json!([])),
        list(),
        call("objectParameters", json!([["part-001"]])),
        // Taken back there, changed here: one question.
        call("createBranch", json!(["zurueck"])),
        into("freeform-001", "wall-001"),
        call("demotePart", json!(["part-001"])),
        commit("Zurückgenommen"),
        call("switchBranch", json!(["main"])),
        set(&["window-001"], "frame.depth", 0.1),
        commit("Rahmen flacher"),
        call("mergeStart", json!(["zurueck"])),
        call("mergeKeepAll", json!([])),
        call("mergeTakeAllWithoutConflict", json!([])),
        call("mergeAnswer", json!(["del:part-001", "take"])),
        call("mergeFinish", json!([])),
        list(),
    ]);
    check_parity_with_freeforms(
        "detail-merge",
        "Geförderte Details im Merge (#647): variante fördert den Rahmen und ändert seine Tiefe, \
         main ändert sie am Fenster, das ist ein Widerspruch am Detail; danach nimmt zurueck das \
         Detail zurück, während main es ändert, das ist eine Frage.",
        &two_freeforms(),
        &calls,
    );
}

#[test]
fn a_detail_both_branches_promoted_is_one() {
    let mut calls = wall_with_sill().to_vec();
    let commit = |name: &str| call("modelCommit", json!([name, ""]));
    calls.extend([
        commit("Fenster"),
        call("createBranch", json!(["variante"])),
        promote("window-001", "frame"),
        into("freeform-001", PART_ON_VARIANTE),
        commit("Rahmen gefördert"),
        call("switchBranch", json!(["main"])),
        promote("window-001", "glazing"),
        promote("window-001", "frame"),
        into("freeform-002", "part-002"),
        commit("Verglasung und Rahmen gefördert"),
        call("mergeStart", json!(["variante"])),
        call("mergeKeepAll", json!([])),
        call("mergeTakeAllWithoutConflict", json!([])),
        call("mergeFinish", json!([])),
        call("componentList", json!([])),
        promote("window-001", "sill-interior"),
    ]);
    check_parity_with_freeforms(
        "detail-merge-beide",
        "Beide Seiten haben den Rahmen gefördert, je mit einer Freiform darin (#647): Nach dem \
         Merge ist es ein Detail mit einer ID, in dem beide Freiformen sitzen, und die eigene \
         Verglasung von main rückt auf die nächste freie Nummer.",
        &two_freeforms(),
        &calls,
    );
}
