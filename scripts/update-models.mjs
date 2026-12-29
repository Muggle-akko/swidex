import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";

const revision = process.argv[2];
if (!/^[0-9a-f]{40}$/.test(revision ?? "")) {
  throw new Error("Usage: node scripts/update-models.mjs <openai/codex commit SHA>");
}
const path = "codex-rs/models-manager/models.json";
const root = new URL("../src-tauri/model-data/", import.meta.url);
const file = new URL("codex-models.json", root);
const readme = new URL("README.md", root);
const source = `https://github.com/openai/codex/blob/${revision}/${path}`;
const raw = execFileSync("curl", [
  "-q", "-fsS", "--max-time", "45", "--max-filesize", "8388608",
  `https://raw.githubusercontent.com/openai/codex/${revision}/${path}`,
], { maxBuffer: 8388608 });
const models = JSON.parse(raw).models.filter(
  m => m.visibility === "list" && m.supported_in_api === true,
);
const slugs = new Set();
for (const m of models) {
  if (!m.slug || typeof m.slug !== "string" || slugs.has(m.slug) ||
      !Number.isSafeInteger(m.context_window) || m.context_window <= 0 ||
      !Array.isArray(m.supported_reasoning_levels) ||
      !(m.model_messages?.instructions_template || m.base_instructions)) {
    throw new Error(`Invalid or duplicate model: ${m.slug}`);
  }
  slugs.add(m.slug);
}
if (!models.length) throw new Error("Empty public model catalog");
const old = new Set(JSON.parse(readFileSync(file)).models.map(m => m.slug));
const notes = readFileSync(readme, "utf8");
if (!/^Source: .*$/m.test(notes)) throw new Error("Missing source line");
const manifest = new URL("manifest.json", root);
const previous = JSON.parse(readFileSync(manifest));
const sha256 = createHash("sha256").update(raw).digest("hex");
const version = previous.version + Number(previous.sha256 !== sha256);
writeFileSync(manifest, JSON.stringify({ version, commit: revision, sha256 }, null, 2) + "\n");
writeFileSync(file, JSON.stringify({ models }, null, 2) + "\n");
writeFileSync(readme, notes.replace(/^Source: .*$/m, "Source: " + source));
console.log({ count: models.length, added: [...slugs].filter(s => !old.has(s)),
  removed: [...old].filter(s => !slugs.has(s)) });
