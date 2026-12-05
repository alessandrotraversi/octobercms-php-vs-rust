# Implementation Plan: E2E Suite on Kubernetes

Branch: `feat/F13-e2e` (stacked on F11).

### Phase 1: Evidence
1. **Access log** - one line per request in October RS, probes excluded.

### Phase 2: Suite
2. **Checks** - HTTP and browser checks for one combination.
3. **Runner and report** - six combinations, pod log counts, HTML comparison, report and table.

### Phase 3: Run
4. **Cluster run** on the Mac mini; eval report.
