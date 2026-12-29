import { useEffect, useState, type FormEvent } from "react";

import type {
  AiAccount,
  AiKeyCheck,
  AiPrice,
  AiProviderInfo,
  AiServer,
  AiUsageRow,
} from "../backend/BackendClient";
import { useAction, useDialog, useLayoutContract } from "../layout/contract";
import { maskedKey, useAiAccounts, type AiAccounts } from "./AiAccounts";
import { useAiProviders, type AiProviders } from "./AiModels";
import { GithubAccountGroup, useGithubSignInDialog, type StartedSignIn } from "./GithubAccount";
import {
  formatCost,
  formatTokens,
  priceText,
  useAiUsageAndPrices,
  type AiPriceValues,
  type AiUsageAndPrices,
} from "./AiUsage";
import "./AccountsDialog.css";

/** The id of the dialog „Konten“ with the layout contract, and of its action. */
export const ACCOUNTS_DIALOG = "accounts";

/** Title of the dialog „Konten“. */
export const ACCOUNTS_TITLE = "Konten";

/**
 * Offers „Konten“ as an action of the menu „Einstellungen“ while the calling component is
 * mounted, and registers its dialog as {@link ACCOUNTS_DIALOG}: the action opens it, and so
 * does the KI-Chat. The dialog of the GitHub sign-in (#409) takes its place while it runs and
 * goes back to it.
 */
export function useAccountsAction(): void {
  const contract = useLayoutContract();
  const openGithubSignIn = useGithubSignInDialog(() => contract.openDialog(ACCOUNTS_DIALOG));
  useDialog({
    id: ACCOUNTS_DIALOG,
    title: ACCOUNTS_TITLE,
    component: <AccountsDialog onGithubSignIn={openGithubSignIn} />,
  });
  useAction({
    id: ACCOUNTS_DIALOG,
    label: ACCOUNTS_TITLE,
    menu: "settings",
    title: "GitHub-Konto und API-Keys der KI-Anbieter",
    run: () => contract.openDialog(ACCOUNTS_DIALOG),
  });
}

/**
 * The dialog „Konten“ (#218), registered as {@link ACCOUNTS_DIALOG}: the settings of the user
 * for the AI and the account at GitHub (#409, the group „GitHub“ first, see
 * {@link GithubAccountGroup}; „Mit GitHub anmelden“ opens the sign-in with `onGithubSignIn`), not of
 * the project. The section „API-Keys“ has a group per provider that takes
 * a key: whether one is set, only masked („API-Key gesetzt: ••••abcd“, the last four
 * characters), a password field to set or replace it, „Entfernen“, which asks first, and
 * „Prüfen“, which sends the provider a short request and shows ✓ or ✗ with the message of
 * the kind of failure. The key goes to the backend and into the keychain of the operating
 * system and never comes back. A local OpenAI-compatible server (#219) has „Adresse“ and
 * „Modellname“ in its group as well, its key is optional. Every change takes place at once;
 * „Schließen“ and Escape close the dialog. Further sections follow the keys: the standard
 * model per provider (#220, see {@link DefaultModels}), usage and prices (#231).
 */
export function AccountsDialog({
  onGithubSignIn,
}: {
  onGithubSignIn: (started: StartedSignIn) => void;
}) {
  const contract = useLayoutContract();
  const accounts = useAiAccounts();
  const models = useAiProviders();
  const usage = useAiUsageAndPrices();
  return (
    <div className="dialog-form accounts-form">
      <GithubAccountGroup onSignIn={onGithubSignIn} />
      <section className="accounts-section" aria-label="API-Keys">
        <h3 className="accounts-heading">API-Keys</h3>
        {accounts.accounts?.length === 0 ? (
          <p className="accounts-empty">Kein KI-Anbieter braucht einen API-Key.</p>
        ) : null}
        {accounts.accounts?.map((account) => (
          <AccountKey key={account.provider} account={account} accounts={accounts} />
        ))}
      </section>
      <DefaultModels models={models} />
      <UsageTables usage={usage} />
      <PriceList usage={usage} />
      {accounts.error === null ? null : (
        <p className="dialog-refusal" role="alert">
          {accounts.error}
        </p>
      )}
      <div className="dialog-buttons">
        <button type="button" className="btn" onClick={() => contract.closeDialog(ACCOUNTS_DIALOG)}>
          Schließen
        </button>
      </div>
    </div>
  );
}

