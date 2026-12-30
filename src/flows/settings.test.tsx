// @vitest-environment happy-dom
import { cleanup, screen, within } from "@testing-library/react";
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
