//! Component Kind (Bauteilart) of a 3D Object: what its record names in the field `type`,
//! e.g. `wall`. The kernel reads the text once, when it loads the project or looks at a
//! record, and asks the kind from then on; only this module knows the texts (#260).
//!
//! The kind also knows what messages call it („Die Wand“). An unknown kind keeps its
//! text: validation reports it as before, every other rule treats it like a kind it has
//! nothing for.

use serde_json::Value;

use crate::representation::string_field;

/// The kind of a 3D Object; the known ones are the MVP object type set.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ComponentKind {
    /// Wand (`wall`).
    Wall,
    /// Decke (`slab`).
    Slab,
    /// Fenster (`window`), a Subblock of a wall.
    Window,
    /// Tür (`door`), a Subblock of a wall.
    Door,
    /// Freiform (`freeform`), which no tool draws.
    Freeform,
    /// Object (`genericObject`), an imported mesh.
    GenericObject,
    /// Gefördertes Detail (`part`) of a window or door (ADR 0022), e.g. its frame.
    Part,
    /// Treppe (`stair`).
    Stair,
    /// Any other text, also an empty one for a record without `type`.
    Other(String),
}

/// The role of a 3D Object, the field `role` of its record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComponentRole {
    /// A Block, which stands on its own on a Storey.
    Block,
    /// A Subblock, which sits in its host.
    Subblock,
}

impl ComponentRole {
    /// The text of the field `role`.
    pub const fn record_text(self) -> &'static str {
        match self {
            Self::Block => "block",
            Self::Subblock => "subblock",
        }
    }
}

impl ComponentKind {
    /// Every known kind, the MVP object type set, in the order of the enum: for whoever lists
    /// them, e.g. the documentation for the AI (#286).
    pub const KNOWN: [ComponentKind; 8] = [
        Self::Wall,
        Self::Slab,
        Self::Window,
        Self::Door,
        Self::Freeform,
        Self::GenericObject,
        Self::Part,
        Self::Stair,
    ];

    /// The kind the field `type` of a record names, e.g. [`ComponentKind::Wall`] for `wall`.
    pub fn from_record_text(text: &str) -> Self {
        match text {
            "wall" => Self::Wall,
            "slab" => Self::Slab,
            "window" => Self::Window,
            "door" => Self::Door,
            "freeform" => Self::Freeform,
            "genericObject" => Self::GenericObject,
            "part" => Self::Part,
            "stair" => Self::Stair,
            other => Self::Other(other.to_string()),
        }
    }

    /// The kind of the 3D Object record `json`, by its field `type`; a record without one is
    /// of the kind with the empty text.
    pub(crate) fn of_record(json: &Value) -> Self {
        Self::from_record_text(string_field(json, "type").unwrap_or(""))
    }

    /// The text of the field `type` for this kind, e.g. `wall`.
    pub fn record_text(&self) -> &str {
        match self {
            Self::Wall => "wall",
            Self::Slab => "slab",
            Self::Window => "window",
            Self::Door => "door",
            Self::Freeform => "freeform",
            Self::GenericObject => "genericObject",
            Self::Part => "part",
            Self::Stair => "stair",
            Self::Other(text) => text,
        }
    }

    /// Whether the kind is one of the MVP object type set, so not [`ComponentKind::Other`].
    pub fn is_known(&self) -> bool {
        !matches!(self, Self::Other(_))
    }

    /// Whether a component of the kind is an opening, which cuts its hole out of its wall: a
    /// window or a door. No other Subblock of a wall does.
    pub(crate) fn is_opening(&self) -> bool {
        matches!(self, Self::Window | Self::Door)
    }

    /// What the UI and the chat call an object of this kind, e.g. „Wand“; `None` for a kind
    /// without a name of its own.
    pub fn own_name(&self) -> Option<&'static str> {
        self.own_names().map(|names| names.name)
    }

    /// [`ComponentKind::own_name`], „Bauteil“ for a kind without one.
    pub fn display_name(&self) -> &'static str {
        self.names().name
    }

    /// [`ComponentKind::display_name`] with its article, for the start of a message, e.g.
    /// „Die Wand“.
    pub fn display_name_with_article(&self) -> &'static str {
        self.names().with_article
    }

    /// [`ComponentKind::display_name`] in the plural, e.g. „Wände“ in „nicht für Wände“.
    pub fn display_name_plural(&self) -> &'static str {
        self.names().plural
    }

    /// [`ComponentKind::display_name`] in the genitive with its article, e.g. „der Wand“ in
    /// „die Kontur der Wand“.
    pub fn display_name_genitive(&self) -> &'static str {
        self.names().genitive
    }

    fn names(&self) -> &'static KindNames {
        self.own_names().unwrap_or(&KindNames {
            name: "Bauteil",
            with_article: "Das Bauteil",
            plural: "Bauteile",
            genitive: "des Bauteils",
        })
    }

    /// The names of the kind; `None` for one without names of its own.
    fn own_names(&self) -> Option<&'static KindNames> {
        match self {
            Self::Wall => Some(&KindNames {
                name: "Wand",
                with_article: "Die Wand",
                plural: "Wände",
                genitive: "der Wand",
            }),
            Self::Slab => Some(&KindNames {
                name: "Decke",
                with_article: "Die Decke",
                plural: "Decken",
                genitive: "der Decke",
            }),
            Self::Window => Some(&KindNames {
                name: "Fenster",
                with_article: "Das Fenster",
                plural: "Fenster",
                genitive: "des Fensters",
            }),
            Self::Door => Some(&KindNames {
                name: "Tür",
                with_article: "Die Tür",
                plural: "Türen",
                genitive: "der Tür",
            }),
            Self::Freeform => Some(&KindNames {
                name: "Freiform",
                with_article: "Die Freiform",
                plural: "Freiformen",
                genitive: "der Freiform",
            }),
            Self::Part => Some(&KindNames {
                name: "Detail",
                with_article: "Das Detail",
                plural: "Details",
                genitive: "des Details",
            }),
            Self::Stair => Some(&KindNames {
                name: "Treppe",
                with_article: "Die Treppe",
                plural: "Treppen",
                genitive: "der Treppe",
            }),
            Self::GenericObject | Self::Other(_) => None,
        }
    }
}

/// What messages call an object of a kind, in the forms their sentences need.
struct KindNames {
    name: &'static str,
    with_article: &'static str,
    plural: &'static str,
    genitive: &'static str,
}
