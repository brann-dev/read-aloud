#!/usr/bin/env bash
# Pictures of the app's screens in every state, as FOLDER/STATE-THEME-SIZE.png.
#
#   npx vite --port 1431 --strictPort     (in another terminal)
#   scripts/dev/shots.sh FOLDER [FILTER]  (only the names that contain FILTER)
#
# APP names another address than http://127.0.0.1:1431. The screens run on the made-up
# backend, and `?fake=` puts them into most states; the rest is pressed, by the names a
# person would read. Nothing makes a sound.
#
# Headless Chromium's window is never narrower than 500 px, and its page is lower than its
# window. So the size of the page is set through the browser's debugging connection, which
# gives a phone its exact 390 by 844; and through it a picture is taken at the moment a word
# is being spoken. Node 22 can speak to that connection without a package.
set -euo pipefail
folder="${1:?Usage: scripts/dev/shots.sh FOLDER [FILTER]}"
filter="${2:-}"
app="${APP:-http://127.0.0.1:1431}"
curl --silent --fail --output /dev/null "$app/" || { echo "Nothing answers at $app" >&2; exit 1; }
mkdir -p "$folder"

profile="$(mktemp -d)"
/usr/bin/chromium --headless=new --hide-scrollbars --disable-gpu --mute-audio --no-first-run \
  --user-data-dir="$profile" --remote-debugging-port=0 about:blank 2>/dev/null &
browser=$!
trap 'kill "$browser" 2>/dev/null; wait "$browser" 2>/dev/null; rm -rf "${profile:?}"' EXIT
for _ in $(seq 100); do [[ -s "$profile/DevToolsActivePort" ]] && break; sleep 0.1; done

node --input-type=module - "$profile/DevToolsActivePort" "$app" "$folder" "$filter" <<'JS'
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const [, , portFile, app, folder, filter] = process.argv;
const [port, path] = readFileSync(portFile, "utf8").trim().split("\n");

// ------------------------------------------------------------------ the states

const LIGHTHOUSE = "#/read/5";
const KNIFE = "#/read/4";
const MIDDLEMARCH = "#/read/3";
const TEXT = `When to plant tomatoes

Not before the last frost, whatever the shop says. A tomato that has been cold in May is a sulky plant until August.

Put them out for an hour the first day, two the second, and leave them out on the seventh night.`;

