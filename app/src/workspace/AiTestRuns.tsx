import type { AiChatSummary } from "../backend/BackendClient";
import type { AiTestRun } from "../backend/bindings";
import { SymbolButton } from "../layout/SymbolButton";
import { chatDate, chatDay } from "./AiChat";
import "./AiTestRuns.css";

/** A row of the history that is a conversation of a test run (#297). */
export type TestChatSummary = AiChatSummary & { readonly testRun: AiTestRun };

/** The rows of the history that are conversations of a test run. */
export function testChats(rows: readonly AiChatSummary[]): TestChatSummary[] {
  return rows.filter((row): row is TestChatSummary => row.testRun != null);
}

/** The rows of the history that are conversations of a user. */
export function userChats(rows: readonly AiChatSummary[]): AiChatSummary[] {
  return rows.filter((row) => row.testRun == null);
}

/** The mark of a test order: ✓ if it was met, ✗ if not. */
function mark(success: boolean): string {
  return success ? "✓" : "✗";
}

/** The conversations of one run. */
interface RunGroup {
  run: string;
  rows: TestChatSummary[];
}

/** Groups `rows` (the newest first) by run, the run with the newest conversation first. */
function groupRuns(rows: readonly TestChatSummary[]): RunGroup[] {
  const groups: RunGroup[] = [];
  for (const row of rows) {
    const group = groups.find((other) => other.run === row.testRun.run);
    if (group === undefined) {
      groups.push({ run: row.testRun.run, rows: [row] });
    } else {
      group.rows.push(row);
    }
  }
  // Within a run the orders stand as they were played: the oldest first.
  for (const group of groups) {
    group.rows.reverse();
  }
  return groups;
}

/** What a run played, in words: its milestone, or the orders it names. */
function playedText(test: AiTestRun): string {
  return test.selection.milestone == null
    ? `Aufträge: ${test.selection.ids.join(", ")}`
    : `Meilenstein ${test.selection.milestone}`;
}

/**
 * The runs of the test orders (#297), the newest first: the date, what was played, the model
 * and how many orders were met, and below the conversations with order, category and ✓/✗.
 * `asking` names what waits for the answer of the user: a conversation by its ID, a run as
 * `run:<ID>`.
 */
export function TestRunList({
  rows,
  asking,
  onAsk,
  onRead,
  onDelete,
  onDeleteRun,
}: {
  rows: readonly TestChatSummary[];
  asking: string | null;
  onAsk: (what: string | null) => void;
  onRead: (id: string) => void;
  onDelete: (id: string) => Promise<boolean>;
  onDeleteRun: (ids: readonly string[]) => Promise<boolean>;
}) {
  return (
    <ul className="ai-chat-history-list" aria-label="Testläufe">
      {groupRuns(rows).map((group) => {
        const first = group.rows[0];
        const day = chatDay(first.started);
        const met = group.rows.filter((row) => row.testRun.success).length;
        const key = `run:${group.run}`;
        return (
          <li key={group.run} className="ai-test-run" aria-label={`Testlauf vom ${day}`}>
            {asking === key ? (
              <div role="group" aria-label="Löschen bestätigen" className="ai-chat-confirm">
                <span>{`Testlauf vom ${day} mit ${group.rows.length} Gesprächen löschen?`}</span>
                <button
                  type="button"
                  className="btn"
                  onClick={() => {
                    onAsk(null);
                    void onDeleteRun(group.rows.map((row) => row.id));
                  }}
                >
                  Löschen
                </button>
                <button type="button" className="btn" onClick={() => onAsk(null)}>
                  Abbrechen
                </button>
              </div>
            ) : (
              <div className="ai-test-run-head">
                <div className="ai-test-run-title">
                  <span className="ai-chat-history-date">{chatDate(first.started)}</span>
                  <span className="ai-chat-history-meta">
                    {[
                      playedText(first.testRun),
                      [first.provider, first.model].filter(Boolean).join(" · "),
                      `${met} von ${group.rows.length} erreicht`,
                    ]
                      .filter((part) => part !== "")
                      .join(" · ")}
                  </span>
                </div>
                <SymbolButton
                  icon="delete"
                  name={`Testlauf vom ${day} löschen`}
                  size={16}
                  className="btn ai-chat-history-delete"
                  onClick={() => onAsk(key)}
                />
              </div>
            )}
            <ul className="ai-chat-history-list ai-test-run-orders">
              {group.rows.map((row) => (
                <li key={row.id} className="ai-chat-history-item">
                  {asking === row.id ? (
                    <div role="group" aria-label="Löschen bestätigen" className="ai-chat-confirm">
                      <span>{`Testgespräch ${row.testRun.task.id} löschen?`}</span>
                      <button
                        type="button"
                        className="btn"
                        onClick={() => {
                          onAsk(null);
                          void onDelete(row.id);
                        }}
                      >
                        Löschen
                      </button>
                      <button type="button" className="btn" onClick={() => onAsk(null)}>
                        Abbrechen
                      </button>
                    </div>
                  ) : (
                    <>
                      <button
                        type="button"
                        className="btn ai-chat-history-open"
                        aria-label={`Testgespräch ${row.testRun.task.id} vom ${chatDay(row.started)} lesen`}
                        onClick={() => onRead(row.id)}
                      >
                        <span className="ai-chat-history-date">
                          {`${mark(row.testRun.success)} ${row.testRun.task.id}`}
                        </span>
                        <span className="ai-chat-history-meta">{row.testRun.task.category}</span>
                      </button>
                      <SymbolButton
                        icon="delete"
                        name={`Testgespräch ${row.testRun.task.id} löschen`}
                        size={16}
                        className="btn ai-chat-history-delete"
                        onClick={() => onAsk(row.id)}
                      />
                    </>
                  )}
                </li>
              ))}
            </ul>
          </li>
        );
      })}
    </ul>
  );
}

/** The order of a test conversation that is read: its ID, category and whether it was met. */
export function ReadingTestRun({ test }: { test: AiTestRun }) {
  return (
    <p className="ai-test-run-order" role="note">
      {`Auftrag ${test.task.id} · ${test.task.category} · ${mark(test.success)}`}
    </p>
  );
}

/**
 * The other runs of the order that is read (#297), the newest first, each with date and ✓/✗;
 * a click opens its conversation.
 */
export function OtherRuns({
  rows,
  onRead,
}: {
  rows: readonly AiChatSummary[];
  onRead: (id: string) => void;
}) {
  return (
    <ul
      className="ai-chat-history-list ai-test-run-others"
      aria-label="Frühere Ergebnisse dieses Auftrags"
    >
      {rows.map((row) => (
        <li key={row.id} className="ai-chat-history-item">
          <button
            type="button"
            className="btn ai-chat-history-open"
            aria-label={`Lauf vom ${chatDay(row.started)} lesen`}
            onClick={() => onRead(row.id)}
          >
            <span className="ai-chat-history-date">
              {`${chatDay(row.started)} ${mark(row.testRun?.success === true)}`}
            </span>
          </button>
        </li>
      ))}
    </ul>
  );
}
