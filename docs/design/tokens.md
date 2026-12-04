# Design tokens — Brook Street Pianos (themes/demo)

Defined as CSS custom properties in `themes/demo/assets/css/site.css`.

## Color

| Token | Hex | Use | Contrast on paper |
| --- | --- | --- | --- |
| `--ebony` | `#1d1a17` | text, rules, buttons, keyboard | 16.9:1 |
| `--paper` | `#fdfcfa` | page background | — |
| `--spruce` | `#ead9b0` | reserved for wood-toned surfaces | — |
| `--cloth` | `#8e1b2f` | links, current page, focus ring, field errors | 8.7:1 |
| `--felt` | `#23463b` | footer background (text `#f1efe9`, 9.1:1) | — |
| `--brass` | `#6f5312` | dates and page counts | 7.0:1 |
| `--rule` | `#d8cfbf` | hairlines between list items (decorative) | — |

## Type

- Serif (body, headings): `"Iowan Old Style", "Palatino Linotype", Palatino, "Book Antiqua", Georgia, serif`.
- Sans (navigation, buttons, forms, dates): the system UI stack.
- Scale: ratio 1.25 from 18 px — 18 / 22.5 / 28.1 / 35.2 / 43.9 px. Body line height 1.65.
- Measure: 38 rem for reading text; headings capped at 22 ch.

## Layout

- One centered column of 38 rem with fluid side gutters; the blog list adds a 16 rem sidebar from
  60 rem viewport width.
- Sections separated by a 2 px ebony rule; list items by 1 px hairlines. No cards, no shadows.
- The keyboard strip: one octave (7 white keys of 24 px, 5 black keys) as an inline SVG background,
  repeated across the full width, `aria-hidden`.

## Principles

1. The instrument supplies the identity; nothing is decorative that a piano does not have.
2. One bold element (the keyboard); the rest stays plain.
3. JavaScript only where a feature needs it (the contact form).