/** Each: what `?fake=` says, and what is done until the picture can be taken. */
const STATES = {
  "first-run-welcome": ["", (page) => page.see("Get started")],
  "first-run-voices": ["", async (page) => {
    await page.press("Get started");
    await page.press("Play a sample of Heart");
    await page.see(/Getting the voices ready: 3\d of/);
  }],
  "first-run-add": ["", async (page) => {
    await page.press("Get started");
    await page.press("Use this voice");
    await page.see(/Getting the voices ready: 6\d of/);
  }],
  "first-run-almost-ready": ["", async (page) => {
    await page.press("Get started");
    await page.press("Use this voice");
    await page.press(/^Try a short story/);
    await page.see(/Almost ready: 8\d of/);
  }],
  "first-run-no-internet": ["offline", async (page) => {
    await page.press("Get started");
    await page.press("Use this voice");
    await page.see("Try again");
  }],
  "first-run-voices-no-internet": ["offline", async (page) => {
    await page.press("Get started");
    await page.see("Try again");
  }],
  library: ["desk", async (page) => {
    await listenTo(page, MIDDLEMARCH);
    await page.go(LIGHTHOUSE);
    await page.see("Listen to this");
    if (page.narrow) await page.go("#/library");
  }],
  looking: ["desk", async (page) => {
    await listenTo(page, MIDDLEMARCH);
    await page.go(LIGHTHOUSE);
    await page.see("Listen to this");
  }],
  "library-changing": ["desk", async (page) => {
    if (page.narrow) await page.go("#/library");
    await page.press("Rename, save or remove “Middlemarch”");
    await page.see("Rename");
  }],
  "library-renaming": ["desk", async (page) => {
    if (page.narrow) await page.go("#/library");
    await page.press("Rename, save or remove “Middlemarch”");
    await page.press("Rename");
  }],
  "library-removing": ["desk", async (page) => {
    if (page.narrow) await page.go("#/library");
    await page.press("Rename, save or remove “Middlemarch”");
    await page.press("Remove");
  }],
  "library-errors": ["desk-errors", async (page) => {
    await listenTo(page, MIDDLEMARCH);
    await page.go(LIGHTHOUSE);
    await page.see("Listen to this");
    if (page.narrow) await page.go("#/library");
  }],
  "saving-sheet": ["desk", saveMiddlemarch],
  "saving-one-file": ["desk", async (page) => {
    if (page.narrow) await page.go("#/library");
    await page.press("Rename, save or remove “The Lighthouse Keeper’s Notebook”");
    await page.press("Save as MP3");
    await page.see("Takes");
  }],
  "saving-other-voice": ["desk,there-other-voice", saveMiddlemarch],
  "saving-some-there": ["desk,there-some", saveMiddlemarch],
  "saving-all-there": ["desk,there-all", saveMiddlemarch],
  "saving-name-taken": ["desk,there-something-else", saveMiddlemarch],
  "saving-no-folder": ["desk,there-no-folder", saveMiddlemarch],
  "saving-under-way": ["desk,saving", async (page) => {
    await page.press("Play");
    await page.speaking("retired");
    if (page.narrow) await page.go("#/library");
  }],
  "saving-stop-in-row": ["desk,saving", async (page) => {
    if (page.narrow) await page.go("#/library");
    await page.press("Rename, save or remove “Middlemarch”");
    await page.see("Stop saving");
  }],
  "saving-stopped": ["desk,saving-stopped", (page) => (page.narrow ? page.go("#/library") : undefined)],
  "saving-done": ["desk,saving-done", (page) => (page.narrow ? page.go("#/library") : undefined)],
  "saving-full": ["desk,saving-full", (page) => (page.narrow ? page.go("#/library") : undefined)],
  "library-damaged": ["desk-damaged", (page) => (page.narrow ? page.go("#/library") : undefined)],
  "library-empty": ["ready", (page) => page.go("#/settings")],
  "add-file": ["desk", async (page) => {
    if (page.narrow) await page.go("#/library");
    await page.press("Add");
  }],
  "add-text": ["desk", async (page) => {
    await listenTo(page, MIDDLEMARCH);
    if (page.narrow) await page.go("#/library");
    await page.paste(TEXT);
  }],
  "add-link": ["desk", async (page) => {
    await listenTo(page, MIDDLEMARCH);
    await page.go(LIGHTHOUSE);
    if (page.narrow) await page.go("#/library");
    await page.paste("https://example.com/when-to-plant-tomatoes");
  }],
  "add-drop": ["desk", async (page) => {
    await listenTo(page, MIDDLEMARCH);
    if (page.narrow) await page.go("#/library");
    await page.holdFile("Three Men in a Boat.epub");
    await page.see("Drop to add");
  }],
  "add-reading-in": ["desk-reading-in", async (page) => {
    await listenTo(page, MIDDLEMARCH);
    await page.go("#/read/6");
  }],
  "player-ready": ["desk", (page) => page.go(KNIFE)],
  "player-playing": ["desk", async (page) => {
    await page.press("Play");
    await page.speaking("schoolteacher");
  }],
  "player-catching-up": ["desk,slow", async (page) => {
    await page.press("Play");
    await page.see("Catching up…");
    await page.pause(400);
  }],
  "player-voice": ["desk", async (page) => {
    await page.press("Play");
    await page.speaking("retired");
    await page.press("Heart Voice");
  }],
  "player-voice-sample": ["desk", async (page) => {
    await page.press("Play");
    await page.speaking("retired");
    await page.press("Heart Voice");
    await page.press("Play a sample of Emma");
  }],
  "player-speed": ["desk", async (page) => {
    await page.press("1× Speed");
    await page.press(/^1.5×/);
  }],
  "player-finished": ["desk", async (page) => {
    await page.press("She was right more often than the radio.");
    await page.see("The end.");
    await page.pause(300);
  }],
  "player-no-speakers": ["desk,no-speakers", async (page) => {
    await page.press("Play");
    await page.see("Try again");
  }],
  "player-away": ["desk", async (page) => {
    await listenTo(page, MIDDLEMARCH);
    await page.press("Next chapter");
    await page.see("Back to where it’s reading");
  }],
  "player-sleep": ["desk", async (page) => {
    await page.press("Play");
    await page.speaking("retired");
    await page.press("Off Sleep timer");
  }],
  "player-sleep-set": ["desk", async (page) => {
    await listenTo(page, MIDDLEMARCH);
    await page.press("Off Sleep timer");
    await page.press("30 minutes");
  }],
  "player-sleep-chapter": ["desk", async (page) => {
    await listenTo(page, MIDDLEMARCH);
    await page.press("Off Sleep timer");
    await page.press("End of chapter");
    await page.press("Close");
  }],
  "text-headings": ["desk", async (page) => {
    await page.go(KNIFE);
    await page.press("On the stone");
    await page.speaking("stone");
  }],
  "chapters-reading": ["library", async (page) => {
    await page.press("Play");
    await page.speaking("window");
  }],
  "chapters-list": ["desk", async (page) => {
    await listenTo(page, MIDDLEMARCH);
    await page.press(/^Chapter 4 of 86$/);
  }],
  "text-largest": ["desk", (page) => page.press("Extra large")],
  "phones-off": ["desk", (page) => page.go("#/phones")],
  "phones-code": ["desk,phones", async (page) => {
    await page.go("#/phones");
    await page.see("Open the link that it shows.");
  }],
  "phones-let-in": ["desk,phones,used", async (page) => {
    await page.go("#/phones");
    await page.see("iPad was let in.");
  }],
  "phones-no-network": ["desk,no-network", async (page) => {
    await page.go("#/phones");
    await page.press("Let phones listen");
  }],
  "phones-fail": ["desk,phones-fail", async (page) => {
    await page.go("#/phones");
    await page.press("Let phones listen");
  }],
  "phone-tap": ["desk,phone,tap", async (page) => {
    await page.press("Play");
    await page.see("Tap to carry on");
  }],
  settings: ["desk", async (page) => {
    await page.go("#/settings");
    await page.press("Play a sample of Michael");
  }],
  "sets-choose": ["desk", (page) => sets(page, "Get Storyteller")],
  "sets-its-voices": ["desk", async (page) => {
    await sets(page, "Get Storyteller");
    await page.open("Hear its 12 voices");
    await page.press("Play a sample of Hadley, in Storyteller");
    await page.reveal("Get Storyteller");
  }],
  "sets-slow-computer": ["desk,slow-computer", (page) => sets(page, "Get Standard in full detail")],
  "sets-coming": ["desk,storyteller-coming", (page) => sets(page, "Stop getting Storyteller")],
  "sets-stopped": ["desk,better-stopped", (page) => sets(page, "Carry on getting Standard in full detail")],
  "sets-in-use": ["desk,storyteller", (page) => sets(page, "Remove Storyteller")],
  "sets-remove": ["desk,storyteller", async (page) => {
    await sets(page, "Remove Storyteller");
    await page.press("Remove Storyteller");
  }],
  "sets-needed": ["desk,better-needed", async (page) => {
    await sets(page, "Remove Standard in full detail");
    await page.press("Remove Standard in full detail");
    await page.press("Remove");
  }],
  "sets-offline": ["desk,better-offline", async (page) => {
    await sets(page, "Get Standard in full detail");
    await page.press("Get Standard in full detail");
    await page.see("Try again to get Standard in full detail");
    await page.reveal("Try again to get Standard in full detail");
  }],
  "player-voices-of-a-set": ["desk,storyteller", async (page) => {
    await page.press("Play");
    await page.speaking("retired");
    await page.press(/Voice$/);
    await page.see("More voices");
  }],
  "sets-behind": ["desk,better-behind", async (page) => {
    await page.press("Play");
    await page.speaking("retired");
  }],
  "sets-card": ["desk", (page) => sets(page, "Get Characters")],
  "sets-card-none": ["desk,no-card", (page) => sets(page, "Play a sample of the Characters set")],
  "sets-card-small": ["desk,small-card", (page) => sets(page, "Get Audiobook")],
  "sets-card-coming": ["desk,qwen-coming", (page) => sets(page, "Stop getting Characters")],
  "sets-card-in-use": ["desk,ming", (page) => sets(page, "Remove Audiobook")],
  "player-card-gone": ["desk,card-gone", async (page) => {
    await page.go(LIGHTHOUSE);
    await page.see(/Standard reads on\./);
  }],
  "player-card-first": ["desk,ming,slow,card-first", async (page) => {
    await page.go(LIGHTHOUSE);
    await page.press("Play");
    await page.see(/The voices are getting ready\./);
  }],
  "settings-end": ["desk", async (page) => {
    await page.go("#/settings");
    await page.see(/American woman/);
    await page.scrollDown();
  }],
  "settings-words": ["desk,words", async (page) => {
    await ownWords(page);
    await page.press("Hear how Saoirse is said");
  }],
  "settings-words-add": ["desk", async (page) => {
    await ownWords(page);
    await page.press("Add a word");
  }],
  "settings-words-change": ["desk,words", async (page) => {
    await ownWords(page);
    await page.press("Change Saoirse");
  }],
  "settings-words-wrong": ["desk", async (page) => {
    await ownWords(page);
    await page.press("Add a word");
    await page.press("Save");
  }],
  licences: ["desk", async (page) => {
    await page.go("#/settings");
    await page.press("Licences");
    await page.see(/made up/);
  }],
  "phone-about": ["desk,phone", (page) => about(page)],
  "update-ready": ["desk,update", async (page) => {
    await listenTo(page, MIDDLEMARCH);
    if (page.narrow) await page.go("#/library");
    await page.see("Read Aloud 0.2.0 is ready.");
  }],
  "update-by-hand": ["desk,update-by-hand", async (page) => {
    if (page.narrow) await page.go("#/library");
    await page.see("Read Aloud 0.2.0 is out.");
  }],
  "update-stuck": ["desk,update-stuck", async (page) => {
    if (page.narrow) await page.go("#/library");
    await page.press("Restart to update");
    await page.see(/couldn’t be put/);
  }],
  "update-restarting": ["desk,update", async (page) => {
    if (page.narrow) await page.go("#/library");
    await page.press("Restart to update");
    await page.see("Restarting…");
  }],
  "settings-update-fetching": ["desk,update-comes", (page) => check(page, /is on its way: [1-9]\d of/)],
  "settings-update-ready": ["desk,update", (page) => about(page)],
  "settings-update-newest": ["desk", (page) => check(page, "You have the newest version.")],
  "settings-update-offline": ["desk,update-offline", (page) => check(page, /couldn’t be looked up/)],
  "settings-update-damaged": ["desk,update-damaged", (page) => check(page, /not the right file/)],
  "settings-update-other": ["desk,update-other", (page) => check(page, /Try again later/)],
};

