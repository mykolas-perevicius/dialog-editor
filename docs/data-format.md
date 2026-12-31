# Data Format

The editor reads/writes a straightforward JSON array of `DialogNode` objects. Each node encodes both its narrative text and its structural links so other engines can rebuild the same conversation graph.

```jsonc
[
  {
    "id": "uuid",
    "title": "Greeting",
    "kind": "Dialog",
    "position": { "x": 520.0, "y": 60.0 },
    "speaker": "Elder Mira",
    "text": "Welcome, traveler…",
    "outputs": ["next-node-id"],
    "choices": []
  },
  {
    "id": "uuid",
    "title": "How to respond",
    "kind": "Choice",
    "position": { "x": 900.0, "y": 40.0 },
    "speaker": "Player",
    "text": "How do you respond?",
    "outputs": [],
    "choices": [
      { "id": "uuid", "label": "I come in peace.", "target": "node-id" }
    ]
  }
]
```

## Field Reference

| Field | Notes |
| --- | --- |
| `id` | Opaque UUID string. Use it as the stable reference when wiring connections. |
| `title` | Friendly label shown inside nodes and search results. |
| `kind` | `"Start"`, `"Dialog"`, `"Choice"`, or `"End"`. |
| `position` | `{x, y}` float coordinates in canvas/world space (pixels). |
| `speaker` | Optional display name; omit or set `null` for narrator text. |
| `text` | Narrative line(s). Newlines are preserved. |
| `outputs` | Ordered list of linear connections (non-choice nodes). |
| `choices` | Only populated for `Choice` nodes. Each option can target a downstream node or leave `target` `null` until connected. |

## Import Tips

1. Paste JSON in the sidebar and click **Load**. Invalid JSON or duplicate IDs leave the current graph intact. Undo restores the previous graph after a successful load.
2. Missing fields are defaulted (e.g., `outputs`/`choices` default to empty arrays).
3. Unknown `kind` strings will fail to parse—validate ahead of time or guard with your own tooling.

## Export Tips

- Use the read-only **Export JSON** textarea to copy the current graph.
- The JSON is already “pretty printed” for diff-friendly commits and handcrafted edits.
- For RON or custom formats, deserialize using the same struct definition in `src/model.rs` and transform as needed.

## Optional choice rules

The top level remains an array. The first node can carry a `variables` object with initial numeric and boolean values, such as `{"coins":3,"hasMap":false}`. If the first node is deleted, the next node inherits the declarations. Deleting every node also removes declarations. A copy never duplicates them.

Each choice may include a `condition` string and an `effect` string. Empty rule fields and empty variable maps are omitted. Old files need no changes. Live Play values, history and selection stay outside the array. See [Give a choice a consequence](../README.md#give-a-choice-a-consequence) for syntax.

## Speakers

An optional `cast` object on the first node maps exact speaker names to a six-digit hex `color` and an optional embedded `portrait` data URL (PNG or JPEG). Nodes still refer to each speaker by name. The first remaining node inherits the cast after deletion. Empty casts are omitted. Progress in an exported HTML story stays in browser storage and never changes the author’s JSON.

## Deleted destinations

Deleting nodes still removes their incoming links. The optional `deleted_outputs` array and a choice’s optional `deleted_target` retain old titles for Story check. They are omitted when empty. Reconnecting a choice clears its notice. A new linear link clears one removed-output notice, or the inspector can dismiss the notices. Undo restores the original links.