/**
 * The section „Standardmodelle“ (#220): per provider the model a new chat starts with. The
 * field offers the models of the provider's adapter and takes any other name; „Übernehmen“
 * sets it, „Zurücksetzen“ takes the choice back, so the adapter's standard model counts
 * again. It lies in the user-local folder, never in the project.
 */
function DefaultModels({ models }: { models: AiProviders }) {
  if (models.providers.length === 0) {
    return null;
  }
  return (
    <section className="accounts-section" aria-label="Standardmodelle">
      <h3 className="accounts-heading">Standardmodelle</h3>
      {models.providers.map((provider) => (
        <DefaultModel key={provider.id} provider={provider} models={models} />
      ))}
    </section>
  );
}

/**
 * The section „Verbrauch“ (#231): the tokens of the orders and their estimated costs per day
 * and per month for each provider, the latest first. The costs follow the price list below.
 * The usage lies in the user-local folder, never in the project.
 */
function UsageTables({ usage }: { usage: AiUsageAndPrices }) {
  return (
    <section className="accounts-section" aria-label="Verbrauch">
      <h3 className="accounts-heading">Verbrauch</h3>
      {usage.usage === null || usage.usage.days.length === 0 ? (
        <p className="accounts-empty">Noch kein Verbrauch.</p>
      ) : (
        <>
          <UsageTable label="Verbrauch pro Tag" first="Tag" rows={usage.usage.days} />
          <UsageTable label="Verbrauch pro Monat" first="Monat" rows={usage.usage.months} />
          <p className="accounts-default-model-note">
            Die Kosten sind Schätzungen nach der Preisliste; ein Tag ist ein Tag in UTC. „Tokens
            ein“ enthält die aus dem Cache des Anbieters gelesenen und in ihn geschriebenen.
          </p>
        </>
      )}
    </section>
  );
}

