#!/usr/bin/env node
// Builds the library that the more demanding voices, Ming and Qwen, are spoken with: audio.cpp
// (https://github.com/0xShug0/audio.cpp, Apache-2.0), from its source at one commit, with these two
// engines in it and no other. It puts the library into src-tauri/resources/voice-library/, where the
// helper (crates/helper) is told to look for it.
//
//   node scripts/build-voices.mjs [--jobs N] [--archive FILE] [--work FOLDER] [--to FOLDER]
//
// The source is fetched from GitHub and checked against the SHA-256 below, or taken from FILE, which
// is checked all the same. Nothing of it is kept in this repository, and no file of it is changed:
// scripts/voice-library/ours.cpp is compiled in beside it. The build works in FOLDER
// (target/voice-library), some 2 GB.
//
// What it needs, beside Node and CMake 3.24 or newer with Ninja:
//   Linux x64     a C++ compiler, and the Vulkan SDK (its headers and glslc), named by VULKAN_SDK
//   Windows x64   Visual Studio 2022 or its Build Tools with C++, and the Vulkan SDK, named by VULKAN_SDK
//   macOS arm64   Xcode, or its command line tools
//
// Linux and Windows get Vulkan, and the processor's part for every sort of processor, each a file of
// its own that is loaded where it fits. A Mac gets Metal. No CUDA: its files are ten times as large,
// for at most twice the speed.

