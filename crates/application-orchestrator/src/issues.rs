//! The tab *Issues* (#411): the issues of the project's repository on GitHub with their
//! comments, each text cut into plain text and references.
//!
//! The host talks over the network, so reading runs as free functions over the
//! orchestrator's mutex, like Push and Fetch (ADR 0008): they lock it only to take the
//! Remote, the host and the token, and to keep the answer. The list read last stays in
//! memory, by the address of its repository, with the comments read since; nothing of it
//! goes into the project. [`Orchestrator::known_github_issues`] cuts it anew against the
//! open model without asking GitHub.
//!
//! A reference is written as in the Notizblock and the chat with the AI: `#`, where no letter
//! or digit stands before it, and an ID. `#12`, digits only, is an issue of the repository;
//! `#wall-001` a component when the open model has it, or when its ID has the form of a
//! component (`<prefix>-<digits>` with the prefix of a Component Kind,
//! `ComponentModule::id_prefix`) but the model has none: then it is „nicht im Modell“. Any
//! other `#…` (`#storey-ground`) is plain text.
//!
//! An ID the open model has names that component. One it lacks, which a merge renumbered
//! after the issue or comment was written (#413), names the component under its new ID: the
//! Provenance files of the merges (`provenance/merge/`) tell which, and the time each was
//! written decides whether the merge came after it (M8). A Branch ID names the component
//! under the Main ID it got in `main` (`mainIds`, ADR 0019), whenever it was written. A
//! component shows the issues that name it so ([`Orchestrator::component_issues`]).

use std::collections::{BTreeMap, BTreeSet};
use std::mem;
use std::slice;
use std::sync::{Arc, Mutex};

use project_kernel::{
    ComponentKind, IdAlias, IdForm, MergeLog, component_module, current_id, read_merge_logs,
    resolve_old_id,
};
use remote_host::{AccessToken, HostComment, HostIssue, RemoteHost};
use serde::Serialize;

use crate::calendar::rfc3339_instant;
use crate::github::{
    NOT_SIGNED_IN, forgetting_an_expired_account, github_error, host_error, lock, read_token,
};
use crate::{ChangeResult, CommentThread, OpenProject, Orchestrator, OrchestratorError};

/// The messages of the issues, word for word as the UI shows them.
const NO_GITHUB_REPOSITORY: &str = "Das Projekt ist mit keinem Repository auf GitHub verbunden.";
const NO_TITLE: &str = "Gib dem Issue einen Titel.";

fn no_comment(id: &str) -> OrchestratorError {
    github_error(format!("{id} ist kein Kommentar des Projekts."))
}

/// An issue of the project's repository on GitHub, as the tab *Issues* shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct GithubIssue {
    /// Its number in the repository, `#12`.
    pub number: u32,
    pub title: Vec<IssueTextPart>,
    /// Its text; empty without one.
    pub body: Vec<IssueTextPart>,
    /// Whether it is open; else it is closed.
    pub open: bool,
    /// The login of the account that opened it.
    pub author: String,
    /// The names of its labels.
    pub labels: Vec<String>,
    /// Its page on GitHub, for „Auf GitHub öffnen“.
    pub url: String,
    /// Its comments, oldest first; `null` until they are read ([`github_issue_comments`]).
    pub comments: Option<Vec<GithubIssueComment>>,
}

/// A comment of an issue.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct GithubIssueComment {
    /// The login of the account that wrote it.
    pub author: String,
    pub body: Vec<IssueTextPart>,
}

/// A part of the title, the text or a comment of an issue; together they give the text
/// again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum IssueTextPart {
    /// Plain text.
    Text { text: String },
    /// A reference to a component, `#<id>`: `current` is the ID of the component of the open
    /// model it names, `null` if the model has none („nicht im Modell“).
    Component { id: String, current: Option<String> },
    /// A reference to another issue of the repository, `#<number>`.
    Issue { number: u32 },
}

/// An issue that mentions a component (#413), as its row „Issues“ shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ComponentIssue {
    /// Its number in the repository, `#12`.
    pub number: u32,
    /// Its title as written.
    pub title: String,
    /// Whether it is open; else it is closed.
    pub open: bool,
}

