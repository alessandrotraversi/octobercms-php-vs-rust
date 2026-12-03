# 0015 — Plugins after the PoC: compiled crates plus a WASM tier

- Status: Proposed (not part of the PoC; written so PoC choices do not block it)
- Date: 2026-12-03
- Deciders: architect, security-specialist, pm-october; final call with the October team

## Context

October's Marketplace installs plugins from the backend at runtime. Laravel Rust packages are Cargo
crates wired into the binary through service providers at compile time; there is no runtime loading.
Plugins also carry the most third-party risk.

## Decision (proposed)

Two tiers behind one October RS plugin API (components, AJAX handlers, routes, settings, migrations):

1. **Compiled plugins:** Cargo crates with a service provider; a project manifest lists them; a build
   service (an extension of October's Update Gateway) produces each site's binary. Full speed, full API.
2. **WASM plugins:** WebAssembly components loaded at runtime (for example with wasmtime), installable
   from a backend, restricted to a narrow host API with capability and resource limits. Slower, safer.

PoC constraints that keep this open:

- The `Component` trait (ADR 0009) uses October RS types only, so a WASM adapter can implement it.
- The registry is built from a list at startup, so it can be extended with WASM components later.
- No component code may reach into `framework` directly.

## Alternatives

- Dynamic libraries (`.so`/`.dylib`): no stable Rust ABI; fragile and unsafe.
- Compiled only: simplest, but loses runtime install from the backend.
- Embedding PHP for legacy plugins: contradicts the product.

## Consequences

- The PoC demonstrates the compiled path implicitly (its three components are compiled in).

## Deferred

All of it, until the October team has answered the proposal.