async function saveMiddlemarch(page) {
  if (page.narrow) await page.go("#/library");
  await page.press("Rename, save or remove “Middlemarch”");
  await page.press("Save as MP3");
  await page.see("Where");
}

/** The sets of voices, once it is known how fast the computer is. */
async function sets(page, button) {
  await page.go("#/settings");
  await page.see(/This computer/);
  await page.reveal(button);
}

async function about(page) {
  await page.go("#/settings");
  await page.see(/American woman/);
  await page.scrollDown();
}

/** The words that a person has written down as they sound. */
async function ownWords(page) {
  await page.go("#/settings");
  await page.show("How words are said");
}

/** Presses "Check for updates", and waits for an answer. */
async function check(page, answer) {
  await about(page);
  await page.press("Check for updates");
  await page.see(answer);
  await page.scrollDown();
}

async function listenTo(page, address) {
  await page.go(address);
  await page.press("Play");
  await page.speaking();
}

const SIZES = { "1280x800": [1280, 800], "390x844": [390, 844] };
const EXTRA_SIZES = { "1100x780": [1100, 780], "800x600": [800, 600], "844x390": [844, 390] };
const EXTRA_STATES = ["library", "player-playing", "player-sleep-chapter", "add-text", "saving-sheet", "saving-under-way", "saving-full", "sets-behind"];

