---
name: "deslop-ui"
description: "Use when building, designing, restyling, reviewing, or cleaning up any user interface (pages, components, forms, tables, charts, UI copy), or when asked to 'deslop' a screen."
---
# Deslop UI

Adapted from gwevans/skills (deslop-ui), with the purely stylistic rules removed.

Apply these rules to every UI you build or change. To clean up an existing screen, check it against each section, fix each violation, then delete more.

If the project's own design rules conflict with these, follow the project.

## Text

- Delete any text the user doesn't need in order to act. Don't over-explain, especially with sublabels.
- Use words customers understand, with one term per concept on every surface. Don't leak codebase details or tech jargon into the UI unless the jargon is important to the product.
- Put helpful but secondary explanations in tooltips, not on the page as sublabels or walls of text.
- Show each fact once per page.
- An input needs one label. Add a sublabel only to show an error.
- Write plain, literal copy. No slogans, cute headings, or "X, not Y" phrasing.
- Buttons name the exact action ("Create X", not "Submit").
- No eyebrow labels or zero-padded numbering ("01", "02").
- Don't use decorative or unusual characters such as ¶ or § in headings or lists.
- Never invent placeholder metrics or stats such as "6,545+ happy customers" or "7x faster". Show real data or the actual product UI.

## Less UI

- Be as minimal as reasonably possible. A page shouldn't feel busy or overwhelming.
- Delete low-value data (unnecessary counts, KPI tiles, share bars) unless the user can act on it. Keep information that builds trust, such as data freshness, sources, and unofficial or disclaimer labels.
- Use the fewest borders possible, and never nest them.
- Don't repeat a bordered input in every table row. Show the value as text with a caret, and draw the border on hover and focus.
- Never use a colored left border as an accent.
- Use a badge only for an exception the user must notice, never for the default case or plain metadata.
- Use color only for meaning. Build hierarchy with type size and weight first.
- Keep routine destructive actions neutral until the confirmation. A column of red "Remove" links reads as a column of errors.
- No glows, gradients, pulsing dots, or decorative icons.
- Never use sparkle icons. Pick an icon that matches the meaning.
- Don't use emojis as UI or navigation icons. Use a consistent icon set.
- Hide a section that doesn't apply. Show an empty state with a call to action only when the user can add the missing data, or when it usefully nudges them toward a feature.
- An empty state says what the user will get from the feature.
- Upsell and promotional UI is an exception: it can use color, repeat a call to action, and show before the user can act on it. Don't hide locked features.

## Layout

- Use proximity: related items sit close together, and larger gaps separate groups.
- Put each control next to the thing it changes.
- Keep the main content above the fold on a 14-inch laptop, and check narrow widths and phones.
- Give each view one dominant element.
- Use the project's shared page container if it has one. Inside it, use the available width before wrapping or truncating, and don't add extra max widths to text. Short forms and standalone cards may cap their width.
- Put padding on the parent instead of on each child.
- Pick one alignment per section.
- Align items exactly, and give sibling controls the same size.
- Stacked blocks share column edges. A form above the table it adds to lines its fields up with the table's columns.
- Size table columns to their content and give the leftover width to one column. Keep a row's action close to the value it changes.
- Never let a name, date, amount, or status wrap inside a table cell. Widen the column or truncate.
- Hide or style default OS scrollbars on inner lists and containers.
- No layout shift: reserve space for loading, hover, and selected states, and never change font weight on selection.

## Behavior

- Make the full row clickable, with a cue that is visible before hover.
- Show a summary first, and cap long lists with "Show more".
- Use one skeleton that matches the final layout. Never chain skeletons or flash an empty state while loading.
- Use one filled primary button per view.
- Never nest modals. Find or propose a different mechanism.
- Keep tabs and filters in the URL so views are shareable and survive a refresh.

## Consistency

- Reuse the existing component, and apply each change to all sibling pages.
- Keep pages simple but not bland, with one strong visual anchor.
- Show logos instead of words for brands, dependencies, and integrations when possible.
- Use monospace only for literal machine text (code, commands, IDs).
- Always show isolated data points in charts.

## Process

- For a large redesign, sketch about 3 structurally different options and wait for a choice before coding.
- If design tools or MCPs are available, use them for product research.
- Critique your own screen, then delete more, before showing it.
- When removing UI, clean up obsolete plumbing and dead code.
