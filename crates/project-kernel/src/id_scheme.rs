//! The ID-Schema of the current state (ADR 0019): on *Main* new IDs are Main IDs
//! `<prefix>-NNN`, counted over `id-counters.json`; in a branch with a Branch Code they are
//! Branch IDs `<prefix>~<code>-<random>`, whose random part comes from a random source the
//! caller passes in: real in the app, a fixed sequence in tests, so Branch IDs and Golden
//! Files stay the same from run to run.

use std::collections::VecDeque;
use std::collections::hash_map::RandomState;
use std::fmt;
use std::hash::{BuildHasher, Hasher};
use std::sync::{Arc, Mutex};

/// The 32 characters of the random part of a Branch ID: Crockford's Base32 in lower case,
/// without `i`, `l`, `o` and `u`.
pub const BRANCH_ID_ALPHABET: &str = "0123456789abcdefghjkmnpqrstvwxyz";

/// Length of the random part of a Branch ID.
pub const BRANCH_ID_RANDOM_LENGTH: usize = 6;

/// How the kernel gives out new IDs in the current state. The Application Orchestrator sets
/// it from the current Git branch and its Branch Code; without a repository and on `main` it
/// is [`IdScheme::Main`].
#[derive(Debug, Clone, Default)]
pub enum IdScheme {
    /// Main IDs `<prefix>-NNN`, one more than the counter in `id-counters.json`.
    #[default]
    Main,
    /// Branch IDs `<prefix>~<code>-<random>`; `id-counters.json` stays untouched.
    Branch {
        /// The Branch Code of the current branch, e.g. `DV`.
        code: String,
        /// Where the random parts come from.
        random: IdRandom,
    },
}

impl IdScheme {
    /// *Branch mit Code* `code`, with random parts from `random`; `None` if `code` is no
    /// Branch Code (see [`is_branch_code`]).
    pub fn branch(code: impl Into<String>, random: IdRandom) -> Option<Self> {
        let code = code.into();
        is_branch_code(&code).then_some(Self::Branch { code, random })
    }
}

/// The source of the random parts of Branch IDs. Clones share their state, so a fixed
/// sequence goes on from one change to the next.
#[derive(Clone)]
pub struct IdRandom(Arc<Mutex<Source>>);

enum Source {
    /// Real random numbers, for the app.
    System,
    /// The fixed sequence of mulberry32 from this state on, for tests; the mock
    /// (`app/src/backend/mock/Ids.ts`) draws the same.
    Seeded(u32),
    /// The parts `parts` first, then those of `then`; `given` are the parts it gave since
    /// `parts` were set ([`IdRandom::replaying`]).
    Replay {
        parts: VecDeque<String>,
        given: Vec<String>,
        then: IdRandom,
    },
}

impl IdRandom {
    /// Real random parts, as the app uses them.
    pub fn system() -> Self {
        Self(Arc::new(Mutex::new(Source::System)))
    }

    /// The fixed sequence of mulberry32 with `seed`, as in tests at Seam A and B and in the
    /// mock: seed 1 gives `m23ynw`, `02smkj`, `gw3c9t`, … .
    pub fn seeded(seed: u32) -> Self {
        Self(Arc::new(Mutex::new(Source::Seeded(seed))))
    }

    /// A source that gives the random parts of `then`, but first those it is told to give
    /// again with [`Self::replay`], and that remembers what it gave ([`Self::given`]): so a
    /// change checked first and applied later creates the same Branch IDs both times, as the
    /// entries of an AI Change Set (#462).
    pub fn replaying(then: IdRandom) -> Self {
        Self(Arc::new(Mutex::new(Source::Replay {
            parts: VecDeque::new(),
            given: Vec::new(),
            then,
        })))
    }

    /// From now on gives `parts` first, in their order, then draws on; forgets what it gave
    /// before. Only a source made with [`Self::replaying`] does so; others ignore it.
    pub fn replay(&self, parts: &[String]) {
        if let Source::Replay {
            parts: queued,
            given,
            ..
        } = &mut *self.source()
        {
            *queued = parts.iter().cloned().collect();
            given.clear();
        }
    }

    /// The random parts a source made with [`Self::replaying`] gave since the last
    /// [`Self::replay`], in their order; none for other sources.
    pub fn given(&self) -> Vec<String> {
        match &*self.source() {
            Source::Replay { given, .. } => given.clone(),
            Source::System | Source::Seeded(_) => Vec::new(),
        }
    }

