# 0014 — Benchmark fairness rules

- Status: Superseded by 0018 (benchmark moved to a local k3d cluster with 1, 2 and 3 pods)
- Date: 2026-12-03
- Deciders: architect, qa-engineer, pm-october

## Context

The benchmark will be quoted in the proposal, the video and possibly in public. Laravel reports about
18x the throughput of Laravel PHP in its own internal benchmark; that is Laravel's number under its
own conditions. A comparison that favors October RS through setup choices would cost credibility with
the October team, who know how to run October fast.

## Decision

1. **Same machine, same data, same theme:** both runtimes on the benchmark machine, the same SQLite
   file, `themes/demo/` with the F06 twin on October v4.
   **Benchmark machine: the project owner's Mac mini (Apple silicon, macOS), only.** Decided
   2026-12-03. Both runtimes run natively on macOS (no Docker or Linux VM), so neither pays a
   virtualization cost. Every published result is labeled "measured on a Mac mini (Apple silicon,
   macOS), not on a production Linux server", next to the hardware record.
2. **Same front door:** both behind the same nginx configuration as a reverse proxy (October v4 via
   PHP-FPM, October RS via HTTP upstream); `oha` hits nginx.
3. **October v4 tuned as its team would run it:** production mode, debug off, OPcache on with
   validation of timestamps off, template caching on, Composer autoloader optimized, PHP-FPM workers
   sized to CPU cores. The exact `php.ini` and FPM settings are committed.
4. **October RS as shipped:** release build, the default worker count of Laravel Rust's runtime.
5. **Procedure:** 10 s warm-up, then 3 runs of 30 s per page and concurrency (10, 50); report median
   requests per second, p50/p99 latency, errors, peak RSS of application processes. Runs with more
   than 0.1% errors are invalid.
6. **Publication:** raw JSON, the machine record and exact commands are committed; the results page is
   generated from the JSON; Laravel's 18x is never presented as ours.
7. **Review:** before any number leaves the repository, the October team is offered the setup to
   review, and their tuning suggestions are applied and re-run.

## Alternatives

- `php artisan serve` for October: unrealistic and unfair.
- October RS direct without nginx: makes the comparison about proxies, not runtimes.

## Consequences

- The numbers will probably be less dramatic than Laravel's headline, and far easier to defend.

## Deferred

Benchmarks on Linux servers and on Laravel Cloud. If the October team asks for server numbers, the
same scripts run on Linux without changes; that run would get its own results file.
