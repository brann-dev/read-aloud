import { useId, useRef, useState } from "react";
import type { FormEvent, KeyboardEvent } from "react";

import { words } from "../words";
import { AddProblem } from "./AddProblem";
import { useAddSheet, WAYS } from "./AddProvider";
import type { Way } from "./AddProvider";
import styles from "./AddSheet.module.css";
import { ChooseFile } from "./ChooseFile";
import { toAddress } from "./clipboard";
import { firstLine } from "./firstLine";
import { hasWords } from "./hasWords";

/**
 * Laid over the page. The library and the player stay in reach, so it is not modal: what is
 * playing can be paused without giving up what was typed.
 */
export function AddSheet({ way }: { way: Way }) {
  const { open, close } = useAddSheet();
  const titleId = useId();
  const panelId = useId();

  function leave(event: KeyboardEvent): void {
    if (event.key !== "Escape" || event.defaultPrevented) return;
    event.preventDefault();
    close();
  }

  return (
    <section
      className={styles.sheet}
      data-way={way}
      role="dialog"
      aria-labelledby={titleId}
      onKeyDown={leave}
    >
      <header className={styles.head}>
        <h2 id={titleId}>{words.add.question}</h2>
        <button className="bare-button" type="button" onClick={close}>
          {words.cancel}
        </button>
      </header>
      <Tabs way={way} panelId={panelId} onWay={(next) => open({ way: next })} />
      <div id={panelId} className={styles.body} role="tabpanel" aria-label={words.add[way]}>
        {/* Each is drawn anew when it is chosen, and its field takes the focus. */}
        {way === "file" && <ChooseFile autoFocus />}
        {way === "text" && <TextForm />}
        {way === "link" && <LinkForm />}
        <AddProblem />
      </div>
    </section>
  );
}

type TabsProps = { way: Way; panelId: string; onWay: (way: Way) => void };

function Tabs({ way, panelId, onWay }: TabsProps) {
  const list = useRef<HTMLDivElement>(null);

  function turn(event: KeyboardEvent): void {
    const by = event.key === "ArrowRight" ? 1 : event.key === "ArrowLeft" ? -1 : 0;
    if (by === 0) return;
    // The arrows would move the voice.
    event.preventDefault();
    const to = WAYS[(WAYS.indexOf(way) + by + WAYS.length) % WAYS.length];
    if (to === undefined) return;
    onWay(to);
    // After the new panel has taken the focus for its field: whoever goes along the tabs
    // stays on them.
    requestAnimationFrame(() => {
      list.current?.querySelector<HTMLElement>(`[data-way="${to}"]`)?.focus();
    });
  }

  return (
    <div
      ref={list}
      className={styles.tabs}
      role="tablist"
      aria-label={words.add.ways}
      onKeyDown={turn}
    >
      {WAYS.map((one) => (
        <button
          key={one}
          type="button"
          role="tab"
          data-way={one}
          aria-selected={one === way}
          aria-controls={panelId}
          tabIndex={one === way ? 0 : -1}
          onClick={() => onWay(one)}
        >
          {words.add[one]}
        </button>
      ))}
    </div>
  );
}

function TextForm() {
  const { draft, busy, change, add } = useAddSheet();
  const [refused, setRefused] = useState(false);
  const whyId = useId();
  const { text } = draft;
  const title = draft.title ?? firstLine(text);
  const readable = hasWords(text);
  // An empty field says why it cannot be added only when somebody tries to.
  const why = !readable && (refused || text !== "");

  function submit(event: FormEvent): void {
    event.preventDefault();
    if (readable) add({ way: "text", text, title });
    else setRefused(true);
  }

  return (
    <form className={`${styles.form} ${styles.tall}`} onSubmit={submit}>
      <label className={`field ${styles.text}`}>
        {words.add.textField}
        <textarea
          autoFocus
          value={text}
          spellCheck={false}
          aria-invalid={why}
          aria-describedby={whyId}
          onChange={(event) => change({ text: event.target.value })}
        />
      </label>
      <label className="field">
        {words.add.titleField}
        <input
          type="text"
          value={title}
          onChange={(event) => change({ title: event.target.value })}
        />
      </label>
      <Submit able={readable && !busy} whyId={whyId} why={why ? words.add.noWords : null} />
    </form>
  );
}

function LinkForm() {
  const { draft, busy, change, add } = useAddSheet();
  const [refused, setRefused] = useState(false);
  const whyId = useId();
  const address = toAddress(draft.link);
  const why = address === null && refused;

  function submit(event: FormEvent): void {
    event.preventDefault();
    if (address !== null) add({ way: "link", url: address });
    else setRefused(true);
  }

  return (
    <form className={styles.form} noValidate onSubmit={submit}>
      <label className="field">
        {words.add.linkField}
        <input
          autoFocus
          type="url"
          inputMode="url"
          value={draft.link}
          aria-invalid={why}
          aria-describedby={whyId}
          onChange={(event) => change({ link: event.target.value })}
        />
      </label>
      <p className="small">{words.add.linkNote}</p>
      <Submit able={address !== null && !busy} whyId={whyId} why={why ? words.add.noLink : null} />
    </form>
  );
}

type SubmitProps = { able: boolean; whyId: string; why: string | null };

function Submit({ able, whyId, why }: SubmitProps) {
  return (
    <div className={styles.end}>
      {/* Not `disabled`: that would take it out of the tab order, with its reason. */}
      <button className="main-button big" type="submit" aria-disabled={!able}>
        {words.add.add}
      </button>
      <p id={whyId} role="alert">
        {why}
      </p>
    </div>
  );
}
