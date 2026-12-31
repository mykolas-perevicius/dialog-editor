# Source exports

Open **Export Ink or Twee** beside **Import Twee**. Save a JSON backup first. Source files are for moving story content into another tool. The browser editor still opens JSON and the [documented Twee subset](twee.md).

## Ink

**Export Ink** writes one UTF-8 `story.ink`. Open it in Inky or compile it with inklecate. It starts at the first Start in array order.

| In the editor | In Ink |
| --- | --- |
| Node | A numbered knot such as `scene_2` |
| Speaker and dialogue | Plain text such as `Nell: Listen.` |
| One regular output | A divert to the destination knot |
| Multiple regular outputs | Sticky choices labelled with destination titles |
| Choice option | A sticky choice with a bracketed label, so it can appear again without echoing the reply |
| Number or flag | A `VAR` declaration prefixed with `v_` to avoid keyword collisions |
| Conditions | Guard expressions joined with `&&` |
| Effects | Assignments in the original order before the divert |
| End | `-> END` |

An invalid rule, invalid variable name, missing Start or unresolved destination blocks export. Fix it using **Story check**. A node with no exits ends the run. An invisible fallback ends it if every choice is hidden. This loses the distinction between an intended ending and a dead end.

Ink has its own numeric precision and whitespace rules. Blank lines, leading spaces, very large numbers and decimal comparisons may differ. Multi-line option labels become one line. Node IDs, original knot titles, canvas layout, speaker identity as metadata, colours, portraits, edit history, HTML themes and saved progress do not transfer. The exporter escapes Ink punctuation in prose. It does not interpret dialogue as hand-written Ink.

The Rust round-trip test reads the generated subset independently and compares narration, entry point, initial values, ending kinds, labels, conditions, effects and destinations for the three examples. It does not parse arbitrary Ink.

## Twee

**Export Twee** writes plain passages and links. The opening passage is named Start. Other titles get a numeric prefix for uniqueness. Reserved link punctuation in names and labels is replaced with spaces. Lines containing unsupported Twee markup can block export. Speaker names are inline, linear outputs become links and the import creates a new opening node. Variables, guards and effects are omitted, so every exported choice is visible. Use Ink or the playable HTML download when a choice depends on previous actions.