    /// The next random part of a Branch ID: six characters of [`BRANCH_ID_ALPHABET`] from
    /// the upper 30 bits of one 32-bit draw, the highest bits first.
    pub fn next_random_part(&self) -> String {
        let draw = match &mut *self.source() {
            Source::Replay { parts, given, then } => {
                let part = parts.pop_front().unwrap_or_else(|| then.next_random_part());
                given.push(part.clone());
                return part;
            }
            // Every `RandomState` gets fresh keys, from the operating system's random
            // numbers per thread; the hash of nothing with them is a random number.
            Source::System => RandomState::new().build_hasher().finish() as u32,
            Source::Seeded(state) => mulberry32(state),
        };
        let alphabet = BRANCH_ID_ALPHABET.as_bytes();
        (0..BRANCH_ID_RANDOM_LENGTH)
            .map(|position| char::from(alphabet[((draw >> (27 - 5 * position)) & 31) as usize]))
            .collect()
    }

    fn source(&self) -> std::sync::MutexGuard<'_, Source> {
        self.0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

/// The next draw of mulberry32 from `state`, which goes on.
fn mulberry32(state: &mut u32) -> u32 {
    *state = state.wrapping_add(0x6D2B_79F5);
    let mut t = *state;
    t = (t ^ (t >> 15)).wrapping_mul(t | 1);
    t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
    t ^ (t >> 14)
}

impl fmt::Debug for IdRandom {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &*self.source() {
            Source::System => formatter.write_str("IdRandom::System"),
            Source::Seeded(state) => write!(formatter, "IdRandom::Seeded({state})"),
            Source::Replay { then, .. } => write!(formatter, "IdRandom::Replaying({then:?})"),
        }
    }
}

/// The form of an ID: a Main ID or a Branch ID, with its parts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdForm<'a> {
    /// `<prefix>-<digits>`, e.g. `wall-015`. The kernel writes at least three digits but reads
    /// any number of them, as before.
    Main { prefix: &'a str, number: u64 },
    /// `<prefix>~<code>-<random>`, e.g. `wall~DV-7f3k9q`.
    Branch {
        prefix: &'a str,
        code: &'a str,
        random: &'a str,
    },
}

impl<'a> IdForm<'a> {
    /// The form of `id`; `None` for an ID of neither form, such as `storey-ground`,
    /// `wall~dv-7f3k9q` or `wall~DV-7f3k`.
    pub fn of(id: &'a str) -> Option<Self> {
        match id.split_once(BRANCH_MARK) {
            None => {
                let (prefix, digits) = id.rsplit_once('-')?;
                if prefix.is_empty()
                    || digits.is_empty()
                    || !digits.bytes().all(|byte| byte.is_ascii_digit())
                {
                    return None;
                }
                Some(Self::Main {
                    prefix,
                    number: digits.parse().ok()?,
                })
            }
            Some((prefix, rest)) => {
                let (code, random) = rest.split_once('-')?;
                let random_part = random.len() == BRANCH_ID_RANDOM_LENGTH
                    && random
                        .bytes()
                        .all(|byte| BRANCH_ID_ALPHABET.as_bytes().contains(&byte));
                (!prefix.is_empty() && is_branch_code(code) && random_part).then_some(
                    Self::Branch {
                        prefix,
                        code,
                        random,
                    },
                )
            }
        }
    }

    /// The prefix of the ID, e.g. `wall`.
    pub fn prefix(&self) -> &'a str {
        match self {
            Self::Main { prefix, .. } | Self::Branch { prefix, .. } => prefix,
        }
    }
}

/// The character between the prefix and the Branch Code of a Branch ID, `wall~DV-7f3k9q`.
const BRANCH_MARK: char = '~';

/// Whether `id` is a Branch ID like `wall~DV-7f3k9q`.
pub fn is_branch_id(id: &str) -> bool {
    matches!(IdForm::of(id), Some(IdForm::Branch { .. }))
}

/// Whether `id` is written as a Branch ID, with its `~`, valid or not.
pub(crate) fn marks_branch_id(id: &str) -> bool {
    id.contains(BRANCH_MARK)
}

/// Whether `id` begins with the ID prefix `prefix` of its kind (`idPrefixMismatch`, #356):
/// `<prefix>-…` as before, or a Branch ID `<prefix>~<code>-<random>`.
pub(crate) fn has_id_prefix(id: &str, prefix: &str) -> bool {
    id.starts_with(&format!("{prefix}-"))
        || matches!(IdForm::of(id), Some(IdForm::Branch { prefix: branch_prefix, .. }) if branch_prefix == prefix)
}

/// Whether `code` is a Branch Code: 1 to 4 characters `A–Z` and `0–9`, a letter first.
pub fn is_branch_code(code: &str) -> bool {
    (1..=4).contains(&code.len())
        && code
            .bytes()
            .next()
            .is_some_and(|byte| byte.is_ascii_uppercase())
        && code
            .bytes()
            .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit())
}
