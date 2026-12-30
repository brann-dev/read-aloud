// @vitest-environment happy-dom
import { cleanup, fireEvent, screen, within } from "@testing-library/react";
import { expect, test } from "vitest";

import { version } from "../../package.json";
import { press, pressKey, setUpWindow, spoken, startApp } from "./startApp";

setUpWindow();

const part = (name: string) => within(screen.getByRole("main")).getByRole("region", { name });

test("are opened from the foot of the library, beside it, and closed again", async () => {
  const app = startApp({ fake: "desk" });
  await press("Settings", "link");
  expect(screen.getByRole("heading", { name: "Settings" })).toBeTruthy();
  expect(screen.getByRole("navigation", { name: "Library" })).toBeTruthy();
  for (const leave of [() => press("Close", "link"), () => pressKey("Escape")]) {
    await leave();
    expect(app.path()).toBe("/read/5");
    await press("Settings", "link");
  }
});

test("what is playing goes on, and is not what was looked at before", async () => {
  const app = startApp({ fake: "desk" });
  await screen.findByRole("button", { name: "Play" });
  await app.playback({ state: "playing", ...spoken(5) });
  await press("Settings", "link");
  await press("Close", "link");
  expect(app.backend.open).toHaveBeenCalledOnce();
  expect(app.backend.pause).not.toHaveBeenCalled();
});

test("have the player's voices", async () => {
  const app = startApp({ fake: "desk", at: "/settings" });
  await screen.findByRole("heading", { name: "Settings" });
  // Nothing has been opened, so there is nothing to say in the new voice.
  expect(screen.getByText("Play a sample, or choose a voice.")).toBeTruthy();
  await press("Play a sample of Emma");
  expect(app.backend.sample).toHaveBeenCalledExactlyOnceWith("bf_emma");
  await press(/^Emma/, "radio");
  expect(app.backend.setVoice).toHaveBeenCalledExactlyOnceWith("bf_emma");
  expect(app.backend.play).not.toHaveBeenCalled();
});

test("the text size is the one above the text, and kept for the next time", async () => {
  startApp({ fake: "desk", at: "/settings" });
  await press("Extra large");
  cleanup();
  startApp({ fake: "desk" });
  const size = await screen.findByRole("button", { name: "Extra large" });
  expect(size.getAttribute("aria-pressed")).toBe("true");
  expect(document.querySelector("article")?.dataset["size"]).toBe("largest");
});

test("the appearance goes by this computer until one is chosen, and is kept", async () => {
  startApp({ fake: "desk", at: "/settings" });
  const system = await screen.findByRole<HTMLInputElement>("radio", {
    name: "The same as this computer",
  });
  expect(system.checked).toBe(true);
  await press("Dark", "radio");
  expect(document.documentElement.dataset["theme"]).toBe("dark");
  expect(localStorage.getItem("read-aloud.appearance")).toBe("dark");
  await press("The same as this computer", "radio");
  expect(document.documentElement.dataset["theme"]).toBeUndefined();
});

test("say what the app is", async () => {
  startApp({ fake: "desk", at: "/settings" });
  await screen.findByRole("heading", { name: "Settings" });
  expect(part("About").textContent).toContain("Read Aloud");
  expect(part("About").textContent).toContain(`Version ${version}`);
  expect(part("About").textContent).toContain("stays on this computer.");
  expect(part("About").textContent).toContain("goes online for three things only");
});

test("say that LAME is in the app, and lead to every licence and back", async () => {
  const app = startApp({ fake: "desk", at: "/settings", licences: async () => "MIT <b>License</b>" });
  await screen.findByRole("heading", { name: "Settings" });
  expect(part("About").textContent).toMatch(/LAME, under the GNU Lesser General Public License/);
  await press("Licences", "link");
  expect(app.path()).toBe("/licences");
  // As it is written: a text, whatever is in it.
  const text = screen.getByRole("region", { name: "Licences" });
  expect(text.textContent).toBe("MIT <b>License</b>");
  // The keys scroll it at once.
  expect(document.activeElement).toBe(text);
  await pressKey("Escape");
  expect(app.path()).toBe("/settings");
  await press("Licences", "link");
  await press("Back to Settings", "link");
  expect(app.path()).toBe("/settings");
});

test("the arrows scroll the licences, and change the speed everywhere else", async () => {
  const app = startApp({ fake: "desk", at: "/licences" });
  const text = await screen.findByRole("region", { name: "Licences" });
  // It can be reached with the Tab key, or nobody without a mouse could read on.
  expect(text.tabIndex).toBe(0);
  text.focus();
  for (const key of ["ArrowDown", "ArrowUp"]) {
    expect(fireEvent.keyDown(text, { key })).toBe(true);
  }
  expect(app.backend.setSpeed).not.toHaveBeenCalled();
  text.blur();
  await pressKey("ArrowUp");
  expect(app.backend.setSpeed).toHaveBeenCalledOnce();
});

test("licences that cannot be read are no blank page", async () => {
  const refused = { kind: "other", detail: "licences.txt: No such file" };
  startApp({ fake: "desk", at: "/licences", licences: () => Promise.reject(refused) });
  expect((await screen.findByRole("alert")).textContent).toContain("licences.txt");
});
