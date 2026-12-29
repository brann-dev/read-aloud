import { useId } from "react";

import styles from "./Choices.module.css";

export type Choice<Id extends string> = { id: Id; name: string; about?: string };

type Props<Id extends string> = {
  label: string;
  choices: readonly Choice<Id>[];
  chosen: Id | undefined;
  onChoose: (id: Id) => void;
};

export function Choices<Id extends string>({ label, choices, chosen, onChoose }: Props<Id>) {
  const group = useId();
  return (
    <div className={styles.choices} role="radiogroup" aria-label={label}>
      {choices.map(({ id, name, about }) => (
        <label key={id}>
          <input
            type="radio"
            name={group}
            value={id}
            checked={id === chosen}
            onChange={() => onChoose(id)}
          />
          <span className={styles.name}>{name}</span>
          {about !== undefined && <span className={styles.about}>{about}</span>}
        </label>
      ))}
    </div>
  );
}
