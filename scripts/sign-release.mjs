// Sign a release: writes release.json (the version and the installer's SHA-512) and release.json.sig, the owner's Ed25519
// signature the app checks before it trusts an update (app/src/release.rs). The release workflow runs it, with the key's
// text in SIGNING_KEY.
//
// Usage: node scripts/sign-release.mjs <folder with the installer>
//        node scripts/sign-release.mjs new-key <file outside this repo>     makes the key, once

import { createHash, createPrivateKey, createPublicKey, generateKeyPairSync, sign } from "node:crypto";
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { isAbsolute, join, relative, resolve } from "node:path";
import { pathToFileURL } from "node:url";

// ── Constants ─────────────────────────────
const REPO = resolve(import.meta.dirname, "..");
/** Where the app has the key it trusts. */
const TRUSTED = "app/src/release.rs";
/** How the installer's name ends in every release; the CLI beside it isn't updated by the app. */
const INSTALLER = /-setup\.exe$/;

// ── Public API ────────────────────────────
/** The public half of `key`, as app/src/release.rs writes it. */
export function publicText(key) {
  return Buffer.from(createPublicKey(key).export({ format: "jwk" }).x, "base64url").toString("hex");
}

/** Makes a key and writes its private half to `file`, which must be new and outside the repo; returns the public half. */
export function newKey(file) {
  const inRepo = relative(REPO, resolve(file));
  if (!inRepo.startsWith("..") && !isAbsolute(inRepo)) throw new Error("keep the key outside this repo: it's public");
  const { privateKey } = generateKeyPairSync("ed25519");
  writeFileSync(file, privateKey.export({ format: "pem", type: "pkcs8" }), { flag: "wx", mode: 0o600 });
  return publicText(privateKey);
}

/** The text of release.json for the installer in `folder`, and its signature. */
export function signRelease(folder, version, key) {
  const names = readdirSync(folder).filter((name) => INSTALLER.test(name));
  if (names.length !== 1) throw new Error(`${names.length} installers in ${folder}, not 1`);
  const [name] = names;
  if (!name.includes(`-${version}-`)) throw new Error(`${name} isn't version ${version}`);
  const files = { [name]: createHash("sha512").update(readFileSync(join(folder, name))).digest("hex") };
  const body = `${JSON.stringify({ version, files }, null, 2)}\n`;
  return { body, signature: `${sign(null, Buffer.from(body), key).toString("base64")}\n`, name };
}

// ── Run ───────────────────────────────────
function run([asked, file]) {
  if (asked === "new-key" && file) {
    console.log(`The private key is in ${file}. The app trusts it once ${TRUSTED} says:`);
    console.log(`    None => Some("${newKey(file)}"),`);
    return;
  }
  const { SIGNING_KEY, PREPKIT_TEST_KEY } = process.env;
  if (!asked || !SIGNING_KEY) throw new Error("Usage: SIGNING_KEY=… node scripts/sign-release.mjs <folder>");
  const key = createPrivateKey(SIGNING_KEY);
  const [, trusted] = /None => Some\("([0-9a-f]{64})"\)/.exec(readFileSync(join(REPO, TRUSTED), "utf8")) ?? [];
  // Every copy of the app would refuse a release signed by another key.
  if (publicText(key) !== (PREPKIT_TEST_KEY ?? trusted)) throw new Error(`this key isn't the one in ${TRUSTED}`);
  const [, version] = /^version = "([^"]+)"/m.exec(readFileSync(join(REPO, "app/Cargo.toml"), "utf8"));
  const { body, signature, name } = signRelease(asked, version, key);
  writeFileSync(join(asked, "release.json"), body);
  writeFileSync(join(asked, "release.json.sig"), signature);
  console.log(`Signed ${name}`);
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) run(process.argv.slice(2));
