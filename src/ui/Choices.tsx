import { useId } from "react";
import type { ReactNode } from "react";

import styles from "./Choices.module.css";
import { Icon } from "./Icon";

export type Choice<Id extends string> = {
  id: Id;
  name: string;
  /** What kind of thing it is, in small print under the name. */
  about?: string;
  /** Something about it that is so just now. */
  note?: string | null;
  /** A button in front of it, for something else than choosing it. */
  button?: ReactNode;
};

type Props<Id extends string> = {
  label: string;
  choices: readonly Choice<Id>[];
  chosen: Id | undefined;
  onChoose: (id: Id) => void;
};

/** One of several, each a row to press. The chosen one has a check mark. */
export function Choices<Id extends string>({ label, choices, chosen, onChoose }: Props<Id>) {
  const group = useId();
  return (
    <div className={styles.choices} role="radiogroup" aria-label={label}>
      {choices.map(({ id, name, about, note, button }) => (
        <div key={id} className={styles.row} data-tall={about !== undefined}>
          {button}
          <label>
            <input
              type="radio"
              name={group}
              value={id}
              checked={id === chosen}
              onChange={() => onChoose(id)}
            />
            <span className={styles.words}>
              <span className={styles.name}>{name}</span>{" "}
              {about !== undefined && <span className={styles.about}>{about}</span>}
            </span>{" "}
            {typeof note === "string" && <span className={styles.note}>{note}</span>}
            <span className={styles.check}>
              <Icon name="check" />
            </span>
          </label>
        </div>
      ))}
    </div>
  );
}
