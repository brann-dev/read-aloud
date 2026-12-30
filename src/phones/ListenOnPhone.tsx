import { useMutation, useSuspenseQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { useEffect, useId, useRef, useState } from "react";

import { phonesQuery } from "../backend/live";
import { toProblem } from "../backend/problem";
import type { Phone, PhoneCode, PhoneDoor, Phones, Problem } from "../backend/types";
import { PageHead } from "../desk/PageHead";
import { useAnnounce, useAnnouncement } from "../ui/announcer";
import { AlertIcon, Icon } from "../ui/Icon";
import { ProblemText } from "../ui/ProblemText";
import { useWindowTitle } from "../ui/useWindowTitle";
import { words } from "../words";
import styles from "./ListenOnPhone.module.css";

/** At the computer: whether phones may listen, the way in for one, and those that are in. */
export function ListenOnPhone({ door }: { door: PhoneDoor }) {
  const { data: phones } = useSuspenseQuery(phonesQuery(door));
  const { listening, paired } = phones;
  const turn = useMutation({ mutationFn: (on: boolean) => door.turn(on) });
  const newCode = useMutation({ mutationFn: () => door.newCode() });
  const refused = turn.error ?? newCode.error;
  useWindowTitle(words.windowTitle(words.phones.title));

  // Whoever opens this page wants to let a phone in. The code is made when somebody looks at
  // it, and not before.
  const { mutate: showCode } = newCode;
  const waits = listening.state === "on" && listening.code === null;
  useEffect(() => {
    if (waits) showCode();
    // Only as the page opens: later on, a code that is gone has been used or is too old.
  }, []);

  return (
    <main className={styles.page}>
      <PageHead>
        <Link className={`bare-button ${styles.close}`} to="/">
          <Icon name="close" />
          {words.close}
        </Link>
      </PageHead>
      <div className={styles.scroll}>
        <div className={styles.inner}>
          <h1>{words.phones.title}</h1>
          <p className={styles.lede}>{words.phones.lede}</p>
          <label className={styles.turn}>
            <span>{words.phones.turnOn}</span>
            <input
              type="checkbox"
              role="switch"
              checked={listening.state !== "off"}
              onChange={({ target }) => turn.mutate(target.checked)}
            />
            <i />
          </label>
          <p className="small">{words.phones.needs}</p>
          {refused !== null && <Failed problem={toProblem(refused)} />}
          {listening.state === "failed" && (
            <Failed problem={listening.problem} onRetry={() => turn.mutate(true)} />
          )}
          {listening.state === "on" && (
            <LetIn
              address={listening.address}
              code={listening.code}
              newest={paired[0] ?? null}
              onNewCode={() => showCode()}
            />
          )}
          {paired.length > 0 && <Paired door={door} paired={paired} />}
        </div>
      </div>
    </main>
  );
}

function Failed({ problem, onRetry }: { problem: Problem; onRetry?: () => void }) {
  return (
    <div className={styles.failed} role="alert">
      <AlertIcon />
      <ProblemText problem={problem} says={words.phones.failed} />
      {onRetry !== undefined && (
        <button className="button" type="button" onClick={onRetry}>
          {words.tryAgain}
        </button>
      )}
    </div>
  );
}

type LetInProps = {
  address: string | null;
  code: PhoneCode | null;
  /** The phone that was let in last. */
  newest: Phone | null;
  onNewCode: () => void;
};

function LetIn({ address, code, newest, onNewCode }: LetInProps) {
  const titleId = useId();
  // Which phone was the last one when the picture was shown. If it is another one now, that
  // is the one that has used it.
  const [before, setBefore] = useState(newest?.id ?? null);
  const cameIn = newest !== null && newest.id !== before ? newest : null;
  const says = cameIn === null ? "" : words.phones.wasLetIn(cameIn.kind);
  useAnnouncement(says, "phones");

  // All of the picture must be on the screen for a camera, however low the window is.
  const way = useRef<HTMLDivElement>(null);
  const isShown = address !== null && code !== null;
  useEffect(() => {
    if (isShown) way.current?.scrollIntoView({ block: "nearest" });
  }, [isShown]);

  function showAnother(): void {
    setBefore(newest?.id ?? null);
    onNewCode();
  }

  return (
    <section className={styles.part} aria-labelledby={titleId}>
      <h2 id={titleId}>{words.phones.letIn}</h2>
      {address === null && <p>{words.phones.noNetwork}</p>}
      {address !== null && code !== null && (
        <div ref={way} className={styles.way}>
          <Picture code={code} />
          <div>
            <ol className={styles.steps}>
              {words.phones.steps.map((step) => (
                <li key={step}>{step}</li>
              ))}
            </ol>
            <p className="small">{words.phones.goodFor}</p>
            <FirewallNote />
          </div>
          <p className={styles.address}>
            {words.phones.addressIs} <b>{address}</b>
            <span className="small">{words.phones.addressNote}</span>
          </p>
        </div>
      )}
      {address !== null && code === null && (
        <div className={styles.again}>
          <p>{cameIn === null ? words.phones.noPicture : <b>{says}</b>}</p>
          <button className="button" type="button" onClick={showAnother}>
            {cameIn === null ? words.phones.newPicture : words.phones.anotherPhone}
          </button>
        </div>
      )}
    </section>
  );
}

/** Dark on light, also where the page is dark: not every camera reads it the other way. */
function Picture({ code }: { code: PhoneCode }) {
  return (
    <svg
      className={styles.picture}
      viewBox={`0 0 ${code.size} ${code.size}`}
      role="img"
      aria-label={words.phones.picture}
      shapeRendering="crispEdges"
    >
      <path d={code.path} />
    </svg>
  );
}

/** Only where the system asks. */
function FirewallNote() {
  const { userAgent } = navigator;
  if (userAgent.includes("Windows")) return <p className="small">{words.phones.windowsAsks}</p>;
  if (userAgent.includes("Macintosh")) return <p className="small">{words.phones.macAsks}</p>;
  return null;
}

function Paired({ door, paired }: { door: PhoneDoor; paired: Phones["paired"] }) {
  const titleId = useId();
  const announce = useAnnounce();
  const forget = useMutation({
    mutationFn: ({ id }: Phone) => door.forget(id),
    onSuccess: (_nothing, { kind }) => announce(words.phones.forgotten(words.phones.names[kind])),
  });
  return (
    <section className={styles.part} aria-labelledby={titleId}>
      <h2 id={titleId}>{words.phones.list}</h2>
      <ul className={styles.list} role="list">
        {paired.map((phone) => {
          const name = words.phones.names[phone.kind];
          const since = words.phones.since(dateOf(phone.pairedAt));
          return (
            <li key={phone.id}>
              <span className={styles.name}>{name}</span>
              <span className="small">{since}</span>
              <button
                className="button little"
                type="button"
                aria-label={words.phones.forgetName(name, since)}
                onClick={() => forget.mutate(phone)}
              >
                {words.phones.forget}
              </button>
            </li>
          );
        })}
      </ul>
      {forget.error !== null && <Failed problem={toProblem(forget.error)} />}
    </section>
  );
}

/** For example "29 December 2026", in the order of the words around it. */
function dateOf(ms: number): string {
  return new Date(ms).toLocaleDateString("en-GB", { day: "numeric", month: "long", year: "numeric" });
}
