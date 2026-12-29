# Importing Twee

Open **Import Twee**, choose a UTF-8 file or paste text, and select **Preview import**. Read the report before selecting **Replace draft with Twee**. This replaces the graph in one undoable edit. Empty imports leave it alone.

```twee
:: Start
A bell rings across the water.
[[Cross the bay->Island]]
[[Stay ashore|Pier]]

:: Island
The boat has gone.
[[Pier<-Swim back]]

:: Pier
You wait until morning.
```

- A passage starts with `:: Title`. Titles are case-sensitive. The opening node points to `Start` or, if absent, the first passage.
- Each link occupies its own line. Use `[[Title]]`, `[[label->Title]]`, `[[label|Title]]`, or `[[Title<-label]]`. Prose becomes plain text. Links become choices below it. Passages without links become endings.
- Missing targets remain visible as unconnected choices. The report names their lines. It also lists skipped tags, coordinates, duplicate passages, text before a header, StoryData, StoryTitle, StoryInit, script and stylesheet passages.
- This is a plain-text subset. Inline links, malformed links, and macro lines such as `<<set ...>>` are skipped with line numbers. Angle brackets, HTML and other story-format syntax stay literal text. There is no evaluation of macros, styles or scripts. Add variable rules after import.
