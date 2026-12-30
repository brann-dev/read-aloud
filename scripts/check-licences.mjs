// Every package the app is built from must be under a licence on the list below.
// Reads `cargo metadata` and package-lock.json; adds nothing to the build.
//   node scripts/check-licences.mjs          fails when one is not on the list
//   node scripts/check-licences.mjs --list   also prints how many packages each licence covers
//
// The list is the project's rule (docs/dependencies.md): permissive licences, and MPL-2.0,
// whose duty ends at its own files. Nothing under GPL, AGPL, LGPL or a non-commercial licence,
// but for the packages named in EXCEPTIONS.
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";

const ALLOWED = new Set([
  "MIT", "MIT-0", "Apache-2.0", "BSD-2-Clause", "BSD-3-Clause", "ISC", "0BSD", "Zlib", "Unlicense", "CC0-1.0",
  "Unicode-3.0", "CDLA-Permissive-2.0", "MPL-2.0",
]);
const ALLOWED_EXCEPTIONS = new Set(["LLVM-exception"]);

// Rust packages that may be under a licence that is not on the list, each under that one only.
// These two are LAME, the MP3 encoder: the encoders under a permissive licence are months old,
// and nobody has checked where their code comes from. What the LGPL asks for it is in
// docs/dependencies.md. Anything else under the LGPL is refused like before.
const EXCEPTIONS = new Map([
  ["mp3lame-encoder", "LGPL-3.0"],
  ["mp3lame-sys", "LGPL-3.0"],
]);

/** True when the SPDX expression can be met with licences from the list alone. */
export function allowed(expression) {
  // "MIT/Apache-2.0" is how older Rust packages write "MIT OR Apache-2.0".
  const tokens = expression.replaceAll("/", " OR ").match(/\(|\)|[^\s()]+/g) ?? [];
  let at = 0;
  const leaf = () => {
    if (tokens[at] === "(") {
      at += 1;
      const inner = either();
      at += 1; // the closing bracket
      return inner;
    }
    const id = tokens[at++];
    let ok = ALLOWED.has(id);
    if (tokens[at] === "WITH") {
      ok = ok && ALLOWED_EXCEPTIONS.has(tokens[at + 1]);
      at += 2;
    }
    return ok;
  };
  const both = () => {
    let ok = leaf();
    while (tokens[at] === "AND") {
      at += 1;
      ok = leaf() && ok;
    }
    return ok;
  };
  const either = () => {
    let ok = both();
    while (tokens[at] === "OR") {
      at += 1;
      ok = both() || ok;
    }
    return ok;
  };
  const ok = tokens.length > 0 && either();
  return ok && at === tokens.length;
}

function rustPackages() {
  const metadata = JSON.parse(
    execFileSync("cargo", ["metadata", "--format-version", "1", "--locked"], { maxBuffer: 256 * 1024 * 1024 }),
  );
  const ours = new Set(metadata.workspace_members);
  return metadata.packages
    .filter((entry) => !ours.has(entry.id))
    .map((entry) => ({
      from: "cargo",
      name: `${entry.name} ${entry.version}`,
      licence: entry.license ?? "",
      excepted: EXCEPTIONS.get(entry.name) === entry.license,
    }));
}

function nodePackages() {
  const lock = JSON.parse(readFileSync("package-lock.json", "utf8"));
  return Object.entries(lock.packages)
    .filter(([path]) => path !== "")
    .map(([path, entry]) => ({
      from: "npm",
      name: `${path.replace(/^.*node_modules\//, "")} ${entry.version}`,
      licence: typeof entry.license === "string" ? entry.license : "",
      excepted: false,
    }));
}

if (process.argv[1] && import.meta.url.endsWith(process.argv[1].replaceAll("\\", "/").split("/").pop())) {
  const packages = [...rustPackages(), ...nodePackages()];
  const refused = packages.filter((entry) => !allowed(entry.licence) && !entry.excepted);
  const excepted = packages.filter((entry) => !allowed(entry.licence) && entry.excepted);
  if (process.argv.includes("--list")) {
    const counts = new Map();
    for (const entry of packages) counts.set(entry.licence, (counts.get(entry.licence) ?? 0) + 1);
    for (const [licence, count] of [...counts].sort((a, b) => b[1] - a[1])) console.log(String(count).padStart(5), licence);
  }
  for (const entry of refused) console.error(`not on the list: ${entry.from} ${entry.name}: "${entry.licence}"`);
  for (const entry of excepted) console.log(`let through by name: ${entry.from} ${entry.name}: "${entry.licence}"`);
  console.log(`${packages.length} packages, ${refused.length} not on the list`);
  process.exit(refused.length === 0 ? 0 : 1);
}