// ------------------------------------------------------------------ the browser

const socket = new WebSocket(`ws://127.0.0.1:${port}${path}`);
await new Promise((resolve, reject) => {
  socket.onopen = resolve;
  socket.onerror = reject;
});
const waiting = new Map();
let lastId = 0;
socket.onmessage = ({ data }) => {
  const { id, result, error } = JSON.parse(data);
  const asked = waiting.get(id);
  waiting.delete(id);
  if (error) asked?.reject(new Error(error.message));
  else asked?.resolve(result);
};
const send = (method, params = {}, sessionId) =>
  new Promise((resolve, reject) => {
    waiting.set((lastId += 1), { resolve, reject });
    socket.send(JSON.stringify({ id: lastId, method, params, sessionId }));
  });
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

/** What the page needs to find things as a person does: by their names, if they can be seen. */
const HELPERS = `
  window.named = (name) => {
    const matches = (text) => name instanceof RegExp ? name.test(text) : text === name;
    return [...document.querySelectorAll("button, a, [role=button], label")].filter((one) => {
      const label = one.getAttribute("aria-label") ?? one.textContent.replace(/\\s+/g, " ").trim();
      return matches(label) && one.checkVisibility() && !one.closest("[inert]");
    }).at(-1);
  };
  window.seen = (name) => {
    const text = document.body.innerText;
    return (name instanceof RegExp ? name.test(text) : text.includes(name)) || Boolean(named(name));
  };`;