/// The issues read last, of the repository at `address`, with the comments read since by the
/// number of their issue.
pub(crate) struct KnownIssues {
    address: String,
    issues: Vec<HostIssue>,
    comments: BTreeMap<u32, Vec<HostComment>>,
}

impl Orchestrator {
    /// The issue `number` of the list read last of the project's repository.
    fn known_issue(&self, number: u32) -> Option<&HostIssue> {
        let remote = self.remote().ok()??;
        self.github
            .issues
            .as_ref()
            .filter(|known| known.address == remote.address)?
            .issues
            .iter()
            .find(|issue| issue.number == number)
    }

    /// Keeps `issues`, read from the repository at `address`, in place of those read before,
    /// with the comments read before of the issues still listed.
    fn keep_issues(&mut self, address: String, issues: Vec<HostIssue>) {
        let mut comments = self
            .github
            .issues
            .take()
            .filter(|known| known.address == address)
            .map(|known| known.comments)
            .unwrap_or_default();
        comments.retain(|number, _| issues.iter().any(|issue| issue.number == *number));
        self.github.issues = Some(KnownIssues {
            address,
            issues,
            comments,
        });
    }

    /// The address of the issue `number` of the list read last (#414).
    pub(crate) fn known_issue_url(&self, number: u32) -> Option<String> {
        self.known_issue(number).map(|issue| issue.url.clone())
    }

    /// The title of the issue `number` of the list read last (#414).
    pub(crate) fn known_issue_title(&self, number: u32) -> Option<String> {
        self.known_issue(number).map(|issue| issue.title.clone())
    }

    /// Whether the Remote of the open project lies on GitHub, the host of the account: only
    /// then has the project issues, and the tab *Issues*. `false` without a Remote or without
    /// a host.
    pub fn remote_on_github(&self) -> Result<bool, OrchestratorError> {
        let (host, _) = self.remote_host_and_store();
        Ok(match (host, self.remote()?) {
            (Some(host), Some(remote)) => host.git_user(&remote.address).is_some(),
            _ => false,
        })
    }

    /// The issues read last of the project's repository ([`github_issues`]) with the comments
    /// read since, cut anew against the open model, without asking GitHub; none before.
    pub fn known_github_issues(&self) -> Result<Vec<GithubIssue>, OrchestratorError> {
        let project = self.current_project()?;
        let Some(remote) = self.remote()? else {
            return Ok(Vec::new());
        };
        Ok(self
            .github
            .issues
            .as_ref()
            .filter(|known| known.address == remote.address)
            .map(|known| {
                let model = Model::of(project);
                known
                    .issues
                    .iter()
                    .map(|issue| github_issue(issue, known.comments.get(&issue.number), &model))
                    .collect()
            })
            .unwrap_or_default())
    }

    /// The issues read last ([`Orchestrator::known_github_issues`]) whose title, text or
    /// comments read so far mention the component `id` of the open model, directly or under
    /// its Branch ID or an ID it had before a merge renumbered it; open ones first, else in the order of the
    /// list. None for an ID the model does not have.
    pub fn component_issues(&self, id: &str) -> Result<Vec<ComponentIssue>, OrchestratorError> {
        let project = self.current_project()?;
        let address = self.remote()?.map(|remote| remote.address);
        let Some(known) = self
            .github
            .issues
            .as_ref()
            .filter(|known| Some(&known.address) == address.as_ref())
        else {
            return Ok(Vec::new());
        };
        let model = Model::of(project);
        let named = Some(id.to_string());
        let (open, closed): (Vec<_>, Vec<_>) = known
            .issues
            .iter()
            .filter(|issue| {
                let issue = github_issue(issue, known.comments.get(&issue.number), &model);
                [&issue.title, &issue.body]
                    .into_iter()
                    .chain(issue.comments.iter().flatten().map(|comment| &comment.body))
                    .flatten()
                    .any(|part| {
                        matches!(part, IssueTextPart::Component { current, .. } if *current == named)
                    })
            })
            .map(|issue| ComponentIssue {
                number: issue.number,
                title: issue.title.clone(),
                open: issue.open,
            })
            .partition(|issue| issue.open);
        Ok(open.into_iter().chain(closed).collect())
    }
}

