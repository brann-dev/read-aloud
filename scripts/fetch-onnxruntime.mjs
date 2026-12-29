#!/usr/bin/env node
// Puts Microsoft's ONNX Runtime library where the app is built from:
// src-tauri/resources/onnxruntime/. Run once after cloning, and by CI before a build.
//
//   node scripts/fetch-onnxruntime.mjs [TARGET]
//
// TARGET is linux-x64, linux-aarch64, osx-arm64, win-x64 or win-arm64; without it, this
// computer's own. The archive comes from the release page of microsoft/onnxruntime and is
// checked against the SHA-256 below before anything is taken out of it.
//
// On Windows it also copies the four files of Microsoft's Visual C++ runtime that
// onnxruntime.dll asks for, from this computer's Visual Studio into
// src-tauri/resources/vcruntime/. The installer puts them beside the program, where Windows
// looks first, so that the app also speaks on a computer that never had the runtime.

import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const VERSION = "1.32.0";
const TARGETS = {
  "linux-x64": { archive: "tgz", sha256: "bb169b7e374731730d2ae406fb39de7be4b315f413a9132efe896261c31bb503", library: /^libonnxruntime\.so\.\d+\.\d+\.\d+$/, as: "libonnxruntime.so" },
  "linux-aarch64": { archive: "tgz", sha256: "81a46251dd90da4122f4b9ceb4433f836fbc79ee1eddffca7c09033af81a1939", library: /^libonnxruntime\.so\.\d+\.\d+\.\d+$/, as: "libonnxruntime.so" },
  "osx-arm64": { archive: "tgz", sha256: "8ddca23f532b9d4fbb279ba9b08dab6c0ac94fdc9aec2eb44a1db7049216c043", library: /^libonnxruntime\.\d+\.\d+\.\d+\.dylib$/, as: "libonnxruntime.dylib" },
  "win-x64": { archive: "zip", sha256: "aaa1d04fcf86bd31e84b90bc0cbde80e632bd0720dcc5d8ba05c4fe45c09d127", library: /^onnxruntime\.dll$/, as: "onnxruntime.dll" },
  "win-arm64": { archive: "zip", sha256: "5eacf4eb3bee0cc99e280ddef563c90c561de61b1e08809fe648922326e3ce50", library: /^onnxruntime\.dll$/, as: "onnxruntime.dll" },
};

function thisComputer() {
  const os = { linux: "linux", darwin: "osx", win32: "win" }[process.platform];
  const cpu = { x64: "x64", arm64: process.platform === "linux" ? "aarch64" : "arm64" }[process.arch];
  return `${os}-${cpu}`;
}

const target = process.argv[2] ?? thisComputer();
const wanted = TARGETS[target];
if (!wanted) {
  console.error(`No ONNX Runtime for "${target}". Known: ${Object.keys(TARGETS).join(", ")}.`);
  if (target === "osx-x64") console.error("Microsoft stopped building it for Intel Macs with version 1.24.");
  process.exit(1);
}

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const folder = join(root, "src-tauri", "resources", "onnxruntime");
const marker = join(folder, "VERSION");
const stamp = `${VERSION} ${target} ${wanted.sha256}\n`;

if (target.startsWith("win-")) {
  if (process.platform === "win32") copyVisualCppRuntime(target === "win-arm64" ? "arm64" : "x64");
  else console.log("Not on Windows: the Visual C++ runtime files are not copied, and a Windows build needs them.");
}

if (existsSync(join(folder, wanted.as)) && existsSync(marker) && readFileSync(marker, "utf8") === stamp) {
  console.log(`ONNX Runtime ${VERSION} for ${target} is already in ${folder}`);
  process.exit(0);
}

const name = `onnxruntime-${target}-${VERSION}`;
const url = `https://github.com/microsoft/onnxruntime/releases/download/v${VERSION}/${name}.${wanted.archive}`;
console.log(`Fetching ${url}`);

// GitHub's release downloads answer 504 now and then (a build of 2026-12-29 failed on
// one): a server's own trouble and a dropped connection are tried again, a refusal is not.
async function download() {
  const tries = 4;
  for (let attempt = 1; ; attempt += 1) {
    let failure;
    try {
      const response = await fetch(url);
      if (response.ok) return Buffer.from(await response.arrayBuffer());
      failure = `${response.status} ${response.statusText}`;
      if (response.status < 500 && response.status !== 429) attempt = tries;
    } catch (error) {
      failure = error instanceof Error ? error.message : String(error);
    }
    if (attempt >= tries) {
      console.error(`The download failed: ${failure}`);
      process.exit(1);
    }
    console.log(`The download failed (${failure}); trying again in ${attempt * 10} seconds`);
    await new Promise((resolve) => setTimeout(resolve, attempt * 10_000));
  }
}

