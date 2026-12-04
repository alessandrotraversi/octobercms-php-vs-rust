# Implementation Plan: Reference Twin Plugin for October v4

Branch: `feat/F06-twin-plugin` (stacked on F10, the latest branch).

### Phase 1: Plugin

1. **Plugin skeleton** - `Plugin.php` with details, the three components and the seed command; README with the clean-room note.
2. **Data** - migrations for the two demo tables, `DemoData` queries, `octoberrs:demo-seed`, synced seed file.
3. **Components** - `blogPosts`, `blogPost`, `contactForm` as in spec §3 and §5.
4. **Shared files** - `scripts/sync-shared.sh` (copy and `--check`), wired into `scripts/gates.sh`.

### Phase 2: Install and verify on October v4

5. **Install script** - `install-v4.sh` links the plugin, migrates, seeds, activates `themes/demo`; `php/README.md` updated.
6. **Live check** - run October v4 with the plugin and compare `/blog`, a post, a missing post and the contact form with October RS.

### Phase 3: Capture procedure and fixtures

7. **Capture script** - `scripts/capture-v4.py` and `docs/qa/test-plan.md` normalizations.
8. **Fixtures** - capture the first cases for routing, rendering, components and AJAX; update parity specs (resolve UNVERIFIED where captured).
9. **Evaluate** - eval report, progress file, PR.
