// @vitest-environment happy-dom
import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { afterEach, expect, test, vi } from "vitest";

import { createTauriBackend } from "./tauri";
import type { Setup } from "./types";

afterEach(() => clearMocks());

test("every call is the command and the arguments of the contract", async () => {
  const calls: [string, unknown][] = [];
  mockIPC((command, args) => void calls.push([command, args]));
  const backend = createTauriBackend();
  await backend.setup();
  await backend.startSetup();
  await backend.voices();
  await backend.voice();
  await backend.setVoice("af_heart");
  await backend.open("Hello.");
  await backend.play();
  await backend.play(0);
  await backend.pause();
  await backend.playback();
  expect(calls).toEqual([
    ["setup", {}],
    ["start_setup", {}],
    ["voices", {}],
    ["voice", {}],
    ["set_voice", { id: "af_heart" }],
    ["open", { text: "Hello." }],
    ["play", {}],
    ["play", { sentence: 0 }],
    ["pause", {}],
    ["playback", {}],
  ]);
});

test("events reach the listener until it stops", async () => {
  mockIPC(() => ({ state: "ready" }), { shouldMockEvents: true });
  const backend = createTauriBackend();
  const heard = vi.fn<(setup: Setup) => void>();
  const stop = backend.onSetup(heard);
  await backend.setup();
  await emit("setup", { state: "ready" });
  expect(heard).toHaveBeenCalledExactlyOnceWith({ state: "ready" });
  stop();
  await emit("setup", { state: "ready" });
  expect(heard).toHaveBeenCalledOnce();
});

test("a state is asked for only once its listener is in place", async () => {
  const calls: string[] = [];
  let register: (id: number) => void = () => undefined;
  mockIPC((command) => {
    calls.push(command);
    return command === "plugin:event|listen" ? new Promise((resolve) => (register = resolve)) : null;
  });
  const backend = createTauriBackend();
  backend.onPlayback(() => undefined);
  const asked = backend.playback();
  await new Promise((resolve) => setTimeout(resolve, 5));
  expect(calls).toEqual(["plugin:event|listen"]);
  register(1);
  await asked;
  expect(calls).toEqual(["plugin:event|listen", "playback"]);
});

test("not being allowed to listen is an error of the question, and not lost", async () => {
  mockIPC((command) => {
    if (command === "plugin:event|listen") throw new Error("event.listen not allowed");
  });
  const backend = createTauriBackend();
  backend.onSetup(() => undefined);
  await expect(backend.setup()).rejects.toThrow("not allowed");
});