/// *Neu laden*: reads the issues of the project's repository on GitHub, open and closed, and
/// keeps them in memory in place of those read before, with the comments read before of the
/// issues still listed (Story 53, 55: an issue that names a component only in a comment
/// stays at the component). An error without a Remote on GitHub, signed out, or if GitHub
/// cannot be reached.
pub fn github_issues(
    orchestrator: &Mutex<Orchestrator>,
) -> Result<Vec<GithubIssue>, OrchestratorError> {
    let start = IssuesStart::take(orchestrator)?;
    let issues = forgetting_an_expired_account(orchestrator, || {
        start
            .host
            .issues(&start.token, &start.address)
            .map_err(host_error)
    })?;
    let mut orchestrator = lock(orchestrator);
    orchestrator.keep_issues(start.address, issues);
    orchestrator.known_github_issues()
}

/// Reads the comments of the issue `number` of the project's repository on GitHub, oldest
/// first, and keeps them with the issues in memory. An error as for [`github_issues`].
pub fn github_issue_comments(
    orchestrator: &Mutex<Orchestrator>,
    number: u32,
) -> Result<Vec<GithubIssueComment>, OrchestratorError> {
    let start = IssuesStart::take(orchestrator)?;
    let comments = forgetting_an_expired_account(orchestrator, || {
        start
            .host
            .issue_comments(&start.token, &start.address, number)
            .map_err(host_error)
    })?;
    let mut orchestrator = lock(orchestrator);
    let model = Model::of(orchestrator.current_project()?);
    let parts = comments
        .iter()
        .map(|comment| github_comment(comment, &model))
        .collect();
    if let Some(known) = orchestrator
        .github
        .issues
        .as_mut()
        .filter(|known| known.address == start.address)
    {
        known.comments.insert(number, comments);
    }
    Ok(parts)
}

/// Opens a new issue with `title` and `body` in the project's repository on GitHub and gives
/// it back, cut like the issues of [`github_issues`] (#412). The text may name components as
/// `#wall-001`. Afterwards the list in memory is read anew from GitHub (with the comments read
/// before), or, if that fails, kept with the new issue in front. An error for an empty title, as for
/// [`github_issues`], and with the message of GitHub if it refuses the issue. Also the way for
/// a new issue made from another text, e.g. a Comment Thread (#414).
pub fn create_github_issue(
    orchestrator: &Mutex<Orchestrator>,
    title: &str,
    body: &str,
) -> Result<GithubIssue, OrchestratorError> {
    let title = title.trim();
    if title.is_empty() {
        return Err(github_error(NO_TITLE));
    }
    let start = IssuesStart::take(orchestrator)?;
    let created = forgetting_an_expired_account(orchestrator, || {
        start
            .host
            .create_issue(&start.token, &start.address, title, body)
            .map_err(host_error)
    })?;
    let read = start.host.issues(&start.token, &start.address).ok();
    let mut orchestrator = lock(orchestrator);
    match read {
        Some(issues) => orchestrator.keep_issues(start.address, issues),
        None => {
            let mut known = orchestrator
                .github
                .issues
                .take()
                .filter(|known| known.address == start.address)
                .unwrap_or_else(|| KnownIssues {
                    address: start.address,
                    issues: Vec::new(),
                    comments: BTreeMap::new(),
                });
            known.issues.insert(0, created.clone());
            orchestrator.github.issues = Some(known);
        }
    }
    let model = Model::of(orchestrator.current_project()?);
    Ok(github_issue(&created, None, &model))
}

