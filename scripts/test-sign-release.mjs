// Tests sign-release.mjs with made-up keys. That the app takes what it signs is tested in app/src/release.rs.
// Usage: node --test scripts/test-sign-release.mjs

import assert from "node:assert/strict";
import { createHash, createPrivateKey, generateKeyPairSync, verify } from "node:crypto";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { newKey, publicText, signRelease } from "./sign-release.mjs";

function folder(t) {
  const made = mkdtempSync(join(tmpdir(), "prepkit-sign-"));
  t.after(() => rmSync(made, { recursive: true }));
  return made;
}

test("a new key is written once, and never into the repo", (t) => {
  const file = join(folder(t), "key.pem");
  const text = newKey(file);
  assert.match(text, /^[0-9a-f]{64}$/);
  assert.equal(publicText(createPrivateKey(readFileSync(file))), text);
  assert.throws(() => newKey(file), /EEXIST/);
  assert.throws(() => newKey(join(import.meta.dirname, "key.pem")), /outside this repo/);
});

test("signs the installer's hash, and nothing else in the folder", (t) => {
  const { privateKey, publicKey } = generateKeyPairSync("ed25519");
  const release = folder(t);
  assert.throws(() => signRelease(release, "1.1.0", privateKey), /0 installers/);
  writeFileSync(join(release, "PrepKit-1.1.0-setup.exe"), "an installer");
  writeFileSync(join(release, "prepkit-cli.exe"), "the CLI");
  const { body, signature } = signRelease(release, "1.1.0", privateKey);
  assert.ok(verify(null, Buffer.from(body), publicKey, Buffer.from(signature.trim(), "base64")));
  const sha512 = createHash("sha512").update("an installer").digest("hex");
  assert.deepEqual(JSON.parse(body), { version: "1.1.0", files: { "PrepKit-1.1.0-setup.exe": sha512 } });
  assert.throws(() => signRelease(release, "1.2.0", privateKey), /isn't version 1.2.0/);
});
