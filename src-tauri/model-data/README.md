# Bundled Codex model catalog

Only public entries with visibility=list and supported_in_api=true are
included. Entries come unchanged from OpenAI Codex. No account data is used.

Source: https://github.com/openai/codex/blob/cfbdbdcc4a6308425c91e70d30fca332f1bdd530/codex-rs/models-manager/models.json

To refresh, choose a reviewed openai/codex commit (git ls-remote
https://github.com/openai/codex.git refs/heads/main), run
`node scripts/update-models.mjs <40-character-commit-SHA>` from the repo root,
review the diff and upstream license notices, then run `npm run test:rust`.
Publish the reviewed manifest.json and catalog together on Swidex main.
The app checks the version and verifies the SHA-256 of the pinned upstream
file before filtering it. Rebuild only to change the offline snapshot.

Licensed under Apache 2.0. See LICENSE and NOTICE in this directory.
