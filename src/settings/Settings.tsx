import { Link } from "@tanstack/react-router";
import type { ReactNode } from "react";
import { useId } from "react";

import { version } from "../../package.json";
import { useBackend } from "../backend/context";
import { PageHead } from "../desk/PageHead";
import { VoiceList } from "../player/VoiceList";
import { Choices } from "../ui/Choices";
import { Icon } from "../ui/Icon";
import { useWindowTitle } from "../ui/useWindowTitle";
import { CheckForUpdates } from "../updates/CheckForUpdates";
import { words } from "../words";
import { APPEARANCES, appearance, chooseAppearance } from "./appearance";
import { OwnWordsPart } from "./OwnWordsPart";
import styles from "./Settings.module.css";
import { TextSizes } from "./TextSizes";
import { VoiceQuality } from "./VoiceQuality";

export function Settings() {
  const { ownWords, quality, updates } = useBackend();
  const look = appearance.use();
  const looks = APPEARANCES.map((id) => ({ id, name: words.settings.appearances[id] }));
  useWindowTitle(words.windowTitle(words.settings.title));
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
          <h1>{words.settings.title}</h1>
          <Part title={words.player.voice}>
            <div className={styles.voices}>
              <VoiceList />
            </div>
          </Part>
          {quality !== null && (
            <Part title={words.quality.title}>
              <VoiceQuality chooser={quality} />
            </Part>
          )}
          {ownWords !== null && (
            <Part title={words.ownWords.title}>
              <OwnWordsPart ownWords={ownWords} />
            </Part>
          )}
          <Part title={words.settings.textSize}>
            <TextSizes />
          </Part>
          <Part title={words.settings.appearance}>
            <Choices
              label={words.settings.appearance}
              choices={looks}
              chosen={look}
              onChoose={chooseAppearance}
            />
          </Part>
          <Part title={words.settings.about}>
            {updates === null ? (
              <p>
                {words.appName}
                <br />
                {words.settings.version(version)}
              </p>
            ) : (
              <CheckForUpdates updater={updates} />
            )}
            <p className={styles.promise}>{words.settings.stays}</p>
            <p className={styles.promise}>{words.settings.goesOnline}</p>
            <p className={styles.promise}>{words.settings.madeOf}</p>
            <p>
              <Link className="button" to="/licences">
                {words.settings.licences}
              </Link>
            </p>
          </Part>
        </div>
      </div>
    </main>
  );
}

function Part({ title, children }: { title: string; children: ReactNode }) {
  const id = useId();
  return (
    <section className={styles.part} aria-labelledby={id}>
      <h2 id={id}>{title}</h2>
      {children}
    </section>
  );
}
