import { useId } from "react";
import type { ReactNode } from "react";

import styles from "./Choices.module.css";
import { Icon } from "./Icon";
import { Scroller } from "./Scroller";

export type Choice<Id extends string> = {
  id: Id;
  name: string;
  /** What kind of thing it is, in small print under the name. */
  about?: string;
  /** Something about it that is so just now. */
  note?: string | null;
  /** A button in front of it, for something else than choosing it. */
  button?: ReactNode;
  /** It cannot be chosen just now. `about` says why. */
  disabled?: boolean;
};

type Props<Id extends string> = {
  label: string;
  choices: readonly Choice<Id>[];
  chosen: Id | undefined;
  onChoose: (id: Id) => void;
  /** The one that is chosen was pressed once more. */
  onChooseAgain?: (id: Id) => void;
};

/** One of several, each a row to press. The chosen one has a check mark. */
export function Choices<Id extends string>(props: Props<Id>) {
  const { label, choices, chosen, onChoose, onChooseAgain } = props;
  const group = useId();
  return (
    <Scroller className={styles.choices} role="radiogroup" aria-label={label}>
      {choices.map(({ id, name, about, note, button, disabled = false }) => (
        <div key={id} className={styles.row} data-tall={button !== undefined}>
          {button}
          <label>
            <input
              type="radio"
              name={group}
              value={id}
              checked={id === chosen}
              disabled={disabled}
              onChange={() => onChoose(id)}
              onClick={() => id === chosen && onChooseAgain?.(id)}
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
    </Scroller>
  );
}
