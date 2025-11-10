# Architecture Notes

## High-Level Layout

```
App
├── Canvas (nodes, grid, connections)
│   ├── Pointer handlers (drag, pan, connect)
│   └── SVG layer (bezier paths)
├── Sidebar
│   ├── Control toolbar (new nodes)
│   ├── Quick Search (filter + jump)
│   ├── Inspector (properties, choices, duplicate/focus/delete)
│   └── Export / Import panes
└── Global style block
```

- **State** – `use_signal` stores:
  - `Vec<DialogNode>` – authoritative graph model for rendering + serialization.
  - `EditorUiState` – selection, drag/pan gestures, connection in-progress, pan/zoom matrix, and search query.
  - `import_buffer` – raw JSON text for the load textarea.
- **Data flow** – Canvas mutates the graph (dragging, connecting). Sidebar mutates properties and orchestrates commands (duplicate, delete, focus). Export/Import simply read/write the same `Vec<DialogNode>` via `serde_json`.

## Coordinate Math

World space (node positions) is scaled & translated into screen space using:

```
transform: scale(zoom) translate(pan.x, pan.y);
```

`screen_to_world` inverts this transform so pointer events can be converted into node coordinates. `focus_on_node` re-computes a `pan` offset that places a node near the viewport center.

## Connections

`compute_connection_paths` translates logical edges into cubic Bézier segments. Standard node outputs use node midpoints; choice options offset the starting Y so each row has a unique anchor.

## Files of Interest

| File | Purpose |
| --- | --- |
| `src/main.rs` | Single-file app (components + helpers organized top-to-bottom). |
| `logs/latest-build.log` | Most recent `dx build --platform web` transcript for troubleshooting. |
| `Dioxus.toml` | DX platform defaults (web) + asset folders. |

## Extending the Editor

- **Backend adapters** – Implement a serializer that maps `DialogNode` into Yarn/Twine formats. Graph model already serializes cleanly.
- **Conditions/variables** – Extend `DialogNode` with metadata (e.g., `Vec<Condition>`). Mirror those inputs in the inspector using the same pattern as choice editing.
- **Mini-map or snap** – Use the existing `Point` math; quantize `node.position` during drag end or render a scaled-down `<svg>` overlay.

Keep large changes modular by isolating helper functions below the main component. Adding more files/modules is straightforward once the API surface stabilizes.
