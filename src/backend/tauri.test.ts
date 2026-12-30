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
  await backend.sample("af_heart");
  await backend.stopSample();
  await backend.speed();
  await backend.setSpeed(1.5);
  await backend.library();
  await backend.addText("Hello.");
  await backend.addText("Hello.", "A title");
  await backend.addStory();
  await backend.addLink("https://example.org/a");
  await backend.retry(7);
  await backend.rename(7, "Another");
  await backend.remove(7);
  await backend.open(7);
  await backend.view(7);
  await backend.view(7, 0);
  await backend.reading();
  await backend.play();
  await backend.play({ chapter: 0, sentence: 0 });
  await backend.pause();
  await backend.playback();
  await backend.sleepTimer();
  await backend.setSleepTimer(15);
  await backend.setSleepTimer("end-of-chapter");
  await backend.phones?.state();
  await backend.phones?.turn(true);
  await backend.phones?.newCode();
  await backend.phones?.forget(3);
  await backend.saver?.state();
  await backend.saver?.plan(7);
  await backend.saver?.chooseFolder("Where to?");
  await backend.saver?.start(7);
  await backend.saver?.stop(7);
  await backend.saver?.carryOn(7);
  await backend.saver?.dismiss(7);
  await backend.saver?.show(7);
  await backend.saver?.showPlanned(7);
  await backend.updates?.state();
  await backend.updates?.look();
  await backend.updates?.restart();
  await backend.updates?.openPage();
  await backend.quality?.state();
  await backend.quality?.choose("better");
  await backend.quality?.stop("better");
  await backend.quality?.remove("better");
  await backend.quality?.sample("better");
  await backend.quality?.sample("storyteller", "ph_edwin");
  await backend.quality?.find();
  await backend.quality?.stay();
  await backend.ownWords?.state();
  await backend.ownWords?.set({ word: "Nguyen", said: "win" });
  await backend.ownWords?.set({ word: "Nguyen", said: "win" }, "Nguyn");
  await backend.ownWords?.forget("Nguyen");
  await backend.ownWords?.hear("win");
  await backend.licences();
  expect(calls).toEqual([
    ["setup", {}],
    ["start_setup", {}],
    ["voices", {}],
    ["voice", {}],
    ["set_voice", { id: "af_heart" }],
    ["sample", { id: "af_heart" }],
    ["stop_sample", {}],
    ["speed", {}],
    ["set_speed", { speed: 1.5 }],
    ["library", {}],
    ["add_text", { text: "Hello." }],
    ["add_text", { text: "Hello.", title: "A title" }],
    ["add_story", {}],
    ["add_link", { url: "https://example.org/a" }],
    ["retry", { id: 7 }],
    ["rename", { id: 7, title: "Another" }],
    ["remove", { id: 7 }],
    ["open", { id: 7 }],
    ["view", { id: 7 }],
    ["view", { id: 7, chapter: 0 }],
    ["reading", {}],
    ["play", {}],
    ["play", { place: { chapter: 0, sentence: 0 } }],
    ["pause", {}],
    ["playback", {}],
    ["sleep_timer", {}],
    ["set_sleep_timer", { choice: 15 }],
    ["set_sleep_timer", { choice: "end-of-chapter" }],
    ["phones", {}],
    ["set_phones", { on: true }],
    ["new_phone_code", {}],
    ["forget_phone", { id: 3 }],
    ["savings", {}],
    ["saving_plan", { id: 7 }],
    ["choose_saving_folder", { title: "Where to?" }],
    ["start_saving", { id: 7 }],
    ["stop_saving", { id: 7 }],
    ["carry_on_saving", { id: 7 }],
    ["dismiss_saving", { id: 7 }],
    ["show_saved", { id: 7 }],
    ["show_planned", { id: 7 }],
    ["updates", {}],
    ["look_for_update", {}],
    ["restart_to_update", {}],
    ["open_update_page", {}],
    ["quality", {}],
    ["choose_quality", { id: "better" }],
    ["stop_quality", { id: "better" }],
    ["remove_quality", { id: "better" }],
    ["sample_quality", { id: "better" }],
    ["sample_voice_of", { id: "storyteller", voice: "ph_edwin" }],
    ["try_quality", {}],
    ["stay_with_quality", {}],
    ["own_words", {}],
    ["set_own_word", { word: "Nguyen", said: "win" }],
    ["set_own_word", { word: "Nguyen", said: "win", before: "Nguyn" }],
    ["forget_own_word", { word: "Nguyen" }],
    ["hear_spelled", { said: "win" }],
    ["licences", {}],
  ]);
});

test("a file is sent as its bytes, with its name in a header that can hold it", async () => {
  const invoke = vi.fn<(...args: unknown[]) => Promise<null>>(async () => null);
  vi.stubGlobal("__TAURI_INTERNALS__", { invoke });
  const bytes = new Uint8Array([0x25, 0x50, 0x44, 0x46]);
  await createTauriBackend().addFile("Ünï 1.pdf", bytes);
  expect(invoke).toHaveBeenCalledExactlyOnceWith("add_file", bytes, {
    headers: { name: "%C3%9Cn%C3%AF%201.pdf" },
  });
  vi.unstubAllGlobals();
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
