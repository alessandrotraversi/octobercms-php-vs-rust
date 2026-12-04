# Demo theme review — 2026-12-04 (self-review, design-critic run pending)

Reviewer: the implementing agent, using the design-critic rubric. **This is not the independent
design-critic review the PRD asks for**; run the `design-critic` agent on `themes/demo` and record
its verdict next to this file before F10 is marked `passing`.

Evidence: screenshots of 7 pages at 1280 px and 390 px (Playwright + Chrome); axe-core 4.14.1 with
WCAG 2.0/2.1/2.2 A and AA rules: 0 serious or critical violations on every page; 0 console errors.

| Criterion | Score (1–5) | Notes |
| --- | --- | --- |
| Design quality | 4 | Clear hierarchy, consistent rules, comfortable measure; the blog list is long but calm. |
| Originality | 4 | The keyboard strip and the felt/cloth palette come from the subject; no stock patterns. |
| Craft | 4 | Spacing and type scale consistent; dates and links unified after the first pass. |
| Functionality | 5 | Skip link, focus rings, current page marked, form errors beside fields, works without JS except the form. |

Changes made after the first screenshots:

- Seed posts rewritten from "Demo post NN" filler to workshop notes (slugs and dates unchanged).
- Dates unified to day-month-year (`25 Jan 2026`, `7 January 2026`) for a British business.
- Pagination links "Older notes" / "Newer notes" instead of arrow glyphs.

Open points (not blocking):

- The post page's `<title>` is the generic "Workshop note"; October would need a component-provided
  title, which the PoC does not have.
- The mobile navigation wraps to two lines at 390 px; acceptable, could become a compact list later.
