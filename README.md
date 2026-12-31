# Dialog Editor

Visual node-based dialog authoring built with [Dioxus 0.7](https://dioxuslabs.com/). Think of it as a lightweight Yarn/Twine-style tool tailored for Rust and modern web workflows.

## Feature Highlights

- **Node palette** – Start/Dialog/Choice/End nodes with distinctive theming and beveled connection ports.
- **Realtime canvas** – Smooth pan/zoom, grab-to-move nodes, Bezier connection rendering, infinite workspace, and a snap-to-grid toggle.
- **Navigation helpers** – Frame-all button recenters the canvas, quick-search jumps focus to any node, and inspector actions expose focus/duplicate/delete shortcuts.
- **Choice authoring** – Dedicated editor for branching options with add/remove controls and clear target status.
- **Data IO** – Serialize/deserialize to JSON (compatible with `DialogNode`/`ChoiceOption`) for painless engine integration.
- **Sample storyline** – Ships with an RPG-style branching conversation to showcase all node types immediately.

## Start a story

On first visit, choose a blank canvas or a story. **The Thirteenth Bell** lets a detective gather clues in either order. **A Penny for Tomorrow** remembers what you owe. **Platform Nine in June** branches on a keepsake. Open **Stories** to return to the library. A saved draft reopens directly.

- **Search all lines** finds titles, speakers, dialogue lines and choice labels. Select a result to focus its card and open the inspector.
- **Speaker style** shares a colour and an optional portrait across matching speaker names. Choose a PNG, JPEG or WebP up to 20 MB. The browser crops a square 192 px thumbnail locally. A linked image server is never needed.
- **Arrange** places branches in columns, separates disconnected passages and can be undone in one step.
- **Story check** updates while you edit. Tap a finding to select and highlight its source. It checks unreachable nodes, dead ends in reachable states, missing and deleted destinations, trapped cycles, impossible choice conditions and variable use. Variables have initial values when declared. Comparisons and arithmetic updates read variables. A plain assignment writes a value. The unused-variable check looks for any read in the script, including disconnected passages.
- **Play every path** in that panel or **Check paths** in the toolbar runs a bounded simulation. **Replay route** starts a guided playthrough using the recorded option numbers, even if two labels match. The overall word count includes every option. Route timing counts dialogue and selected replies at 200 words per minute.

A step enters one scene. The default is 20,000 steps, adjustable from 1 to 100,000. The run counts branches ending at an End, a dead end or a repeated state. Reaching the same End by different routes increases the path count only. At a repeat the runner stops just that branch. State comparisons include variables used in conditions. Effects cannot copy values between variables. A change to a display-only variable therefore cannot unlock a route.

The report shares route prefixes and pages endings in groups of 20. The live analysis separately caps exploration at 20,000 states, 40,000 transitions and a million stored variable values. When a limit cuts exploration short, the report says “checked N paths, more exist”. It distinguishes missing evidence from an unreachable ending. Repeated states can also represent infinitely many variations.

## Writing and recovery

The header shows the save status. Each graph edit immediately saves one draft in local storage for this browser and site. Reloading restores the graph, including an empty canvas. **Start fresh** asks for confirmation and replaces the draft with a blank canvas. Copy **Export JSON** for a separate backup before clearing browser data, switching devices, or changing sites.

**Undo** and **Redo** cover the last 100 edits in this tab, including individual text inputs, completed drags, connections, imports and resets. Reloading clears history. A new edit clears redo. Search, selection, pan, zoom and Play leave the graph alone.

If storage is full or unavailable, keep the tab open and copy **Export JSON**. If two tabs diverge, the shared save pauses. A recovery copy in session storage keeps each tab’s edits across reloads. **Keep this tab** replaces the shared draft after confirmation. **Load browser draft** brings in the shared version. Resolve the conflict or copy JSON before closing the tab. This does not merge concurrent edits. An unreadable draft is preserved until you confirm **Start fresh**.

**Play** begins at the first Start in JSON order. Continue through dialogue, choose a response, or pick a destination when there are several outputs. End finishes the run. The checks list missing targets, nodes unreachable from Start, and paths with no way to End. Use **Restart** to try another branch or **Back to editor** to resume writing.

## Give a choice a consequence

1. Open **Variables** and set `coins` to `3` and `hasMap` to `false`. A graph needs at least one node to hold variables.
2. Select a Choice and label an option “Buy a map”. Pick its **Destination**. In **Show if**, enter `coins >= 2, hasMap == false`. In **On choice**, enter `coins -= 2, hasMap = true`.
3. On another option, enter `hasMap == true` under **Show if**. In **Play**, buying the map leaves one coin and unlocks the other option the next time you reach this choice. **Restart** resets live values.

Names are case-sensitive. Use letters, digits and underscores, starting with a letter or underscore. Values are finite numbers or lowercase `true` and `false`. Compare with `==` and `!=`, plus `<`, `<=`, `>` and `>=` for numbers. Set values with `=`, or change numbers with `+=` and `-=`. Commas combine required conditions or order effects. Blank fields are optional. Invalid rules disable that option until corrected. Story check follows enabled choices and applies effects. Play also flags a dead end if every route is hidden.

## Share, import and rearrange

- **Export playable story** downloads `story.html`. Send this one file to a reader. Switch between Paper and Dusk. The browser saves the current scene, variables and theme per export on the device when local storage is available. Restart clears the run and keeps the theme. File viewers that block storage show a warning. Open it in a browser with JavaScript enabled, even offline. Some phone file previewers disable scripts. The file contains all passages and rules, including hidden alternatives. Keep an editable JSON backup.
- **Export Ink or Twee** downloads editable source. See the [conversion table and limitations](docs/ink.md).
- **Import Twee** accepts a file or pasted passages. Review skipped lines before replacing the graph. See the [supported subset and example](docs/twee.md).
- Shift-click cards or turn on **Multi-select** and tap each card. Drag the group, copy it, or delete it in one undo step. Copies link to each other and retain outside destinations.
- On a phone, drag empty canvas to pan and use the minus, percentage and plus buttons to zoom out, fit the story and zoom in. Jump to a node by name to focus it. Change choice destinations from the inspector.

## Controls Cheat Sheet

| Capability | How |
| --- | --- |
| Undo / redo | Ctrl+Z / Ctrl+Shift+Z (also Command on Mac) |
| Drag node | Left-drag a node card |
| Pan canvas | Drag empty canvas or use the middle button |
| Zoom | Scroll wheel or zoom controls |
| Snap to grid | Toggle in the sidebar |
| Frame all nodes | `Frame All` button in the sidebar |
| Start connection | Click `Connect` on a node/choice and then click a target node |
| Focus node | Use quick-search results or the inspector button |
| Duplicate/Delete | Buttons inside the inspector |
| Focus selected | Press `F` (canvas focused) |
| Frame entire graph | Press `Shift+F` |
| Duplicate selected | Press `Shift+D` |
| Toggle snap-to-grid | Press `Shift+G` |
| Delete selected | Press `Delete`/`Backspace` |

> Undo and redo also work in inspector fields. Canvas shortcuts work when the canvas (or any non-input area) has focus. Click the canvas background once if the browser focus is still inside a text box.

## Quick Preview

```bash
# install/update the tooling (requires Rust + wasm32 target)
cargo install dioxus-cli
rustup target add wasm32-unknown-unknown

# serve the web build with hot reload
dx serve --platform web
```

Visit the printed `http://127.0.0.1:PORT` URL and start dragging nodes around. Press `r` inside the `dx` console to force a rebuild if you tweak Rust sources.

> **Heads-up:** `dx` 0.7 expects a Dioxus 0.7 project. This repo is already aligned—if you ever see the compatibility warning, ensure the CLI is up to date.

Dioxus injects the loader into the root `index.html` template. Serve the generated web directory so the script and WebAssembly paths match the build.

## Repository Map

| Path | Description |
| --- | --- |
| `src/main.rs`, `src/panels.rs`, `src/style.css` | Editor and player UI. |
| `src/model.rs`, `src/editor.rs` | JSON types, sample graph, editing and history. |
| `src/draft.rs`, `src/play.rs` | Browser persistence and dialogue traversal. |
| `src/rules.rs`, `src/twee.rs` | Choice conditions, effects and Twee import. |
| `src/export.rs`, `src/story.html` | Offline story generation and playback. |
| `index.html` | Page template for Dioxus. |
| `Dioxus.toml` | DX launch/build configuration. |
| `docs/` | Architecture notes, hand-off instructions, and supplementary guides. |

## Data Model

```rust
#[derive(Clone, Serialize, Deserialize)]
struct DialogNode {
    id: String,
    title: String,
    kind: NodeKind,
    position: Point,
    speaker: Option<String>,
    text: String,
    outputs: Vec<String>,
    choices: Vec<ChoiceOption>,
}
```

The exported JSON mirrors this structure, making it trivial to bridge into Unity, Godot, Bevy, or custom pipelines. Choice nodes store their branch targets directly; regular nodes use `outputs` for linear chaining.

## Tests

Run `cargo test --locked` for graph and playback tests. The Actions workflow builds once and runs all suites with touch enabled at 402 × 874 in Chromium, WebKit and Firefox. For a local run install `playwright==1.62.0`, run `python -m playwright install --with-deps chromium webkit firefox`, then set `ENGINE` to one of those names. With Python Playwright and Chromium installed, run `EDITOR_URL=http://127.0.0.1:8080 python tests/browser.py` against the served build. Replace the URL with the one printed by your server. The test uses an isolated browser context. Run `tests/story.py`, `tests/studio.py`, `tests/checks.py`, `tests/recovery.py`, `tests/benchmark.py` and `tests/evening.py` the same way with the same `EDITOR_URL`. These cover the offline download, touch, import, group edits, 3,000 inspector edits, memory samples and tab recovery. Use a release build for the memory check. Set `SCREENSHOTS` to an existing directory for browser captures.

The benchmark uses a 2,000-node chain and a 2,000-node tree with 1,000 endings in five trials. It times loading pasted JSON, a pointer drag through the saved position, undo through the updated DOM and layout, and opening the path report through layout. It excludes download, WebAssembly startup and user think time. Large graphs render only nearby cards and offer **Show JSON** on demand. Only Chromium exposes the CDP heap sampler and native swipe protocol. Other engines run native taps and dispatch touch pointer events for drags.

## Development Workflow

| Task | Command |
| --- | --- |
| Format + check | `cargo fmt && cargo check` |
| Build wasm bundle | `dx build --platform web` |
| Live dev server | `dx serve --platform web` |

The project currently targets **web**. Swapping to desktop/mobile will require the relevant Dioxus features in `Cargo.toml`.



## Documentation

- [`docs/architecture.md`](docs/architecture.md) – Component/state breakdown plus extension notes.
- [`docs/codex-hand-off.md`](docs/codex-hand-off.md) – How another Codex CLI session can resume work.
- [`docs/data-format.md`](docs/data-format.md) – JSON schema & usage tips for exporting/importing dialog graphs.

## Roadmap & Ideas

- Inline markdown preview (character emotions, emphasis, etc.).
- Mini-map and snap-to-grid controls for large stories.
- Import/export adapters for Yarn Spinner, Ink, and other popular narrative formats.

## Publishing / GitHub

Ready to push this somewhere public?

1. `git init && git add .`
2. `git commit -m "Add Dioxus dialog editor"`
3. `git remote add origin git@github.com:YOUR_USER/dialog-editor.git`
4. `git push -u origin master`

Contributions & feedback are welcome—open an issue with your workflow notes or jump into `src/main.rs` and start experimenting! A more detailed technical overview plus hand-off instructions for other Codex agents live in [`docs/`](docs). Happy branching! 🚀