/// *Als Issue anlegen* (#414): opens a new issue in the project's repository on GitHub from
/// the Comment Thread `id` and links the thread to it, one Undo Step „Mit Issue verknüpfen“.
/// The title is the first line of the first entry (cut to 80 characters), the text the entries
/// with their authors, below the components as `#<id>`. An error as for
/// [`create_github_issue`]; if the link fails after GitHub has the issue, the issue stays.
pub fn create_issue_from_comment(
    orchestrator: &Mutex<Orchestrator>,
    id: &str,
) -> Result<ChangeResult, OrchestratorError> {
    let (title, body) = {
        let orchestrator = lock(orchestrator);
        let threads = orchestrator.comment_threads()?;
        let thread = threads
            .iter()
            .find(|thread| thread.id == id)
            .ok_or_else(|| no_comment(id))?;
        issue_text(thread)
    };
    let created = create_github_issue(orchestrator, &title, &body)?;
    lock(orchestrator).link_comment(id, Some(created.url))
}

/// Title and text of the issue made from `thread`.
fn issue_text(thread: &CommentThread) -> (String, String) {
    const TITLE_LENGTH: usize = 80;
    let first = thread
        .entries
        .first()
        .and_then(|entry| entry.text.lines().find(|line| !line.trim().is_empty()))
        .unwrap_or("")
        .trim();
    let title = if first.chars().count() > TITLE_LENGTH {
        let cut: String = first.chars().take(TITLE_LENGTH - 1).collect();
        format!("{}…", cut.trim_end())
    } else {
        first.to_string()
    };
    let mut body = thread
        .entries
        .iter()
        .map(|entry| {
            format!(
                "**{}**, {}:\n{}\n\n",
                entry.author,
                entry.time.replace('T', " ").trim_end_matches('Z'),
                entry.text
            )
        })
        .collect::<String>();
    body.push_str("Bauteile: ");
    body.push_str(
        &thread
            .object_refs
            .iter()
            .map(|id| format!("#{id}"))
            .collect::<Vec<_>>()
            .join(", "),
    );
    (title, body)
}

/// What a call for issues takes from the orchestrator under the lock.
struct IssuesStart {
    host: Arc<dyn RemoteHost>,
    /// The address of the project's repository on GitHub.
    address: String,
    token: AccessToken,
}

impl IssuesStart {
    fn take(orchestrator: &Mutex<Orchestrator>) -> Result<Self, OrchestratorError> {
        let orchestrator = lock(orchestrator);
        let (host, store) = orchestrator.remote_host_and_store();
        let address = orchestrator
            .remote()?
            .map(|remote| remote.address)
            .filter(|address| {
                host.as_ref()
                    .is_some_and(|host| host.git_user(address).is_some())
            });
        let (Some(host), Some(address)) = (host, address) else {
            return Err(github_error(NO_GITHUB_REPOSITORY));
        };
        let token = read_token(store.as_ref())?.ok_or_else(|| github_error(NOT_SIGNED_IN))?;
        Ok(Self {
            host,
            address,
            token,
        })
    }
}

/// What references in an issue can name in the open model.
struct Model {
    /// The IDs of its components.
    components: BTreeSet<String>,
    /// The merges recorded in it, by time, with the Main IDs each gave out (and, from M8, the
    /// components each renumbered).
    merges: Vec<MergeLog>,
    /// The IDs of the open model under another ID too (#461): a Main ID written in a text
    /// names the entity a branch not updated yet still has under its Branch ID.
    aliases: Vec<IdAlias>,
}

impl Model {
    fn of(project: &OpenProject) -> Self {
        let snapshot = &project.snapshot;
        Self {
            aliases: project.id_aliases.clone(),
            components: snapshot
                .objects()
                .iter()
                .map(|object| object.id().to_string())
                .collect(),
            merges: read_merge_logs(snapshot),
        }
    }

