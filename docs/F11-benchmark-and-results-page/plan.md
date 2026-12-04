# Implementation Plan: Benchmark and Results Page

Branch: `feat/F11-benchmark` (stacked on F12).

### Phase 1: Load in the cluster
1. **oha image and Job** - image, build target, Job template.
2. **Traefik placement** - on the server node, waited for by `cluster.sh up`.

### Phase 2: Runner and report
3. **Runner** - matrix, deploys, fairness, sampling, records, environment.
4. **Report** - summary, Markdown, results page, `--check`; reproducibility comparison; README.

### Phase 3: Runs
5. **Quick run, then two full runs** on the Mac mini; commit results and page; eval report.
