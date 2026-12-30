# Issue workflow

How work goes from the issue tracker to `main`. Two people work in this repo in parallel, so branches and claims keep their work apart. Milestones, their order and the parallel strands live in `docs/plan.md`.

## Branches

- **One branch per milestone**: `m<x>-<slug>` (e.g. `m3-wand`, `p1-opencascade`), cut from `main`. It is the milestone's **integration branch**; `/implement-spec` uses it as such.
- **One commit per ticket** on that branch, carrying the ticket's test (CI- and docs-only tickets: see **While implementing**). Message `<type>: <ticket title> (#<n>)`, body `Closes #<n>`. A ticket built on its own worktree branch lands on the milestone branch as exactly one commit (`git merge --squash`, then commit with that message).
- **Milestone done:** PR `m<x>-<slug>` → `main`, merged with a merge commit (`gh pr merge --merge --delete-branch`) once CI is green, so `main` keeps one commit per ticket and a failing commit points at exactly one ticket.

## Before working on a ticket or switching milestones

1. **Check blockers.** `gh issue view <n> --json title,assignees,milestone` plus `gh api repos/{owner}/{repo}/issues/<n> --jq .issue_dependencies_summary` (fallback: the `Blocked by:` line in the body). An open blocker means the ticket is not on the **frontier**: stop, name the blocker, and list the frontier instead.
2. **Claim it.** `gh issue edit <n> --add-assignee @me`. A ticket assigned to someone else is theirs; pick another.
3. **Switch to the milestone branch.** Uncommitted work belongs to the branch it was made on: `git stash push -m "<that-branch>"` and `git stash pop` when returning there. Then `git switch m<x>-<slug>` if it exists, or `git switch main && git pull && git switch -c m<x>-<slug>`.

Done when: the ticket is unblocked, assigned to you, and `git branch --show-current` prints the milestone branch (or a worktree branch based on it).

## While implementing

- **Test-first, every ticket.** Each ticket adds at least one test that goes red without the change and green with it, at the seams in [ADR 0001](../adr/0001-teststrategie.md). Exception: a ticket that changes only CI configuration (`.github/`) or only documentation adds no test of its own; its evidence is the green CI run on the milestone PR, or the document itself, as named in its acceptance criteria.
- **Field names** marked "Beim Bauen festzulegen" in `Documentation/`: once the code fixes them, write them back into the documentation page that marks them, in the ticket's commit.
- **New tool or component kind:** follow the recipe in [`docs/agents/neues-werkzeug.md`](neues-werkzeug.md) step by step (rule *Werkzeug-Muster* in `docs/plan.md`); a kind without a tool has its own short way there. The milestone's "Fertig, wenn" checks every part of it.
- **IDs:** new objects get their IDs by the rules of the current branch (main ID on `main`, branch ID elsewhere; [ADR 0019](../adr/0019-id-system-branch-id-und-main-id.md), gebaut in M9.3). Both forms are valid in references; an ID is never reused, and there is no renumbering on merge. Tests take the random part from a fixed sequence, never from the system.
- **Tests of the affected areas, not everything** (decision of the user, 23.11.2026): after each ticket, the tests of the areas it touches are green on the milestone branch: the changed Rust crates and the crates that depend on them and are affected (`clippy` for the same crates), and, only if `app/` changed, `npm run typecheck` plus the Vitest files related to the changed files (`vitest related`). Tests of areas the ticket does not touch do not run. The full suites (Rust workspace, `clippy --workspace`, `npm test`) run once at the end of the milestone before its PR, and CI runs them on the PR. Then report the **frontier**.

## Frontier

The frontier is the set of open tickets that can start right now: no open blocker and no assignee. Query it with `gh issue list --milestone <Mx> --state open --json number,title,assignees` and drop tickets with open blockers. Across milestones, `docs/plan.md` shows which milestones are unblocked.

When reporting it, sort into:

- **Parallel:** tickets or milestones that share no open blocker and sit in different strands in `docs/plan.md`. These can run at the same time, by two people or two sessions in separate worktrees.
- **Sequential:** work that waits on something open, named with what it waits on.

## Autopilot

When milestones run in lanes under `/leitstand` and `/lane` (see `docs/agents/autopilot.md`), the rules above still hold, with these changes: specs are written one section ahead by `fw-spec` and approved at a checkpoint (label `ready-for-human` until then); `fw-tickets` publishes without a quiz; a milestone branch may start from a blocker's integration branch once that blocker's anchor tickets are merged, and reaches `main` only after all its blockers (rules R1–R10 in `docs/plan-woche.md`); only the Leitstand merges to `main` and edits `docs/plan.md`; cargo and app runs go through `tools/autopilot/occtcargo.sh` and `tools/autopilot/fwlock.sh`.

## Status of a milestone

Every spec issue starts with a **Status** section: the date, what is already done (from earlier milestones and from its own tickets), and a table of its tickets with their state. Whoever creates or closes a ticket, or adds an addendum, updates that section and the milestone's row in the overview of `docs/plan.md` (offen · Spec · Tickets · in Arbeit · fertig).

## New improvements and extensions

A new improvement or extension (from `verbesserungen_*.md`, a review, or a conversation) is assigned to a milestone **right away**, never collected:

