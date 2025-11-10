# Codex Hand-Off Checklist

Use this playbook when another Codex CLI session needs to continue work.

## 1. Bootstrapping
```bash
cd /Users/myko/dialog-editor
PATH="$HOME/.cargo/bin:$PATH"
rustup target add wasm32-unknown-unknown # once per machine
cargo fmt && cargo check
```

## 2. Running the App
- For live preview: `dx serve --platform web`
- For deterministic artifacts/logs: `dx build --platform web > logs/latest-build.log`

The web server prints a `127.0.0.1` URL; leave the process running in a dedicated terminal. Use `r` to rebuild after code changes.

## 3. Common Tasks

| Task | Notes |
| --- | --- |
| Update styling | Edit `STYLE` constant in `src/main.rs`. |
| Mutate graph behavior | Helper fns after `App` (`add_node`, `duplicate_node`, `focus_on_node`, etc.). |
| Add docs | Place new markdown files under `docs/`. |
| Capture logs | Drop text into `logs/` (git-tracked directory). |

## 4. Validation Matrix

1. `cargo fmt`
2. `cargo check`
3. `PATH="$HOME/.cargo/bin:$PATH" dx build --platform web`

All three should succeed before handing back the workspace.

## 5. Known Follow-Ups

- Implement conditions/variables on connections.
- Add markdown/BBCode previews in the inspector.
- Support importing Yarn Spinner or Ink JSON.
- Experiment with a mini-map overlay or keyboard shortcuts for faster authoring.
- Flesh out data export adapters (Ink, Yarn, custom pipelines).

Document every new capability inside `README.md` and link deeper design notes inside `docs/`.

## 6. Handoff Messaging Template

When wrapping up a Codex CLI session:

1. Summarize the code/doc changes in two or three bullets (paths + purpose).
2. Call out the verification commands you ran (or why they were skipped).
3. Mention any follow-up ideas or TODOs explicitly.
4. Remind the next agent to keep iterating until the provided context window is exhausted (per user request) unless a blocker appears.
