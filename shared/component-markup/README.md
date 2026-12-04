# Component default markup

One file per component, shared byte for byte by both editions (ADR 0013):

- October RS embeds these files at compile time (`rust/crates/october-rs/src/component/`).
- The October v4 twin plugin (`php/plugins/octoberrs/demo/`, F06) uses copies made by a script, and a
  check fails if they differ.

The markup is October Twig, written so that the same text renders on October v4 (where `__SELF__` is
the component object) and on October RS (where `__SELF__` is the component with its variables).
A theme overrides it with `partials/<alias>/default.htm`.