1. **Belongs to an open milestone:** add it to that milestone's *Umfang* in `docs/plan.md`, linking the documentation. If the milestone already has a spec, add it there as a dated addendum and open a ticket in its GitHub milestone.
2. **Belongs to a finished milestone, or needs implementing now** because it blocks or disturbs the current work: create an **intermediate milestone** `M<x>.<n>` (like M2.1 and M3.1) with a row in the overview, a section with goal, scope, "Fertig, wenn" and docs, an edge in the diagram, and a GitHub milestone.
3. Mark the entry in the notes file with the date and a link to the milestone or ticket.

## KI-Testaufträge

**Decision of 02.11.2026, refined 22.11.2026:** the **structure** of the AI (agent loop, memory, how context and overview are built, AI Change Set, and how test orders are run: runner, archive, comment) is no longer changed outside the AI Harness (milestone M23 in `docs/plan.md`); what M10 and M3.8 built serves it as reference. **Tool use is not part of it:** every milestone that brings a tool or component kind also makes it fully usable by the AI in that milestone (rule *KI-Werkzeuge je Werkzeug* in `docs/plan.md`): a command to create it, the edit commands, its key figures in the overview and in `read_component`/`select_by_criteria`, and its terms, fields and rules in `describe_type`/`AGENTS.md` with a golden test.

**Test orders per tool milestone (decision of 22.11.2026, rule *Testaufträge je Werkzeug-Meilenstein* in `docs/plan.md`):** every milestone that brings a tool or component kind adds its own test orders to `fixtures/ai-tasks/tasks.json`, with its milestone in `milestone`. The first was M5.1 (`decke-fenster-tuer`: a slab over the room, a window in the south wall and a door in the east wall, then the window wider and the door moved). Tests without network (scripted model answer) only check the wiring and do not count as AI tests; the real test is the run of the new orders against Haiku 5.5.

The AI test orders (see `Documentation/software-architektur/ki-inventar.md`) are a normal test that the coordinator (Claude) runs **at the end of every milestone that brings a tool or component kind or touches the AI**. Never automatically, never in the CI, never from the UI, and never by an implementer: a run costs money and needs an API key.

- **Real AI tests run only against the real API and only with Haiku 5.5** (decision of the user, 22.11.2026): the run uses the fixed model `claude-haiku-5-5` (constant `MODEL` in `crates/ai-tasks/tests/claude.rs`, no variable). Tests without network (scripted model answer) stay as a check of the wiring; they do not count as AI tests. **Budget since CP0 (28.12.2026):** at most 25 USD for now across all runs, Haiku 5.5 plus at most 10 % of the cost with Sonnet; until the runner can choose the model, runs stay on Haiku only.
- **Only the new orders run.** Each order has a `milestone` (the one in which it came in) and a `category`. The coordinator runs the orders of the milestone with `FORMWERK_AI_TASKS_MILESTONE=<Mx>` (**Haiku 5.5 only**, at most 5 USD) and enters the result in the AI inventory.
  - In M3.8 every order carries `M3.8`: the field came with M3.8, so the orders from before got it too, and `FORMWERK_AI_TASKS_MILESTONE=M3.8` plays all of them. The run of the new orders of M3.8 on 02.11.2026 therefore picked the 15 new ones by `FORMWERK_AI_TASKS_IDS` (the call is in the AI inventory). From the next milestone on, its own milestone selects just its new orders.
- **Whoever brings a tool or changes the AI adds fitting orders** to `tasks.json`, with their own milestone. The tests without network check every order, new ones too.
- **Only what the current version has.** An order tests only tools, commands and settings the app has now: those of the finished milestones in `docs/plan.md` and the tools of the UI. What a later milestone brings is tested only there; windows and doors are allowed since M5. The project the orders start from (`fixtures/ai-tasks/project/`) has only such components too; a test without network (`the_orders_test_only_what_the_app_has_now_so_walls_windows_doors_and_slabs`) checks it.
- **Old orders run only on explicit request**, picked by `FORMWERK_AI_TASKS_IDS=<id,…>`. Without one of the two variables the run stops before it sends anything and names the milestones and ids there are.
- **Every order becomes a conversation in the archive of the app** (#296), in the user data folder of the app (or the one `FORMWERK_AI_TASKS_USER_DATA` names), with `testRun` and the checks as ✓/✗ lines. Nothing else of that folder changes: each order runs with a temporary user data folder of its own (no recent projects, no usage), and only its conversation goes into the archive. In the app such a conversation is only read, never continued. After the run the project the orders start from lies in `ai/tests/project/` of that folder: open it in the app and read the runs in the history. The result file in `target/ai-tasks/` names the path.
- **After each order the AI comments on it** (#300). Once the expectation is checked, the run sends one follow-up request in Ask Mode (it changes nothing; the text is the constant `COMMENT_REQUEST` in `tests/support/ai_tasks.rs`) and asks three short sections: *Fundorte* (which information came from where: tool with component, path, type name, field), *Fehlte* and *Vorschlag* (how the context would have been quicker to find). The comment never changes whether the order is met; its costs count against the budget, and with the budget reached it is left out and noted. It lies in `testRun.comment` (the history shows it under „Kommentar der KI“) and per run in `ai/tests/kommentare/<ID of the run>.md` of the user data folder, one section per order; the result file in `target/ai-tasks/` names that path (`comments`). The coordinator collects the comments by hand from there; **evaluating them is a matter for the AI Harness**, until then they are only gathered.