function UsageTable({ label, first, rows }: { label: string; first: string; rows: AiUsageRow[] }) {
  return (
    <table className="accounts-table" aria-label={label}>
      <thead>
        <tr>
          <th scope="col">{first}</th>
          <th scope="col">Anbieter</th>
          <th scope="col">Tokens ein</th>
          <th scope="col">aus Cache</th>
          <th scope="col">in Cache</th>
          <th scope="col">Tokens aus</th>
          <th scope="col">Kosten</th>
        </tr>
      </thead>
      <tbody>
        {rows.map((row) => (
          <tr key={`${row.period}/${row.provider}`}>
            <td>{row.period}</td>
            <td>{row.providerName}</td>
            <td>{formatTokens(row.input)}</td>
            <td>{formatTokens(row.cacheRead ?? 0)}</td>
            <td>{formatTokens(row.cacheWrite ?? 0)}</td>
            <td>{formatTokens(row.output)}</td>
            <td>{formatCost(row.cost)}</td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}

/** The prices of a model in the price list, with the name of each field. */
const PRICE_FIELDS = [
  ["input", "ein"],
  ["output", "aus"],
  ["cacheRead", "Cache lesen"],
  ["cacheWrite", "Cache schreiben"],
] as const;

/**
 * The section „Preisliste“ (#231): per model what a million tokens cost in and out, read from
 * the provider's cache and written to it (#516), in US dollars. The prices are shipped with the
 * day they were checked; „Übernehmen“ sets a price, „Preisliste zurücksetzen“ takes every change
 * back.
 */
function PriceList({ usage }: { usage: AiUsageAndPrices }) {
  const [refusal, setRefusal] = useState<string | null>(null);
  if (usage.prices === null) {
    return null;
  }
  const { prices } = usage;
  return (
    <section className="accounts-section" aria-label="Preisliste">
      <h3 className="accounts-heading">Preisliste</h3>
      <p className="accounts-default-model-note">
        US-Dollar je Million Tokens, Stand {prices.asOf}. Ein Modell ohne Preis kostet nichts.
        Sehr lange Anfragen kosten bei manchen Modellen mehr; die Schätzung rechnet das mit. Ein
        geänderter Preis gilt für jede Länge.
      </p>
      {prices.prices.map((price) => (
        <PriceRow key={price.model} price={price} usage={usage} onRefusal={setRefusal} />
      ))}
      <div className="accounts-buttons">
        <button
          type="button"
          className="btn"
          onClick={() => void usage.resetPrices().then(setRefusal)}
        >
          Preisliste zurücksetzen
        </button>
      </div>
      {refusal === null ? null : (
        <p className="dialog-refusal" role="alert">
          {refusal}
        </p>
      )}
    </section>
  );
}

function PriceRow({
  price,
  usage,
  onRefusal,
}: {
  price: AiPrice;
  usage: AiUsageAndPrices;
  onRefusal: (message: string | null) => void;
}) {
  // What the user typed into each field; without an entry the price as the core has it.
  const [typed, setTyped] = useState<Partial<Record<keyof AiPriceValues, string>>>({});
  const dirty = Object.keys(typed).length > 0;

  async function apply() {
    const value = (key: keyof AiPriceValues) =>
      Number((typed[key] ?? priceText(price[key])).replace(",", "."));
    const message = await usage.setPrice(price.model, {
      input: value("input"),
      output: value("output"),
      cacheRead: value("cacheRead"),
      cacheWrite: value("cacheWrite"),
    });
    onRefusal(message);
    if (message === null) {
      setTyped({});
    }
  }

  return (
    <div role="group" aria-label={`Preis ${price.name}`} className="accounts-price">
      <span className="accounts-default-model-name">{price.name}</span>
      {PRICE_FIELDS.map(([key, label]) => (
        <label key={key} className="accounts-price-label">
          {label}
          <input
            className="field-input accounts-price-field"
            aria-label={`Preis ${label} für ${price.name}`}
            inputMode="decimal"
            autoComplete="off"
            value={typed[key] ?? priceText(price[key])}
            onChange={(event) => setTyped({ ...typed, [key]: event.target.value })}
          />
        </label>
      ))}
      <button type="button" className="btn" disabled={!dirty} onClick={() => void apply()}>
        Übernehmen
      </button>
      {price.changed ? <span className="accounts-price-changed">geändert</span> : null}
    </div>
  );
}

/** The row of one provider in the section „Standardmodelle“. */
function DefaultModel({ provider, models }: { provider: AiProviderInfo; models: AiProviders }) {
  // What the user typed; `null`: the standard model as the core has it.
  const [draft, setDraft] = useState<string | null>(null);
  const [refusal, setRefusal] = useState<string | null>(null);
  const shown = draft ?? provider.defaultModel;
  const list = `accounts-models-${provider.id}`;

  async function set(model: string | null) {
    const message = await models.setDefaultModel(provider.id, model);
    setRefusal(message);
    if (message === null) {
      setDraft(null);
    }
  }

  return (
    <div role="group" aria-label={`Standardmodell ${provider.name}`} className="accounts-default-model">
      <span className="accounts-default-model-name">{provider.name}</span>
      <input
        className="field-input"
        aria-label={`Standardmodell für ${provider.name}`}
        list={list}
        autoComplete="off"
        spellCheck={false}
        placeholder="Standardmodell des Anbieters"
        value={shown}
        onChange={(event) => setDraft(event.target.value)}
      />
      <datalist id={list}>
        {provider.models.map((model) => (
          <option key={model.id} value={model.id} label={model.name} />
        ))}
      </datalist>
      <button
        type="button"
        className="btn"
        disabled={draft === null || draft === provider.defaultModel}
        onClick={() => void set(draft)}
      >
        Übernehmen
      </button>
      <button type="button" className="btn" onClick={() => void set(null)}>
        Zurücksetzen
      </button>
      {provider.modelsAsOf === "" ? null : (
        <p className="accounts-default-model-note">Modellliste vom {provider.modelsAsOf}</p>
      )}
      {refusal === null ? null : (
        <p className="dialog-refusal" role="alert">
          {refusal}
        </p>
      )}
    </div>
  );
}

/** The group of one provider in the dialog „Konten“. */
function AccountKey({ account, accounts }: { account: AiAccount; accounts: AiAccounts }) {
  const [confirming, setConfirming] = useState(false);
  const [check, setCheck] = useState<AiKeyCheck | null>(null);
  const [refusal, setRefusal] = useState<string | null>(null);

  async function remove() {
    setConfirming(false);
    setCheck(null);
    setRefusal(await accounts.removeKey(account.provider));
  }

  async function runCheck() {
    setCheck(null);
    setCheck(await accounts.check(account.provider));
  }

  return (
    <fieldset className="parameter-group accounts-account">
      <legend>{account.name}</legend>
      {account.server == null ? null : (
        <AccountServer account={account} server={account.server} accounts={accounts} />
      )}
      <p className="accounts-key-state">
        {account.keySet ? `API-Key gesetzt: ${maskedKey(account)}` : "Kein API-Key gesetzt"}
      </p>
      <AccountKeyField
        account={account}
        accounts={accounts}
        onSet={() => {
          setCheck(null);
          setRefusal(null);
        }}
        onRefusal={setRefusal}
      />
      {confirming ? (
        <div className="accounts-confirm">
          <p>API-Key für {account.name} entfernen?</p>
          <button type="button" className="btn" onClick={() => void remove()}>
            Ja, entfernen
          </button>
          <button type="button" className="btn" onClick={() => setConfirming(false)}>
            Behalten
          </button>
        </div>
      ) : (
        <div className="accounts-buttons">
          {account.keySet ? (
            <button type="button" className="btn" onClick={() => setConfirming(true)}>
              Entfernen
            </button>
          ) : null}
          <button type="button" className="btn" onClick={() => void runCheck()}>
            Prüfen
          </button>
        </div>
      )}
      <p
        className={`accounts-check ${check === null ? "" : check.ok ? "accounts-check-ok" : "accounts-check-failed"}`}
        role="status"
      >
        {check === null ? "" : `${check.ok ? "✓" : "✗"} ${check.message}`}
      </p>
      {refusal === null ? null : (
        <p className="dialog-refusal" role="alert">
          {refusal}
        </p>
      )}
    </fieldset>
  );
}

/**
 * The fields of a local server (#219) in its group: „Adresse“ and „Modellname“, typed in
 * freely, with „Speichern“. The core keeps them for the user, not in the project, and gives
 * them back trimmed, which the fields then show; its message for an address it refuses
 * stands under them. The local server is experimental, which its name says.
 */
function AccountServer({
  account,
  server,
  accounts,
}: {
  account: AiAccount;
  server: AiServer;
  accounts: AiAccounts;
}) {
  const [address, setAddress] = useState(server.address);
  const [model, setModel] = useState(server.model);
  const [refusal, setRefusal] = useState<string | null>(null);

  // What the core keeps is what the fields show, also after a change elsewhere.
  useEffect(() => {
    setAddress(server.address);
    setModel(server.model);
  }, [server.address, server.model]);

  async function save(event: FormEvent) {
    event.preventDefault();
    setRefusal(await accounts.setServer(account.provider, address, model));
  }

  return (
    <form className="accounts-server" onSubmit={(event) => void save(event)}>
      <label className="accounts-server-field">
        Adresse
        <input
          className="field-input"
          type="text"
          autoComplete="off"
          placeholder="http://localhost:11434/v1"
          value={address}
          onChange={(event) => setAddress(event.target.value)}
        />
      </label>
      <label className="accounts-server-field">
        Modellname
        <input
          className="field-input"
          type="text"
          autoComplete="off"
          placeholder="z. B. llama3.1"
          value={model}
          onChange={(event) => setModel(event.target.value)}
        />
      </label>
      <button type="submit" className="btn">
        Speichern
      </button>
      {refusal === null ? null : (
        <p className="dialog-refusal" role="alert">
          {refusal}
        </p>
      )}
    </form>
  );
}

/**
 * The password field „API-Key für <Anbieter>“ with „Setzen“ (or „Ersetzen“ while a key is
 * set): it hands the typed key to the backend and empties itself; the core's message of a
 * refused key goes to `onRefusal`. The dialog „Konten“ and the head of the chat use it.
 */
export function AccountKeyField({
  account,
  accounts,
  onSet,
  onRefusal,
}: {
  account: AiAccount;
  accounts: AiAccounts;
  onSet?: () => void;
  onRefusal: (message: string | null) => void;
}) {
  const [key, setKey] = useState("");
  const [busy, setBusy] = useState(false);

  async function submit(event: FormEvent) {
    event.preventDefault();
    if (busy || key.trim() === "") {
      return;
    }
    setBusy(true);
    try {
      const refusal = await accounts.setKey(account.provider, key);
      onRefusal(refusal);
      if (refusal === null) {
        setKey("");
        onSet?.();
      }
    } finally {
      setBusy(false);
    }
  }

  return (
    <form className="accounts-key" onSubmit={(event) => void submit(event)}>
      <input
        className="field-input"
        type="password"
        autoComplete="off"
        aria-label={`API-Key für ${account.name}`}
        placeholder={account.keyRequired ? "API-Key" : "API-Key (optional)"}
        value={key}
        onChange={(event) => setKey(event.target.value)}
      />
      <button type="submit" className="btn" disabled={busy || key.trim() === ""}>
        {account.keySet ? "Ersetzen" : "Setzen"}
      </button>
    </form>
  );
}
