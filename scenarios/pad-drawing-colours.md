# A Pad draws an Agent's colours in the Pad's own tones (U9635a to U9635c)

Module: `apps/desktop` (the webview, `src/pads`). Ids: U9635a–U9635c.

Work order: [#9635](https://github.com/saadshahd/roundup/issues/9635). Owner, 2026-12-11: "the colors of that drawn in pad state is bad we need to fix that on our level". Narrows U148, U149 and PK1; changes no contract, App seam command or Token, and no Agent guidance: an Agent cannot know the user's theme.

Terms: Pad, Agent (`GLOSSARY.md`). A Pad tone is one of `--pad-blue`, `--pad-green`, `--pad-purple`, `--pad-red`, `--pad-amber` (the `padTones` of `apps/desktop/src/pads/mermaidBlock.ts`); the ground is `--ground`. An Agent colour is a colour an Agent wrote into a block: `style`, `classDef` or `fill` in Mermaid source, `backgroundColor` or `strokeColor` in a stored `excalidraw` scene, a `style` in a statechart.

**U9635a one mapping turns an Agent colour into a Pad tone and the ink on it.** Given a function `padDrawingColour(agentColour, theme)` in `apps/desktop/src/pads/`, then:
- a colour whose hue is near a Pad tone's maps to that tone; a near-white, near-black or low-chroma colour maps to the ground; an unparseable colour or `transparent` maps to no colour, so the shape keeps today's look;
- the result holds the fill and the ink for a label on it, and the ink meets WCAG AA 4.5:1 on that fill in both the light and the dark theme;
- the same input and theme give the same output, and the mapping reads and writes no block source.

Tests: `u9635a_an_agent_colour_maps_to_a_pad_tone`, `u9635a_the_ink_meets_aa_on_every_tone_in_both_themes` and `u9635a_an_unmappable_colour_keeps_todays_look`, in `apps/desktop/src/pads/`. These are the one guard: a drawn shape's fill that is not a Pad tone, the ground or no colour fails them (no pixel test).

**U9635b every block that draws an Agent colour draws it through that mapping.** Given a Pad whose `mermaid` block holds `style` and `classDef` fills (a pale green diamond, a pale peach box), an `excalidraw` block from Mermaid source with the same fills, an `excalidraw` block holding a stored scene with `backgroundColor` and `strokeColor`, a statechart with a coloured state, and a `pick` block (PK1) whose options hold those blocks, then in the light and the dark theme:
- each filled shape draws in the tone U9635a gives its colour, and its label takes that mapping's ink; no shape keeps the Agent's own fill, and none draws a light block under light text;
- a shape with no Agent colour draws as today;
- the colours the renderer holds come from the Pad's tokens, so a theme switch redraws them; Excalidraw's dark-theme filter never inverts an Agent fill.

Tests: `u9635b_a_mermaid_agent_fill_draws_as_a_pad_tone`, `u9635b_a_drawing_agent_fill_draws_as_a_pad_tone`, `u9635b_a_statechart_agent_fill_draws_as_a_pad_tone` and `u9635b_a_pick_option_draws_its_agent_fill_as_a_pad_tone`, in `apps/desktop/src/pads/` (each reads the colours the real renderer hands to Mermaid, Excalidraw or the statechart DOM, never pixels).

**U9635c the stored block stays byte-exact.** Given any block of U9635b, when the Pad draws it, is edited elsewhere and saves, then the block's source bytes, Agent colours included, are unchanged and the draw makes no `pad.write` call (U148). Test: `u9635c_drawing_an_agent_colour_leaves_the_block_bytes_unchanged` in `apps/desktop/src/pads/`.

Policy: the design critic judges, from `just capture U9635b`, the Pad of the issue (a green diamond and a peach box beside plain boxes) at 1512×950 in the dark and the light theme: every label is readable on its shape and the drawing holds one palette. Moves D2 and D5 (`docs/design-system.md`, heading **The checks**). Tests check the mapping and what the renderers receive, never looks (rule 10).