const bytes = await download();
const sha256 = createHash("sha256").update(bytes).digest("hex");
if (sha256 !== wanted.sha256) {
  console.error(`The archive's SHA-256 is ${sha256}, expected ${wanted.sha256}. Nothing was unpacked.`);
  process.exit(1);
}

const scratch = mkdtempSync(join(tmpdir(), "onnxruntime-"));
try {
  const archive = join(scratch, `${name}.${wanted.archive}`);
  writeFileSync(archive, bytes);
  // bsdtar (Windows, macOS) reads zip as well; on Linux the archives are tgz. On Windows it
  // is named in full: in a Git shell the first "tar" is GNU's, which reads no zip and takes
  // "C:" for the name of another computer.
  const tar = process.platform === "win32" ? join(process.env.SystemRoot ?? "C:\\Windows", "System32", "tar.exe") : "tar";
  execFileSync(tar, ["-xf", archive, "-C", scratch], { stdio: "inherit" });
  const lib = join(scratch, name, "lib");
  const library = readdirSync(lib).find((file) => wanted.library.test(file));
  if (!library) {
    console.error(`No library in ${name}/lib: ${readdirSync(lib).join(", ")}`);
    process.exit(1);
  }
  rmSync(folder, { recursive: true, force: true });
  mkdirSync(folder, { recursive: true });
  copyFileSync(join(lib, library), join(folder, wanted.as));
  for (const notice of ["LICENSE", "ThirdPartyNotices.txt"]) {
    if (existsSync(join(scratch, name, notice))) copyFileSync(join(scratch, name, notice), join(folder, `${notice.replace(/\.txt$/, "")}.txt`));
  }
  writeFileSync(marker, stamp);
  console.log(`ONNX Runtime ${VERSION} for ${target}: ${join(folder, wanted.as)}`);
} finally {
  rmSync(scratch, { recursive: true, force: true });
}

/**
 * The files onnxruntime.dll names (`dumpbin /dependents`) and Windows does not have by
 * itself. They are Microsoft's, not open source, and free to pass on with a program built
 * with Visual Studio: its "Microsoft.VC*.CRT" folder is there for exactly this.
 */
function copyVisualCppRuntime(cpu) {
  const files = ["msvcp140.dll", "msvcp140_1.dll", "vcruntime140.dll", "vcruntime140_1.dll"];
  const to = join(root, "src-tauri", "resources", "vcruntime");
  if (files.every((file) => existsSync(join(to, file)))) {
    console.log(`The Visual C++ runtime files are already in ${to}`);
    return;
  }
  const from = process.env.READALOUD_VCRUNTIME ?? visualStudiosRuntime(cpu);
  const missing = files.filter((file) => !existsSync(join(from, file)));
  if (missing.length > 0) {
    console.error(`No ${missing.join(", ")} in ${from}.`);
    process.exit(1);
  }
  mkdirSync(to, { recursive: true });
  for (const file of files) copyFileSync(join(from, file), join(to, file));
  console.log(`The Visual C++ runtime files, from ${from}: ${to}`);
}

/** The newest "Microsoft.VC*.CRT" folder of the Visual Studio (or its Build Tools) installed here. */
function visualStudiosRuntime(cpu) {
  const programs = process.env["ProgramFiles(x86)"] ?? "C:\\Program Files (x86)";
  const vswhere = join(programs, "Microsoft Visual Studio", "Installer", "vswhere.exe");
  const pattern = `VC\\Redist\\MSVC\\*\\${cpu}\\Microsoft.VC*.CRT\\vcruntime140.dll`;
  let found = [];
  if (existsSync(vswhere)) {
    const said = execFileSync(vswhere, ["-latest", "-products", "*", "-find", pattern], { encoding: "utf8" });
    found = said.split(/\r?\n/).filter((line) => line.trim() !== "").sort();
  }
  const newest = found.at(-1);
  if (newest === undefined) {
    console.error("The Visual C++ runtime files were not found: no Visual Studio with C++ here, or none that vswhere knows.");
    console.error("Name a folder that holds them in READALOUD_VCRUNTIME, or install the C++ build tools.");
    process.exit(1);
  }
  return dirname(newest);
}