    /// The component of the open model the reference `#id`, written at `written_at`
    /// (RFC 3339), names: `id` itself while the open model has it; else `id` under the ID
    /// each merge since then gave it, one after the other, on the branch it merged from
    /// ([`resolve_old_id`], M8), and a Branch ID under the Main ID it got ([`current_id`],
    /// ADR 0019); `None` if the model has none.
    fn current(&self, id: &str, written_at: &str) -> Option<String> {
        if self.components.contains(id) {
            return Some(id.to_string());
        }
        // Compared as points in time, whatever the notation (fractions of a second, an offset);
        // a time that cannot be read counts as before every merge.
        let written_at = rfc3339_instant(written_at);
        let id = self
            .merges
            .iter()
            .filter(|merge| written_at < rfc3339_instant(merge.time()))
            .fold(id.to_string(), |id, merge| {
                resolve_old_id(slice::from_ref(merge), &id, merge.source())
            });
        let id = current_id(&self.merges, &id);
        if self.components.contains(&id) {
            return Some(id);
        }
        // `main` knows the Main ID of an object this branch has under its Branch ID.
        IdAlias::find(&self.aliases, &id)
            .map(|alias| alias.record_id().to_string())
            .filter(|record| self.components.contains(record))
    }
}

fn github_issue(
    issue: &HostIssue,
    comments: Option<&Vec<HostComment>>,
    model: &Model,
) -> GithubIssue {
    let written_at = issue.created_at.as_str();
    GithubIssue {
        number: issue.number,
        title: parts(&issue.title, written_at, model),
        body: parts(&issue.body, written_at, model),
        open: issue.open,
        author: issue.author.clone(),
        labels: issue.labels.clone(),
        url: issue.url.clone(),
        comments: comments.map(|comments| {
            comments
                .iter()
                .map(|comment| github_comment(comment, model))
                .collect()
        }),
    }
}

fn github_comment(comment: &HostComment, model: &Model) -> GithubIssueComment {
    GithubIssueComment {
        author: comment.author.clone(),
        body: parts(&comment.body, &comment.created_at, model),
    }
}

/// `text`, written at `written_at`, cut into plain text and references (see the module).
fn parts(text: &str, written_at: &str, model: &Model) -> Vec<IssueTextPart> {
    let characters: Vec<char> = text.chars().collect();
    let is_id = |c: char| c.is_alphanumeric() || c == '-' || c == '_' || c == '~';
    let mut parts = Vec::new();
    let mut plain = String::new();
    let mut at = 0;
    while at < characters.len() {
        let after_word = at > 0 && characters[at - 1].is_alphanumeric();
        if characters[at] != '#' || after_word {
            plain.push(characters[at]);
            at += 1;
            continue;
        }
        // The ID: letters, digits, `-`, `_` and the `~` of a Branch ID (#456), beginning with a
        // letter or digit, not ending in `-` or `~`.
        let start = at + 1;
        let mut end = start;
        while end < characters.len() && is_id(characters[end]) {
            end += 1;
        }
        while end > start && matches!(characters[end - 1], '-' | '~') {
            end -= 1;
        }
        let id: String = characters[start..end].iter().collect();
        let reference = if end == start || !characters[start].is_alphanumeric() {
            None
        } else {
            reference(&id, written_at, model)
        };
        match reference {
            Some(reference) => {
                if !plain.is_empty() {
                    parts.push(IssueTextPart::Text {
                        text: mem::take(&mut plain),
                    });
                }
                parts.push(reference);
                at = end;
            }
            None => {
                plain.push('#');
                at += 1;
            }
        }
    }
    if !plain.is_empty() {
        parts.push(IssueTextPart::Text { text: plain });
    }
    parts
}

/// The reference `#id`: an issue for digits, a component in the model or one of the form of a
/// component; `None` for anything else.
fn reference(id: &str, written_at: &str, model: &Model) -> Option<IssueTextPart> {
    if id.bytes().all(|byte| byte.is_ascii_digit()) {
        return id
            .parse()
            .ok()
            .map(|number| IssueTextPart::Issue { number });
    }
    let current = model.current(id, written_at);
    (current.is_some() || is_component_id(id)).then(|| IssueTextPart::Component {
        id: id.to_string(),
        current,
    })
}

/// Whether `id` has the form of the ID of a component: a Main ID or a Branch ID with the
/// prefix of a Component Kind, e.g. `wall-001` or `wall~DV-7f3k9q` (#456).
fn is_component_id(id: &str) -> bool {
    IdForm::of(id).is_some_and(|form| {
        ComponentKind::KNOWN
            .iter()
            .filter_map(component_module)
            .any(|module| module.id_prefix() == form.prefix())
    })
}
