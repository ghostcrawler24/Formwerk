# Rezept: neues Werkzeug, neue Bauteilart

Checkliste der Regel *Werkzeug-Muster* in [`docs/plan.md`](../plan.md#regeln). Zwei Wege:

- **Art mit Werkzeug** (Dach, Treppe, Raum …): alle Schritte 1 bis 12 in dieser Reihenfolge. Jeder Schritt baut auf dem vorigen auf und ist fertig, wenn sein Test grün ist.
- **Art ohne Werkzeug** (wie die Freiform bis M11): nur der [kurze Weg](#kurzer-weg-art-ohne-werkzeug).

`<art>` ist der Text der Art im Record (`door`), `<Art>` ihr Name im Code (`Door`). Das Vorbild ist die **Tür**, wo nichts anderes steht; für ein Bauteil mit Umriss die **Decke**. Befehle und erzeugte Dateien: [Bauen und Testen](../../.claude/skills/fw-implement/build.md).

## Schritte

### 1. Modul der Art

- **Stelle:** neues Modul `crates/project-kernel/src/component/<art>` mit `impl ComponentModule`. Die Schnittstelle steht mit einer Erklärung je Methode in `crates/project-kernel/src/component/mod.rs`. Pflicht sind `kind`, `id_prefix` und `rules`; alles andere hat eine Vorgabe. Bei einer Art mit Werkzeug verlangt der Test in Schritt 12 eigene: `parameter_list`, `key_values`, `criteria_values` (oder `types`) und `quantities`.
- **Außerhalb des Moduls:** Variante, Text, `KNOWN` und Anzeigenamen in `crates/project-kernel/src/component_kind.rs`; `mod` und eine Zeile in `component_module` in `crates/project-kernel/src/component/mod.rs`.
- **Vorbild:** Felder als Tabelle in `crates/project-kernel/src/component/door/fields.rs`, daraus Parameterliste, Standardwerte, Lesen und Schreiben. Dicke oder Aufbau: `crates/project-kernel/src/component/thickness.rs`; Konturstift und Linientyp: `crates/project-kernel/src/component/contour.rs`. Sitzt die Art in einer Wand wie Fenster und Tür, setzt sie auf `crates/project-kernel/src/component/opening/module.rs` auf.
- **Host-Kette** ([ADR 0022](../adr/0022-verschachtelung-und-promotion.md)): Jedes Bauteil darf Host sein, beliebig tief. Die Rollen der Art nennt `roles` (Vorgabe nur Block). Darf sie beides, nimmt *In Block aufnehmen* sie im Kernel auf; in der App gehört sie dann auch in `kinds` der beiden Aktionen in `app/src/workspace/BlockMoveActions.ts` und in `app/src/backend/mock/changes/MoveIntoBlock.ts`. Der oberste Block und das Geschoss eines Subblocks liegen beliebig viele Ebenen höher: Frag `HostChain` (`crates/project-kernel/src/host_chain.rs`), nie nur den direkten Host.
- **Dazu nach Bedarf:** [Typen](#typen), [Verschneidung](#verschneidung), [Darstellung und Views](#darstellung-und-views), [Cache-Key](#cache-key).
- **Neue Gruppe in der Parameterliste:** `ParameterGroup` in `crates/project-kernel/src/object_parameters.rs`; dieselbe Variante und der `match` in `crates/application-orchestrator/src/parameters.rs`; Überschrift in `PARAMETER_GROUPS` in `app/src/workspace/ParameterForm.ts`; danach die Bindings neu erzeugen.
- **Neue abgeleitete Ausgabe:** `DerivedOutputKind` in `crates/project-kernel/src/derivation.rs` und der `match` in `crates/project-kernel/tests/derived_outputs.rs`.
- **Fixture:** ein gültiges Projekt `fixtures/valid-<art>/` mit einem Bauteil der Art (Vorbild `fixtures/valid-freeform/`). Die Tests aus Schritt 12 suchen dort das Bauteil jeder Art.
- **Test:** `crates/project-kernel/tests/component_modules.rs`, `crates/project-kernel/tests/component_kind.rs`, `crates/project-kernel/tests/validation_id_prefix.rs`, `crates/project-kernel/tests/key_values.rs`, dazu eigene Tests der Felder wie `crates/project-kernel/tests/door_fields.rs`.

### 2. `ProjectChange` und Befehls-Beschreibung

- **Stelle:** Variante `Create<Art>` von `ProjectChange` in `crates/project-kernel/src/change_application.rs`; Name des Undo-Schritts und Text der Ablehnung in `ProjectChange::describe` in `crates/project-kernel/src/change_description.rs` (ein `match` ohne Auffangzweig); der Befehl in einer eigenen Datei; `pub use` in `crates/project-kernel/src/lib.rs`.
- **Vorbild:** `crates/project-kernel/src/door_creation.rs`, mit Umriss `crates/project-kernel/src/slab_creation.rs`.
- **Bearbeiten:** *Löschen* und *Auf Geschoss* gelten für jede Art, *Einstellungen ändern* über `write` des Moduls. *Verschieben*, *Drehen* und *Spiegeln* brauchen eine Achse (`axis`), einen Umriss (`outline`) oder eine Lauflinie (`walkingLine`) in `placement`. Ein eigener Befehl zum Bearbeiten kommt nur dazu, wenn keiner davon passt, z. B. `editWalkingLine` (`crates/project-kernel/src/walking_line_edit.rs`): Ein Punkt der Lauflinie ist keine Einstellung.
- **Test:** `crates/project-kernel/tests/change_description.rs`, dazu eigene wie `crates/project-kernel/tests/door_creation.rs`.

### 3. Operation im Orchestrator und Anbindung

- **Stelle:** Eingabetyp `New<Art>` und Methode `create_<art>` wie in `crates/application-orchestrator/src/door_creation.rs`; `for_kernel` in `crates/application-orchestrator/src/wire.rs` (Werte der Voreinstellung über `new_parameters`, Rückfall mit Hinweis; im Modul überschreibst du dafür nach Bedarf `keeps_preset_thickness`, wenn sie ohne passenden Aufbau die Dicke der Voreinstellung nimmt, und `without_line_type`, wenn Linien ohne eigenen Linientyp nicht durchgezogen sind; Geschoss und Linien benennt der Hinweis nach dem Label des Felds); `pub use` in `crates/application-orchestrator/src/lib.rs`; der Tauri-Befehl in `app/src-tauri/src/commands.rs`.
- **Anbindung der UI:** `app/src/backend/bindings.ts` neu erzeugen, nie von Hand ändern (`FORMWERK_UPDATE_BINDINGS=1`, siehe `.claude/skills/fw-implement/build.md`); den Typ in `app/src/backend/BackendClient.ts` ausführen; die Methode in `app/src/backend/BackendGuard.ts` eintragen: unter `CHANGES`, wenn sie `ChangeResult` liefert, unter `STATES` mit `locked` oder `free`, wenn sie `ProjectState` liefert. Fehlt der Eintrag, kompiliert die UI nicht. Zahlen als Punkt- oder Kantennummern gehören dort zu `BY_PLACE`.
- **Test:** eigener wie `crates/application-orchestrator/tests/door_creation.rs`; Voreinstellung und Rückfall in `crates/application-orchestrator/tests/tool_preset_components.rs`.

### 4. `ProposedChange` mit Beispiel

- **Stelle:** Variante von `ProposedChange` in `crates/application-orchestrator/src/ai/proposal.rs`, samt Hinweis und Übersetzung in `ProjectChange`. Ihr Doc-Kommentar ist die Beschreibung, die die KI liest.
- **Anmeldung der Art:** Datei `crates/application-orchestrator/src/ai/commands/<art>.rs` mit `AiRegistration`: die Befehle der Art, je mit KI-Beispiel und den Feldern, die der Befehl ändert (`covers`); dazu eine Zeile in `REGISTRATIONS` in `crates/application-orchestrator/src/ai/commands/mod.rs`. Vorbild `crates/application-orchestrator/src/ai/commands/door.rs`. Eine Art ohne eigenen Befehl bekommt Datei und Zeile ebenso, mit leerer Liste `commands`.
- **Kriterien:** `criteria` im Modul der Art nennt die Felder, nach denen die KI sie auswählen kann, z. B. `host` bei der Tür. `plan_parts` sagt, wo der Körper im Grundriss liegt (Kriterien `insideArea`, `touchesArea`); die Vorgabe ist der Hüllquader.
- **Beispiel:** Ordner `fixtures/ai-examples/<befehl>/` (Vorbild `fixtures/ai-examples/createDoor/`), genannt in der Anmeldung.
- **Test:** `crates/application-orchestrator/tests/ai_commands.rs` nennt eine Art oder einen Befehl ohne Anmeldung; `crates/application-orchestrator/tests/ai_examples.rs` verlangt zu jedem Befehl ein Beispiel und führt es aus.

### 5. Körper und Flächennamen

- **Stelle:** Körper aus den Operationen von `Solid` (`crates/geometry/src/solid.rs`) in `crates/geometry/src/<art>_body.rs`; Vorbild `crates/geometry/src/door_body.rs`, mit Schichten `crates/geometry/src/slab_body.rs`. Die typisierten Parameter leitet der Kernel ab, im `DerivedModel` (`crates/project-kernel/src/derived_model.rs`).
- **Flächennamen:** Jede Fläche trägt einen Namen nach [ADR 0007](../adr/0007-flaechen-tragen-namen.md): ein Teil benennt alle seine Flächen gleich (`leaf`), sonst benennt jede Seite sich selbst (`edge-<n>`).
- **Test:** eigener wie `crates/geometry/tests/door_body.rs` (Aufbau des Körpers, ohne Engine); gegen OpenCascade `crates/geometry-occt/tests/display_mesh.rs`.

### 6. `ComponentSource`

- **Stelle:** Adapter `crates/application-orchestrator/src/scene/<art>.rs` und seine Zeile in `ComponentSources::default` in `crates/application-orchestrator/src/scene/source.rs`. Pflicht sind `entity_id`, `base_storey`, `cache_key`, `bodies` und `plan_pieces`.
- **Vorbild:** `crates/application-orchestrator/src/scene/slab.rs`, `crates/application-orchestrator/src/scene/opening.rs`.
- **Daten für die Werkzeuge** (Hotspots, Fang): ein Typ wie `SceneSlab` in `crates/application-orchestrator/src/scene/types.rs` und seine Methode an `ComponentSource`.
- **Test:** `crates/application-orchestrator/tests/component_source.rs`, dazu eigener wie `crates/application-orchestrator/tests/window_body.rs`.

### 7. Tool Registry und Edit Action

- **Werkzeug:** eine Datei `app/src/workspace/<Art>Tool.ts` mit der Beschreibung (`draws` nennt Art und Werkzeugseite) und ein Eintrag in `TOOLS` in `app/src/workspace/ToolRegistry.ts`. Vorbild `app/src/workspace/DoorTool.ts`, mit Umriss `app/src/workspace/SlabTool.ts`.
- **Art:** `DrawnKind` und `componentOf` in `app/src/workspace/ComponentKinds.ts`; `TYPES` in `app/src/workspace/FindSelectPanel.tsx`.
- **Teile der UI:** alle aus der [Tabelle unten](#teile-der-ui).
- **Import-Regel:** Ein Werkzeug importiert aus `app/src/workspace/ToolRegistry.ts`, `app/src/workspace/EditActions.ts` und `app/src/workspace/ObjectSettingsDialog.tsx` nur Typen, sonst entsteht ein Zyklus.
- **Test:** `app/tests/tool-kinds.test.ts` (Listen der Werkzeuge und Arten ergänzen), dazu eigener wie `app/tests/door-tool.test.tsx`.

### 8. Mock und Paritätstest

- **Stelle:** der Befehl in `app/src/backend/mock/changes/Create<Art>.ts` (Vorbild `app/src/backend/mock/changes/CreateDoor.ts`) und die Methode in `app/src/backend/MockBackendClient.ts`, dort auch Parameterliste (`parameterList`, `objectParameters`) und Voreinstellung (`MOCK_PRESET_TOOLS`).
- **Listen der Arten im Mock:** `FOLDER_NUMBERS` in `app/src/backend/mock/MockProject.ts`, `KINDS_IN_SCENES` in `app/src/backend/mock/Undrawn.ts` (die Arten, die eine Szene des Mocks zeichnet), `COMPONENT_PREFIXES` in `app/src/backend/mock/Github.ts`, Anzeigename in `app/src/backend/mock/WorkingChanges.ts`.
- **Test:** ein Ablauf je Befehl in `crates/application-orchestrator/tests/parity.rs`, der Name des Befehls in `crates/application-orchestrator/tests/support/parity.rs`. Er schreibt sein Golden nach `app/tests/parity/` (`FORMWERK_UPDATE_PARITY=1`), `app/tests/parity.test.ts` spielt es gegen den Mock.

### 9. `describe_type`, Kennwerte und Kriterien

- **Stelle:** alles kommt aus dem Modul: Felder aus `parameter_list`, Regeln aus `rules`, Kennwerte der Übersicht aus `key_values`, Werte der Kriterien aus `criteria_values`. Die Ausgabe von `describe_type` baut `crates/application-orchestrator/src/ai/docs.rs` ohne Eintrag je Art. Ein Kriterium, das es noch nicht gibt, ist ein Feld in `crates/project-kernel/src/criteria.rs`.
- **Agent Guide:** Art, Befehl und Glossar ändern `fixtures/agent-guide/AGENTS.md`: `AGENT_GUIDE_VERSION` in `crates/application-orchestrator/src/agent_guide.rs` erhöhen, Golden mit `FORMWERK_UPDATE_AGENT_GUIDE=1` neu erzeugen.
- **Test:** `crates/application-orchestrator/tests/ai_describe_type.rs`, `crates/application-orchestrator/tests/ai_overview.rs`, `crates/project-kernel/tests/criteria.rs`, `crates/application-orchestrator/tests/agent_guide.rs`.

### 10. Testauftrag

- **Stelle:** ein eigener Auftrag am Ende von `fixtures/ai-tasks/tasks.json`, mit dem Meilenstein in `milestone`: das Bauteil anlegen, dann ändern.
- **Lauf:** startet der Koordinator am Ende des Meilensteins ([Regeln](workflow.md#ki-testaufträge)); der Implementer schreibt den Auftrag nur.
- **Test ohne Netz:** `crates/application-orchestrator/tests/ai_tasks.rs`.

### 11. Glossar, Werkzeugseite und ADR

- **Glossar:** Begriff in `GLOSSARY.md`, die Art auch unter *Component Kind*.
- **Werkzeugseite** unter `Documentation/zeichenwerkzeuge/` mit den Abschnitten *KI*, *Feldtabelle*, *Flächennamen* und *Voreinstellung*; Vorbild `Documentation/zeichenwerkzeuge/decke.md`.
- **Hilfe im Chat** (`read_help`): ein Abschnitt für den Nutzer unter `## Bedienung` der Werkzeugseite, und der Begriff verschwindet aus ihrer Zeile `<!-- read_help geplant: … -->`. `crates/application-orchestrator/tests/ai_help.rs` nennt ein Werkzeug der Werkzeugleiste ohne Hilfe.
- **ADR:** Zeile der Art in der Tabelle der Flächennamen in [ADR 0007](../adr/0007-flaechen-tragen-namen.md); ein eigenes ADR nur für eine Entscheidung, die andere Arten bindet (Vorbild [ADR 0013](../adr/0013-decke-als-umriss-mit-bulges.md)).

### 12. Test des Werkzeug-Musters

- **Kernel und Orchestrator:** `--test tool_pattern` für `project-kernel` und `application-orchestrator` (`crates/project-kernel/tests/tool_pattern.rs`, `crates/application-orchestrator/tests/tool_pattern.rs`). Beide lesen die Arten mit Werkzeug aus der Tool Registry, prüfen die neue also ohne Änderung mit, und nennen, was fehlt, z. B. „Bauteilart door: Kennwerte fehlen“.
- **Letzter Schritt:** `npx vitest run tests/tool-pattern.test.tsx` in `app/`; der Test des Werkzeug-Musters prüft jedes Werkzeug mit `draws` ohne Änderung am Test mit und nennt, was fehlt, z. B. „Werkzeug Fenster: Feld Methode fehlt“. Der Test zeichnet ein Bauteil über den Mock; braucht das Werkzeug andere Klicks, ergänzt du `DRAWING_CLICKS` und `HITS` in `app/tests/toolPattern.tsx`.

## Teile der UI

Alle stehen in der Werkzeugdatei aus Schritt 7 oder werden von dort aufgerufen.

| Teil | Stelle | Vorbild |
| --- | --- | --- |
| **Methode** | `method` der Instanz, `toolMethod` in `app/src/workspace/ToolMethod.ts`; das Feld steht als erstes in der Infobox, auch bei nur einer Methode | `app/src/workspace/WindowTool.ts` |
| **Segment-Palette** | `palette` der Instanz, für Werkzeuge, die einen Zug aus Geraden und Bögen zeichnen; `app/src/workspace/SegmentPalette.tsx` | `app/src/workspace/WallTool.ts` |
| **Infobox, Werkzeug** | `infobox` der Instanz: die Werte der Voreinstellung | `app/src/workspace/OpeningTool.ts` |
| **Infobox, Auswahl** | eigene Datei mit Parameterliste, Werten und Änderung aus `useComponentParameters` (`app/src/workspace/InfoboxSettings.ts`), damit ein Feld nach Enter nicht kurz den alten Wert zeigt; aufgerufen in `app/src/workspace/Tools.ts` und für Ansichten anderer Branches in `app/src/workspace/BranchFloorPlan.tsx` | `app/src/workspace/SlabInfobox.ts` |
| **Einstellungsdialog** | aus der Parameterliste; ein Zusatz über `draws.settingsExtra` in `app/src/workspace/ObjectSettingsDialog.tsx` | `app/src/workspace/SlabEdgeAngles.tsx` |
| **Pet Palette** | die Art in `kinds` jeder passenden Edit Action; ein neuer Befehl ist eine Datei und ein Eintrag in `EDIT_ACTIONS` in `app/src/workspace/EditActions.ts` | `app/src/workspace/FlipOpeningActions.ts` |
| **Voreinstellung** | `presets` der Instanz über `useToolPresets` in `app/src/workspace/ToolPresets.ts`; fehlt ein gespeicherter Eintrag im Projekt, fällt er mit Hinweis weg (Baustoff, auch der eines Teils wie `frame.materialRef`); ob die Dicke den Aufbau ersetzt, entscheidet `keeps_preset_thickness` im Modul, siehe Schritt 3 | `app/src/workspace/DoorTool.ts` |
| **Typ** | nur für eine Art mit [Typen](#typen): Typ wählen, übernehmen, zurücksetzen | `app/src/workspace/WindowInfobox.ts`, `app/src/workspace/SaveAsTypeAction.tsx` |
| **Kürzel** | `shortcut` der Beschreibung, frei unter allen Werkzeugen und Edit Actions | `app/src/workspace/DoorTool.ts` |
| **Symbol** | Name in `ActionIcon` in `app/src/layout/contract.ts`, Zeichnung in `app/src/layout/icons.tsx` | `door` |
| **Hotspots** | nur für eine Art, deren Form sich an Punkten oder Kanten im Grundriss ziehen lässt: Hotspot-Art und Treffer in `app/src/viewport/HitTest.ts`, Zeichnung in `app/src/viewport/Viewport.ts` | die Lauflinie der Treppe (`walkingLinePoint`, `stairEdge`) |

## Verschneidung

Schneidet sich die Art mit einer anderen (heute Wand und Decke):

- `join_plan` in den Modulen **beider** Arten, `cut_against` nur in dem Modul der Art, deren Fuß oder Kopf geschnitten wird (Vorbild `crates/project-kernel/src/component/wall/mod.rs`).
- Wann sich zwei Bauteile treffen, entscheidet `meets` in `crates/project-kernel/src/intersection_group.rs`; reicht die Regel für das neue Paar nicht, ändert sie sich dort.
- **Test:** `crates/project-kernel/tests/intersection_groups.rs`, `crates/project-kernel/tests/wall_meets_slab.rs`.

## Typen

Ob die Art Typen hat ([ADR 0015](../adr/0015-typen-mit-ueberschreibung.md)), entscheidet der Spec. Wenn ja:

- eine `static ComponentTypes` im Modul der Art, zurückgegeben von `types` (Vorbild `crates/project-kernel/src/component/window/mod.rs`, Mechanik in `crates/project-kernel/src/component/types.rs`);
- eine Art von CAD-Attribut für ihre Einträge in `crates/project-kernel/src/cad_attributes.rs` und `crates/project-kernel/src/cad_attribute_table.rs`;
- ihr Kriterium in `type_field` in `crates/project-kernel/src/criteria.rs`.
- **Test:** `crates/project-kernel/tests/component_types.rs`.

## Darstellung und Views

Für neue Arten und Optionen der Darstellung (M11, M13, M14, M25). Die Darstellung liegt in der Saved View, nie in `views/<view-id>/view.json` und nie im Bauteil ([ADR 0023](../adr/0023-darstellung-in-der-saved-view.md)). Gezeichnet wird in fester Reihenfolge: Stiftset, Umbau-Filter, Override-Regeln, View Override (`crates/application-orchestrator/src/scene/appearance.rs`; was ausgeblendet ist, in `crates/application-orchestrator/src/scene/visibility.rs`).

| Was dazukommt | Stellen |
| --- | --- |
| **Stufe einer Bauteilart** in den Modellansichtsoptionen, z. B. Treppe vereinfacht | `plan_displays` im Modul der Art; daraus entstehen Feld `<art>.display`, Editor und Prüfung. Die Linien je Stufe zeichnet `crates/geometry` (bei der Treppe `crates/application-orchestrator/src/scene/stair_plan.rs`), die Stufe liest die Szene der Art mit `plan_display` (Vorbild `crates/application-orchestrator/src/scene/opening.rs`). Im Mock `app/src/backend/mock/Attributes.ts` und `app/src/backend/mock/ModelViewOptions.ts` |
| **Andere Modellansichtsoption** | Feld in `ModelViewSettings` in `crates/project-kernel/src/model_view_options.rs`, Tabelle `crates/project-kernel/src/cad_attribute_table.rs`, Prüfung `model_view_options` in `crates/project-kernel/src/cad_validation.rs`, mitgelieferte Werte `crates/project-kernel/data/model-view-options.json`; im Mock dieselben Dateien wie oben. Fehlt das Feld, sieht der Plan aus wie vorher |
| **Neue benannte Kombination** | Zeile in `COMBINATIONS` in `crates/project-kernel/src/saved_view.rs` und in `app/src/backend/mock/SavedViews.ts`; Feld in `PlanDisplay` in `crates/application-orchestrator/src/plan_views.rs`, gelesen in `crates/application-orchestrator/src/scene/mesh_cache.rs`; `MockPlanDisplay`; Feld in `app/src/workspace/SavedViewFields.tsx`, Name in `OWN_KINDS` und, wenn der erste Eintrag der Standard ist, Zeile in `CHOICES` in `app/src/workspace/SavedViews.ts`. Prüfen, Speichern, eigene Werte und Merge kommen damit |
| **Andere Einstellung einer Saved View**, z. B. Bemaßungseinheit (M13), Commit einer platzierten Saved View (M14) | Feld in `SavedViewSettings` und Variante von `SavedViewSetting` im Kernel (`crates/project-kernel/src/saved_view.rs`), dasselbe Paar in `crates/application-orchestrator/src/saved_views.rs` und im Mock |
| **Neues Feld für Override-Regel und View Override** | gemeinsam: `drawing_fields` in `crates/project-kernel/src/cad_attribute_table.rs`, `look` in `crates/project-kernel/src/cad_validation.rs` und `Appearance` in `crates/project-kernel/src/appearance.rs`; für die Regel dazu `FIELDS` in `crates/project-kernel/src/override_rules.rs`. Im Mock `app/src/backend/mock/Appearance.ts` und `app/src/backend/mock/OverrideRuleChecks.ts`. Nur Darstellung, nie Geometrie |
| **Kriterium für Regeln** | wie in Schritt 9: `criteria_values` des Moduls oder ein Feld in `crates/project-kernel/src/criteria.rs`; Regeln und *Suchen & Auswählen* nutzen dieselben |
| **2D-Element einer View**: 2D-Freiform (M11), Annotationen (M13) | Record in `views/<view-id>/annotations/`; er gehört zur View, erscheint in allen ihren Saved Views und wird über Layer ausgeblendet |
| **Neue Art von View**: Schnitt, Ansicht (M25) | neuer `viewType` in `crates/project-kernel/src/floor_plan_view.rs`. Wo `is_floor_plan` steht, entscheiden, ob es auch für die neue Art gilt (View Overrides, Verzeichnis, abgeleitete Ausgaben); `crates/application-orchestrator/src/plan_views.rs` ordnet Saved Views bisher einem Geschoss zu; der Navigator ist `app/src/workspace/NavigatorPanel.tsx` |

- **Ältere Projekte:** Brauchen sie dafür neue Dateien oder Einträge, kommt das in `crates/project-kernel/src/view_migration.rs` (auch `needs_view_migration`) mit `RECORDS` in `crates/application-orchestrator/src/view_migration.rs`. Erhöhe dann `MIGRATIONS` in `crates/application-orchestrator/src/migrated_branches.rs`, sonst gelten schon geöffnete Branches als fertig und bekommen es nie. Eine Option, deren fehlendes Feld „wie vorher“ heißt, braucht keine Migration.
- **KI:** `createSavedView`, `changeSavedView` und `setViewOverride` nehmen dieselben Einstellungen wie die Oberfläche. Nachzuziehen sind `SAVED_VIEW_FIELDS` bzw. `VIEW_OVERRIDE_FIELDS` in `crates/application-orchestrator/src/ai/docs.rs` und die Einleitung in `crates/application-orchestrator/src/agent_guide.rs`.
- **Test:** `crates/project-kernel/tests/saved_views.rs`, `crates/project-kernel/tests/model_view_options.rs`, `crates/project-kernel/tests/override_rules.rs`, `crates/project-kernel/tests/view_overrides.rs`, `crates/application-orchestrator/tests/view_display.rs`, `crates/application-orchestrator/tests/view_migration.rs`, `app/tests/saved-view-display.test.tsx`.

## Cache-Key

Der Schlüssel hält alles, wovon das Ergebnis abhängt ([ADR 0004](../adr/0004-typisierte-wandparameter-vom-kernel.md)). Der eigene Record ist immer darin, die Vorgaben der drei Methoden nehmen auf, was er direkt nennt. Überschreibe im Modul, wo die Form von mehr abhängt:

- `shape_inputs`: was die Form bestimmt, auch für Bauteile, die ihr folgen (z. B. verbundene Wände);
- `cache_inputs`: dazu, was nur dieses Bauteil betrifft (z. B. Öffnungen in der Wand);
- `searched_components`: die IDs der Bauteile darunter, die kein Record nennt, sondern eine Suche findet (z. B. die Öffnungen einer Wand samt ihren geförderten Details, die Decke unter einer Tür); sonst bemerkt `DerivedModel::after` nach einer Änderung kein neues Suchergebnis. Was im Bauteil sitzt und seine Form ändert, nennt `hosted_ids`, passend zu `hosted_inputs`. **Test:** `crates/project-kernel/tests/derived_after_change.rs`;
- `output_inputs`: was Hüllquader und Mengen bestimmt. Die Vorgabe kennt nur die CAD-Attribute, die der Record nennt, und alle Hosts bis zum obersten Block; lesen `bounding_box` oder `quantities` auch das Geschoss, den Typ oder andere Bauteile, überschreibe sie (Vorbild `crates/project-kernel/src/component/wall/mod.rs`), sonst bleibt nach deren Änderung ein alter Wert im Cache;
- `shapes_host`: ob ein Subblock der Art die Form seines Hosts ändert (z. B. das Loch eines Fensters in der Wand). Dann steht er mit seinen `shape_inputs` im Schlüssel des Hosts und, wenn auch der seinen Host ändert, in dem darüber.

Für die Prüfungen der Art (`validate`) gibst du nichts an: Der Kernel zeichnet auf, wonach sie den `ProjectSnapshot` fragen, und prüft nach einer Änderung nur Betroffene neu (`crates/project-kernel/src/snapshot_reads.rs`). Darum lesen sie nur über den `ProjectSnapshot` und fragen gezielt (`last_object`, `objects_hosted_by`, `first_storey`, `cad_attribute_of`): Eine Prüfung, die eine ganze Liste wie `objects()` liest, läuft nach jeder Änderung. Braucht die Art eine neue Suche, bekommt sie einen `LookUp` und ihren Fall in `ChangedReads::between`. **Test:** ein Fall je Suche ohne Verweis in `crates/project-kernel/tests/validation_after_change.rs`.

**Test:** `crates/project-kernel/tests/cache_keys.rs`, das Golden aller Schlüssel. Ergänze ein Bauteil der Art; die Schlüssel der übrigen Arten bleiben gleich. Texte und Reihenfolge der Eingaben gehören zum Schlüssel.

## Erlaubte Stellen außerhalb des Moduls

Der PR berührt außerhalb der neuen Dateien nur, was die Schritte nennen. Braucht die Art eine weitere Stelle, gehört sie entweder hinter `ComponentModule` bzw. `ComponentSource` oder mit Begründung in dieses Rezept.

**Konfliktzonen** ([Regeln](../plan-woche.md#konfliktzonen-zwischen-lanes)): In `ComponentKind`, Registry der Module, `TOOLS`, `EDIT_ACTIONS`, `app/src/layout/contract.ts`, `app/src/layout/icons.tsx`, `app/src-tauri/src/commands.rs`, `app/src/backend/BackendClient.ts`, Mock, `pub use`, `GLOSSARY.md` und `fixtures/ai-tasks/tasks.json` **hängst du Einträge an** und lässt die bestehende Reihenfolge stehen. Vor einer Änderung an Bestehendem dort steht eine Ankündigung im Lagebild. Erzeugte Dateien (Bindings, Paritäts-Goldens, Agent Guide) entstehen nach jedem Merge neu.

**Code, der einzelne Arten nennt und so bleibt**, weil er ein Befehl oder eine Rechnung nur für sie ist: `crates/project-kernel/src/derivation.rs` und `crates/project-kernel/src/connection.rs` (Wand), `crates/project-kernel/src/opening_creation.rs` und die übrigen `opening_*`-Befehle (Fenster, Tür), `crates/project-kernel/src/storey_move.rs` (Lage je Host).

## Kurzer Weg: Art ohne Werkzeug

Vorbild ist die Freiform ([#552](https://github.com/ghostcrawler24/Formwerk/issues/552), KI-Teile [#554](https://github.com/ghostcrawler24/Formwerk/issues/554)). Sie berührt außerhalb ihres Moduls nur diese Stellen:

1. **Modul** `crates/project-kernel/src/component/freeform.rs`: `kind`, `id_prefix`, `rules`, `key_values`, `validate`, `bounding_box`, `quantities`. Eine Regel sagt, dass kein Befehl die Art anlegt.
2. **Art und Registry:** `crates/project-kernel/src/component_kind.rs`, `crates/project-kernel/src/component/mod.rs`.
3. **Mock:** `COMPONENT_PREFIXES` in `app/src/backend/mock/Github.ts`, Anzeigename in `app/src/backend/mock/WorkingChanges.ts`.
4. **KI:** die Anmeldung `crates/application-orchestrator/src/ai/commands/freeform.rs` mit der Zeile in `REGISTRATIONS` (`crates/application-orchestrator/src/ai/commands/mod.rs`); der Wert `type` von `select_by_criteria` in `crates/application-orchestrator/src/ai/tools.rs`; die Regeln und Felder in `crates/application-orchestrator/src/ai/docs.rs` nur, wenn das Modul sie nicht liefert.
5. **Suchen & Auswählen:** `TYPES` in `app/src/workspace/FindSelectPanel.tsx`. Auswählen lässt sich die Art ohne weiteren Eintrag: Was keine Szene zeichnet, ergibt sich aus der Bauteil-Liste (`app/src/workspace/ComponentListSource.tsx`, im Mock `app/src/backend/mock/Undrawn.ts`).
6. **Fixture** `fixtures/valid-freeform/`.
7. **Glossar und Doku:** `GLOSSARY.md`, Seite der Art unter `Documentation/zeichenwerkzeuge/`, die Listen der Arten in `Documentation/`; Agent Guide wie in Schritt 9.

Übersicht, `read_component`, `select_by_criteria` und `describe_type` kennen die Art damit. *Löschen* und *Auf Geschoss* gelten für sie (Edit Actions mit `withoutTool`), *Einstellungen ändern* nur für Beschreibung und Umbau-Status. Der Grundriss und die 3D-Ansicht zeichnen sie erst mit Schritt 5 und 6.

**Tests**, je um die Art ergänzt: `crates/project-kernel/tests/component_kind.rs`, `crates/project-kernel/tests/component_modules.rs`, `crates/project-kernel/tests/cache_keys.rs`, `crates/project-kernel/tests/key_values.rs`, `crates/project-kernel/tests/component_description.rs`, `crates/project-kernel/tests/renovation_status.rs`, `crates/project-kernel/tests/validation_id_prefix.rs`, `crates/project-kernel/tests/slab_side_surfaces.rs`, `crates/application-orchestrator/tests/ai_describe_type.rs`, `app/tests/component-without-tool.test.tsx`, `app/tests/tool-kinds.test.ts`, `app/tests/find-select.test.tsx`, `app/tests/select-undrawn.test.tsx`; neu die Prüfung der Art wie `crates/project-kernel/tests/validation_freeforms.rs` und ihr Verständnis durch die KI wie `crates/application-orchestrator/tests/ai_freeform.rs`.