import { createHash } from "node:crypto";
import { execFileSync, spawnSync } from "node:child_process";
import { copyFileSync, createReadStream, createWriteStream, existsSync, lstatSync, mkdirSync, readFileSync, readdirSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { availableParallelism } from "node:os";
import { dirname, join, resolve } from "node:path";
import { Readable } from "node:stream";
import { pipeline } from "node:stream/promises";
import { fileURLToPath } from "node:url";

/** The commit of the release v0.9.10-preview, 2026-12-28. */
const COMMIT = "0e4a6bba947490b0637ea70296db5a4ac474db5a";
const SHA256 = "dac2a7e4a76cfd865617f741c211abe31534e17a1cb02ab51ceeb715f99d5efe";
const ENGINES = ["ming3_tts", "qwen3_tts"];

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const ours = join(root, "scripts", "voice-library");

const SYSTEMS = {
  "linux-x64": { vulkan: true, files: /^lib(audiocpp|ggml).*\.so(\.0)?$/ },
  "win32-x64": { vulkan: true, files: /^(audiocpp|ggml).*\.dll$/ },
  "darwin-arm64": { vulkan: false, files: /^libaudiocpp\.0\.dylib$/ },
};

function stop(...lines) {
  for (const line of lines) console.error(line);
  process.exit(1);
}

function option(name, otherwise) {
  const at = process.argv.indexOf(`--${name}`);
  if (at < 0) return otherwise;
  return process.argv[at + 1] ?? stop(`--${name} needs a value`);
}

const system = `${process.platform}-${process.arch}`;
const wanted = SYSTEMS[system] ?? stop(`These voices are not built for ${system}. Known: ${Object.keys(SYSTEMS).join(", ")}.`);
const jobs = option("jobs", String(availableParallelism()));
const work = resolve(option("work", join(root, "target", "voice-library")));
const folder = resolve(option("to", join(root, "src-tauri", "resources", "voice-library")));

// The library is made again when any of these is another.
const recipe = createHash("sha256");
for (const file of [fileURLToPath(import.meta.url), join(ours, "ours.cmake"), join(ours, "ours.cpp")]) {
  recipe.update(readFileSync(file, "utf8").replaceAll("\r\n", "\n"));
}
const stamp = `audio.cpp ${COMMIT}\n${system}\nrecipe ${recipe.digest("hex")}\n`;
const marker = join(folder, "VERSION");
if (existsSync(marker) && readFileSync(marker, "utf8") === stamp) {
  console.log(`The voice library is already in ${folder}`);
  process.exit(0);
}

if (wanted.vulkan && !existsSync(process.env.VULKAN_SDK ?? "")) {
  stop("VULKAN_SDK does not name a folder: install the Vulkan SDK, https://vulkan.lunarg.com/sdk/home, and set it.");
}

async function sha256(file) {
  const hash = createHash("sha256");
  await pipeline(createReadStream(file), hash);
  return hash.digest("hex");
}

/** The archive with the source, fetched once. GitHub's own trouble is tried again, a refusal is not. */
async function archive() {
  const given = option("archive", undefined);
  if (given !== undefined) return resolve(given);
  const file = join(work, `audio.cpp-${COMMIT}.tar.gz`);
  if (existsSync(file)) return file;
  const url = `https://github.com/0xShug0/audio.cpp/archive/${COMMIT}.tar.gz`;
  console.log(`Fetching ${url}`);
  const tries = 4;
  for (let attempt = 1; ; attempt += 1) {
    let failure;
    let again = true;
    try {
      const response = await fetch(url);
      if (response.ok && response.body !== null) {
        await pipeline(Readable.fromWeb(response.body), createWriteStream(`${file}.part`));
        renameSync(`${file}.part`, file);
        return file;
      }
      failure = `${response.status} ${response.statusText}`;
      again = response.status >= 500 || response.status === 429;
    } catch (error) {
      failure = error instanceof Error ? error.message : String(error);
    }
    if (!again || attempt >= tries) stop(`The download failed: ${failure}`);
    console.log(`The download failed (${failure}); trying again in ${attempt * 10} seconds`);
    await new Promise((done) => setTimeout(done, attempt * 10_000));
  }
}

/** What Visual Studio sets for its compiler, for this program and those that it starts. */
function visualStudio() {
  const programs = process.env["ProgramFiles(x86)"] ?? "C:\\Program Files (x86)";
  const vswhere = join(programs, "Microsoft Visual Studio", "Installer", "vswhere.exe");
  if (!existsSync(vswhere)) stop("No Visual Studio was found: install its Build Tools with C++.");
  const needs = "Microsoft.VisualStudio.Component.VC.Tools.x86.x64";
  const at = execFileSync(vswhere, ["-latest", "-products", "*", "-requires", needs, "-property", "installationPath"], { encoding: "utf8" }).trim();
  if (at === "") stop("This Visual Studio has no C++ compiler: add it with its installer.");
  const batch = join(at, "VC", "Auxiliary", "Build", "vcvars64.bat");
  const said = execFileSync("cmd.exe", ["/d", "/s", "/c", `""${batch}" >nul && set"`], { encoding: "utf8", windowsVerbatimArguments: true });
  for (const line of said.split(/\r?\n/)) {
    const [, name, value] = /^([^=]+)=(.*)$/.exec(line) ?? [];
    if (name !== undefined) process.env[name] = value;
  }
}

function run(program, words) {
  console.log(`> ${program} ${words.join(" ")}`);
  const done = spawnSync(program, words, { stdio: "inherit" });
  if (done.error) stop(`${program} could not be started: ${done.error.message}`);
  if (done.status !== 0) stop(`${program} ended with ${done.status ?? done.signal}`);
}

mkdirSync(work, { recursive: true });
const source = join(work, `source-${COMMIT.slice(0, 12)}`);
if (!existsSync(join(source, "CMakeLists.txt"))) {
  const packed = await archive();
  const found = await sha256(packed);
  if (found !== SHA256) stop(`The archive's SHA-256 is ${found}, expected ${SHA256}. Nothing was unpacked.`);
  const unpacking = `${source}.part`;
  rmSync(unpacking, { recursive: true, force: true });
  mkdirSync(unpacking, { recursive: true });
  // On Windows the system's own tar, by its full name: the one of a Git shell takes "C:" for a computer.
  const tar = process.platform === "win32" ? join(process.env.SystemRoot ?? "C:\\Windows", "System32", "tar.exe") : "tar";
  run(tar, ["-xzf", packed, "-C", unpacking, "--strip-components=1"]);
  renameSync(unpacking, source);
}

if (process.platform === "win32") visualStudio();
const build = join(work, `build-${system}`);
const on = (name, value) => `-D${name}=${value}`;
const cmakePath = (path) => path.replaceAll("\\", "/");
run("cmake", [
  ...["-S", source, "-B", build, "-G", "Ninja"],
  on("CMAKE_BUILD_TYPE", "Release"),
  on("CMAKE_PROJECT_TOP_LEVEL_INCLUDES", cmakePath(join(ours, "ours.cmake"))),
  on("AUDIOCPP_VERSION", COMMIT.slice(0, 12)),
  on("AUDIOCPP_MODEL_SET", "custom"),
  on("AUDIOCPP_MODELS", ENGINES.join(",")),
  // What the engines take is described in files, which are compiled in this way.
  on("AUDIOCPP_DEPLOYMENT_BUILD", "ON"),
  on("AUDIOCPP_BUILD_C_API", "ON"),
  on("ENGINE_ENABLE_CUDA", "OFF"),
  on("ENGINE_ENABLE_VULKAN", wanted.vulkan ? "ON" : "OFF"),
  on("ENGINE_ENABLE_NATIVE_CPU", "OFF"),
  on("ENGINE_ENABLE_CPU_ALL_VARIANTS", wanted.vulkan ? "ON" : "OFF"),
  // OpenMP would be one more library to bring along, on every system another. ggml has threads of its own.
  on("ENGINE_ENABLE_OPENMP", "OFF"),
  on("GGML_OPENMP", "OFF"),
  // The part for the oldest processors is not to ask for more than they have.
  ...(process.platform === "win32" ? [on("GGML_SSE42", "OFF"), on("GGML_BMI2", "OFF")] : []),
  ...(process.platform === "darwin" ? [on("GGML_METAL", "ON"), on("CMAKE_OSX_DEPLOYMENT_TARGET", "13.3")] : []),
]);
run("cmake", ["--build", build, "--parallel", jobs, "--target", "audiocpp"]);

const bin = join(build, "bin");
const made = readdirSync(bin).filter((file) => wanted.files.test(file));
// Beside the library itself: Vulkan's part, and the processor's, without which nothing runs.
const expected = wanted.vulkan ? [/audiocpp/, /ggml-base/, /ggml-vulkan/, /ggml-cpu-x64/, /ggml-cpu-haswell/] : [/audiocpp/];
for (const pattern of expected) {
  if (!made.some((file) => pattern.test(file))) stop(`The build left no ${pattern.source} in ${bin}: ${readdirSync(bin).join(", ")}`);
}
rmSync(folder, { recursive: true, force: true });
mkdirSync(folder, { recursive: true });
let bytes = 0;
for (const file of made) {
  // On Linux a library is a file with its whole version for a name and links that lead to it. Under the
  // name that the others ask for it, once, is enough.
  if (process.platform === "linux" && !/\.so\.0$/.test(file) && existsSync(join(bin, `${file}.0`))) continue;
  copyFileSync(join(bin, file), join(folder, file));
  if (process.platform === "linux") run("strip", ["--strip-unneeded", join(folder, file)]);
  bytes += lstatSync(join(folder, file)).size;
}
writeFileSync(marker, stamp);
console.log(`The voice library, ${Math.round(bytes / 1e6)} MB in ${readdirSync(folder).length - 1} files: ${folder}`);
