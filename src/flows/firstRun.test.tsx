// @vitest-environment happy-dom
import { fireEvent, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";

import type { Backend, Setup } from "../backend/types";
import { press, sentence, settled, setUpWindow, startApp, status } from "./startApp";

setUpWindow();

const needed: Setup = { state: "needed", totalBytes: 99_000_000 };
const downloading = (megabytes: number): Setup => ({
  state: "downloading",
  doneBytes: megabytes * 1_000_000,
  totalBytes: 99_000_000,
});
const offline: Setup = {
  state: "failed",
  problem: { kind: "offline", detail: "" },
  doneBytes: 0,
  totalBytes: 99_000_000,
};

test("welcomes, picks a voice, asks for something to hear and ends in the player", async () => {
  const app = startApp({ setup: needed });
  expect(await screen.findByText(/99 MB, about a minute/)).toBeTruthy();
  expect(screen.getByText("What you add will be listed here.")).toBeTruthy();
  expect(document.activeElement).toBe(screen.getByRole("button", { name: "Get started" }));

  await press("Get started");
  expect(app.backend.startSetup).toHaveBeenCalledOnce();
  expect(screen.getByRole("heading", { name: "Pick a voice" })).toBeTruthy();
  await app.setup(downloading(38));
  expect(screen.getByText("Getting the voices ready: 38 of 99 MB")).toBeTruthy();

  await press("Use this voice");
  expect(screen.getByRole("heading", { name: "What would you like to hear?" })).toBeTruthy();
  expect(screen.getByText("Getting the voices ready: 38 of 99 MB")).toBeTruthy();

  await press(/^Try a short story/);
  expect(screen.getByRole("heading", { name: "The Kettle" })).toBeTruthy();
  expect(status()).toBe("Added: The Kettle");
  await app.setup(downloading(80));
  // The place of Play is taken, and says how far it is.
  const play = screen.getByRole("button", { name: "Play" });
  expect(play.getAttribute("aria-disabled")).toBe("true");
  expect(document.activeElement).toBe(play);
  expect(screen.getByText("Almost ready: 80 of 99 MB")).toBeTruthy();
  await settled(() => fireEvent.click(play));
  await settled(() => fireEvent.click(sentence("Nobody minded, except the dog.")));
  expect(app.backend.play).not.toHaveBeenCalled();

  await app.setup({ state: "ready" });
  expect(play.getAttribute("aria-disabled")).toBe("false");
  expect(document.activeElement).toBe(play);
  expect(status()).toBe("Ready to play");
  expect(app.backend.play).not.toHaveBeenCalled();
});

test("the voices can be heard and one picked before any of them is here", async () => {
  const app = startApp({ setup: needed });
  await press("Get started");
  const voices = screen.getAllByRole<HTMLInputElement>("radio");
  expect(voices).toHaveLength(12);
  const heart = screen.getByRole<HTMLInputElement>("radio", { name: /^Heart American woman/ });
  expect(heart.checked).toBe(true);
  expect(document.activeElement).toBe(heart);
  // Pressing one plays it and picks it, and so does its button.
  await press(/^Emma British woman/, "radio");
  expect(app.backend.sample).toHaveBeenLastCalledWith("bf_emma");
  await press("Play a sample of George");
  expect(app.backend.sample).toHaveBeenLastCalledWith("bm_george");
  await app.sample("bm_george");
  expect(screen.getByRole<HTMLInputElement>("radio", { name: /^George British man Playing/ }).checked).toBe(
    true,
  );
  expect(app.backend.setVoice).not.toHaveBeenCalled();

  await press("Use this voice");
  expect(app.backend.setVoice).toHaveBeenCalledExactlyOnceWith("bm_george");
  // The sample does not go on into the next page, and nothing is read yet.
  expect(app.backend.stopSample).toHaveBeenCalledOnce();
  expect(app.backend.play).not.toHaveBeenCalled();
  expect(screen.getByRole("heading", { name: "What would you like to hear?" })).toBeTruthy();
});

test("a voice that cannot be kept says so, and stays on the page", async () => {
  startApp({
    setup: needed,
    setVoice: async () => {
      throw new Error("the disk is full");
    },
  });
  await press("Get started");
  await press(/^Emma/, "radio");
  await press("Use this voice");
  expect(screen.getByText("the disk is full")).toBeTruthy();
  expect(screen.getByRole("heading", { name: "Pick a voice" })).toBeTruthy();
});

test("says that the voices are ready to somebody who has not added anything yet", async () => {
  const app = startApp({ setup: downloading(1) });
  await screen.findByText("Getting the voices ready: 1 of 99 MB");
  await app.setup({ state: "ready" });
  expect(screen.queryByText(/Getting the voices ready/)).toBeNull();
  expect(status()).toBe("The voices are ready.");
});

test("is over at once when the backend finds the voices after all", async () => {
  const app = startApp({ setup: { state: "needed", totalBytes: 99 } });
  await screen.findByRole("button", { name: "Get started" });
  await app.setup({ state: "downloading", doneBytes: 99, totalBytes: 99 });
  expect(await screen.findByRole("heading", { name: "What would you like to hear?" })).toBeTruthy();
  expect(screen.queryByText(/Getting the voices ready/)).toBeNull();
  await app.setup({ state: "ready" });
  expect(status()).toBe("");
});

test("a download that fails says so on the page, and can be tried again", async () => {
  const startSetup = vi.fn<Backend["startSetup"]>(async () => {
    throw { kind: "offline", detail: "" };
  });
  startApp({ setup: needed, startSetup });
  await press("Get started");
  // Under the voices, whose samples can still be heard; and as a page where there is nothing else.
  expect(screen.getAllByText(/^The voices couldn’t be downloaded\. Check/)).not.toHaveLength(0);
  expect(screen.getByRole("button", { name: "Try again" })).toBeTruthy();
  await press("Use this voice");
  expect(screen.getByRole("heading", { name: "The voices couldn’t be downloaded." })).toBeTruthy();
  expect(screen.getByText("Check that this computer is online.")).toBeTruthy();
  await press("Try again");
  expect(startSetup).toHaveBeenCalledTimes(2);
});

test("a download that fails with something on the page says so in the player", async () => {
  const app = startApp({ setup: downloading(38) });
  await press(/^Try a short story/);
  await app.setup(offline);
  expect(screen.getByRole("heading", { name: "The Kettle" })).toBeTruthy();
  expect(status()).toMatch(/^The voices couldn’t be downloaded/);
  await press("Try again");
  expect(app.backend.startSetup).toHaveBeenCalledOnce();
});

test("nobody gets past the welcome by its address", async () => {
  const app = startApp({ fake: "desk", setup: needed, at: "/read/5" });
  expect(await screen.findByRole("button", { name: "Get started" })).toBeTruthy();
  expect(app.path()).toBe("/welcome");
});

test("after it the app opens on what was open last, ready to play and not playing", async () => {
  const app = startApp({ fake: "desk" });
  const title = "The Lighthouse Keeper’s Notebook";
  expect(await screen.findByRole("heading", { name: title })).toBeTruthy();
  expect(app.backend.open).toHaveBeenCalledExactlyOnceWith(5);
  expect(app.backend.play).not.toHaveBeenCalled();
  expect(document.activeElement).toBe(screen.getByRole("button", { name: "Play" }));
  expect(sentence("A retired schoolteacher bought it.").getAttribute("aria-current")).toBe("true");
  expect(document.title).toBe(`${title} · Read Aloud`);
  await settled(() => fireEvent.click(screen.getByRole("button", { name: "Play" })));
  expect(app.backend.play).toHaveBeenCalledExactlyOnceWith({ chapter: 0, sentence: 5 });
});