const literal = (name) => (name instanceof RegExp ? String(name) : JSON.stringify(name));

async function openPage(fake, theme, [width, height]) {
  const { browserContextId } = await send("Target.createBrowserContext");
  const { targetId } = await send("Target.createTarget", { url: "about:blank", browserContextId });
  const { sessionId } = await send("Target.attachToTarget", { targetId, flatten: true });
  const tell = (method, params) => send(method, params, sessionId);
  const run = async (expression) => {
    const { result, exceptionDetails } = await tell("Runtime.evaluate", {
      expression,
      awaitPromise: true,
      returnByValue: true,
    });
    if (exceptionDetails) throw new Error(exceptionDetails.exception?.description ?? expression);
    return result.value;
  };
  const until = async (condition) => {
    for (let tries = 0; tries < 600; tries += 1) {
      if (await run(condition)) return;
      await sleep(25);
    }
    throw new Error(`never came: ${condition}`);
  };
  await tell("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: 1, mobile: false });
  await tell("Emulation.setEmulatedMedia", {
    features: [{ name: "prefers-color-scheme", value: theme }],
  });
  await tell("Page.enable");
  await tell("Page.addScriptToEvaluateOnNewDocument", { source: HELPERS });
  await tell("Page.navigate", { url: `${app}/?fake=${fake}` });
  await until(`document.querySelector("main") !== null`);
  await sleep(150);

  return {
    narrow: width <= 760,
    see: (name) => until(`seen(${literal(name)})`),
    press: async (name) => {
      await until(`Boolean(named(${literal(name)}))`);
      const { x, y } = await run(`{
        const one = named(${literal(name)});
        one.scrollIntoView({ block: "nearest" });
        const { left, top, width, height } = one.getClientRects()[0];
        ({ x: left + width / 2, y: top + height / 2 });
      }`);
      // With the mouse, so that the focus looks as it does after a press, and away again.
      const mouse = { x, y, button: "left", clickCount: 1 };
      await tell("Input.dispatchMouseEvent", { ...mouse, type: "mousePressed" });
      await tell("Input.dispatchMouseEvent", { ...mouse, type: "mouseReleased" });
      await tell("Input.dispatchMouseEvent", { type: "mouseMoved", x: 1, y: 1 });
      await sleep(80);
    },
    go: async (address) => {
      await run(`location.hash = ${JSON.stringify(address)}`);
      await sleep(150);
    },
    /** Until this word is being said, or any. */
    speaking: (word) =>
      until(
        word === undefined
          ? `document.querySelector("[data-word]") !== null`
          : `document.querySelector("[data-word]")?.textContent === ${JSON.stringify(word)}`,
      ),
    paste: async (text) => {
      await run(`{
        const data = new DataTransfer();
        data.setData("text/plain", ${JSON.stringify(text)});
        document.body.dispatchEvent(new ClipboardEvent("paste", { clipboardData: data, bubbles: true }));
      }`);
      await sleep(150);
    },
    holdFile: (name) =>
      run(`{
        const data = new DataTransfer();
        data.items.add(new File(["x"], ${JSON.stringify(name)}));
        const hold = () => document.body.dispatchEvent(
          new DragEvent("dragover", { dataTransfer: data, bubbles: true, cancelable: true }));
        hold();
        setInterval(hold, 50);
      }`),
    /** Opens the first of what is folded away under these words. */
    open: async (summary) => {
      const it = `[...document.querySelectorAll("summary")].find((one) => one.textContent === ${JSON.stringify(summary)})`;
      await until(`${it} !== undefined`);
      await run(`${it}.click()`);
    },
    /** With what stands above it and under it. */
    reveal: (name) => run(`named(${literal(name)}).scrollIntoView({ block: "center" })`),
    /** Brings the heading that says this to the top. */
    show: async (heading) => {
      const it = `[...document.querySelectorAll("h1, h2, h3")].find((one) => one.textContent === ${JSON.stringify(heading)})`;
      await until(`${it} !== undefined`);
      await run(`${it}.scrollIntoView({ block: "start" })`);
    },
    scrollDown: () =>
      run(`for (const one of document.querySelectorAll("main, main *")) one.scrollTop = 1e6`),
    pause: sleep,
    picture: async (file) => {
      const { data } = await tell("Page.captureScreenshot", { format: "png" });
      writeFileSync(file, Buffer.from(data, "base64"));
    },
    close: () => send("Target.disposeBrowserContext", { browserContextId }),
  };
}

// ------------------------------------------------------------------ the pictures

const wanted = [];
for (const [state, [fake, act]] of Object.entries(STATES)) {
  const add = (theme, name, size) => {
    const shot = `${state}-${theme}-${name}`;
    if (shot.includes(filter)) wanted.push({ shot, fake, act, theme, size });
  };
  for (const [name, size] of Object.entries(SIZES)) {
    for (const theme of ["light", "dark"]) add(theme, name, size);
  }
  if (!EXTRA_STATES.includes(state)) continue;
  for (const [name, size] of Object.entries(EXTRA_SIZES)) add("light", name, size);
}

let failed = 0;
async function takePictures() {
  for (let next = wanted.shift(); next !== undefined; next = wanted.shift()) {
    const { shot, fake, act, theme, size } = next;
    const page = await openPage(fake, theme, size);
    try {
      await act(page);
      await page.pause(shot.includes("playing") ? 0 : 120);
      await page.picture(join(folder, `${shot}.png`));
      console.log(shot);
    } catch (error) {
      failed += 1;
      console.error(`${shot}: ${error.message}`);
    }
    await page.close();
  }
}
await Promise.all(Array.from({ length: 6 }, takePictures));
socket.close();
process.exitCode = failed === 0 ? 0 : 1;
JS
