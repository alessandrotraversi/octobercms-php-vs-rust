"""Benchmark report (F11): summary, results Markdown and results page, generated from raw JSON only.

    python3 -I benchmarks/report.py benchmarks/results/<date>-k3d            write everything
    python3 -I benchmarks/report.py benchmarks/results/<date>-k3d --no-site  skip the page (quick runs)
    python3 -I benchmarks/report.py benchmarks/results/<date>-k3d --check    regenerate in memory and
                                                                             fail if any output differs
    --site <path> writes the page elsewhere (tests).
    --repeat <dir> adds a second full run of the same matrix: the Markdown gets a section comparing
                   every median, the page the repeat run's p99 next to this run's.

Outputs: <dir>/summary.json, <dir>.md, and benchmarks/site/index.html. Every figure on the page and
in the Markdown comes from the run records; nothing is typed by hand. A run is invalid (and left out
of every median) when its error rate is above 0.1%, its job did not complete, the other edition had
pods, an app pod was not 1 CPU / 1 GiB with requests = limits, the pod count was wrong, or the load
generator was not on the server node.
"""
import html
import json
import statistics
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SITE = ROOT / "benchmarks" / "site" / "index.html"
MAX_ERROR_RATE = 0.001
EDITIONS = {"php": "October v4 (PHP)", "rust": "October RS (Rust)"}
PAGES = {
    "/": "Home: layout, partials, no database",
    "/blog": "Blog list: database query and pagination",
    "/blog/post/demo-post-01": "Blog post: route parameter and database lookup",
    "/about": "About: partials and Markdown content",
}
CHART_CONCURRENCY = 50
REPRO_TOLERANCE = 0.10   # requests per second must repeat within this (PRD F11, compare.py)


def error_rate(oha):
    statuses = oha.get("statusCodeDistribution", {})
    errors = sum(oha.get("errorDistribution", {}).values())
    bad = sum(n for code, n in statuses.items() if not str(code).startswith("2"))
    total = sum(statuses.values()) + errors
    return (errors + bad) / total if total else 1.0, total


def problems(record):
    found = []
    if record.get("problem"):
        found.append(record["problem"])
    oha = record.get("oha")
    if oha:
        rate, total = error_rate(oha)
        if total == 0:
            found.append("no requests")
        elif rate > MAX_ERROR_RATE:
            found.append(f"error rate {rate:.3%} above 0.1%")
    fair = record["fairness"]
    if fair["other_edition_pods"]:
        found.append(f"other edition had {fair['other_edition_pods']} pods")
    if len(fair["pods"]) != record["pods"]:
        found.append(f"{len(fair['pods'])} pods instead of {record['pods']}")
    if not all(p["guaranteed"] for p in fair["pods"]):
        found.append("an app pod was not 1 CPU / 1 GiB with requests = limits")
    if record["load_node"] != record["server_node"]:
        found.append(f"load generator on {record['load_node']}, not the server node")
    return found


def load(directory):
    records = []
    for path in sorted(directory.glob("oha-*.json")):
        record = json.loads(path.read_text())
        record["file"] = path.name
        record["invalid"] = problems(record)
        records.append(record)
    if not records:
        sys.exit(f"report.py: no run records in {directory}")
    return records


def per_pod_usage(record):
    """Mean CPU per pod over the measured window (cgroup snapshots; older records: metrics-server
    samples) and the highest memory sample of any pod."""
    by_pod = {}
    for s in record["samples"]:
        by_pod.setdefault(s["pod"], []).append(s)
    window = record.get("cpu_window_m") or {}
    if window:
        cpu = list(window.values())
    elif by_pod:
        cpu = [statistics.mean(x["cpu_m"] for x in v) for v in by_pod.values()]
    else:
        return None
    mem = [max(x["mem_mib"] for x in v) for v in by_pod.values()]
    return {"cpu_m_mean": round(statistics.mean(cpu)), "mem_mib_max": round(max(mem), 1) if mem else None}


def summarize(records):
    cells = {}
    for r in records:
        key = (r["edition"], r["pods"], r["page"], r["concurrency"])
        cells.setdefault(key, []).append(r)
    summary = []
    for (edition, pods, page, conc), runs in sorted(cells.items()):
        valid = [r for r in runs if not r["invalid"]]
        cell = {
            "edition": edition, "pods": pods, "page": page, "concurrency": conc,
            "runs": len(runs), "valid_runs": len(valid),
            "invalid": [{"file": r["file"], "why": r["invalid"]} for r in runs if r["invalid"]],
        }
        if valid:
            rps = [r["oha"]["summary"]["requestsPerSec"] for r in valid]
            p50 = [r["oha"]["latencyPercentiles"]["p50"] * 1000 for r in valid]
            p99 = [r["oha"]["latencyPercentiles"]["p99"] * 1000 for r in valid]
            usage = [u for u in (per_pod_usage(r) for r in valid) if u]
            cell.update({
                "rps_median": round(statistics.median(rps), 1),
                "rps_runs": [round(x, 1) for x in rps],
                "p50_ms_median": round(statistics.median(p50), 2),
                "p99_ms_median": round(statistics.median(p99), 2),
                "error_rate_max": max(error_rate(r["oha"])[0] for r in valid),
                "cpu_m_per_pod": round(statistics.median(u["cpu_m_mean"] for u in usage)) if usage else None,
                "mem_mib_per_pod": max((u["mem_mib_max"] for u in usage if u["mem_mib_max"] is not None), default=None),
            })
        summary.append(cell)
    index = {(c["edition"], c["pods"], c["page"], c["concurrency"]): c for c in summary}
    for c in summary:
        one = index.get((c["edition"], 1, c["page"], c["concurrency"]))
        if "rps_median" in c and one and "rps_median" in one:
            c["scaling_efficiency"] = round(c["rps_median"] / (c["pods"] * one["rps_median"]), 3)
    return summary


def fmt(value, digits=0):
    if value is None:
        return "—"
    return f"{value:,.{digits}f}"


def change(a, b):
    """Relative change from a to b, or None."""
    return None if a is None or b is None or a == 0 else (b - a) / a


def pct(value):
    return "–" if value is None else f"{value:+.1%}"


def repeat_section(directory, summary, other_dir, other):
    """Markdown: every cell's medians in this run and the repeat run, with the change."""
    index = {(c["edition"], c["pods"], c["page"], c["concurrency"]): c for c in other}
    rps_changes = [change(c.get("rps_median"), index.get(k, {}).get("rps_median"))
                   for c in summary for k in [(c["edition"], c["pods"], c["page"], c["concurrency"])]]
    within = sum(1 for x in rps_changes if x is not None and abs(x) <= REPRO_TOLERANCE)
    lines = [
        f"## Repeat run: `{other_dir.name}`",
        "",
        f"The same matrix run on the same machine another time. Requests per second repeat within "
        f"{REPRO_TOLERANCE:.0%} in {within} of {len(rps_changes)} cells. Latency medians are shown with",
        "their change: with pods at their CPU limit, requests wait in queues and the wait varies between",
        "runs more than throughput does.",
        "",
    ]
    for page in sorted({c["page"] for c in summary}, key=lambda p: list(PAGES).index(p) if p in PAGES else 99):
        lines += [f"### `{page}`", "",
                  "| Edition | Pods | Concurrency | req/s | repeat | change | p50 ms | repeat | change | p99 ms | repeat | change |",
                  "| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |"]
        for c in summary:
            if c["page"] != page:
                continue
            o = index.get((c["edition"], c["pods"], c["page"], c["concurrency"]), {})
            row = [c["edition"], str(c["pods"]), str(c["concurrency"])]
            for key, digits in (("rps_median", 1), ("p50_ms_median", 2), ("p99_ms_median", 2)):
                row += [fmt(c.get(key), digits), fmt(o.get(key), digits), pct(change(c.get(key), o.get(key)))]
            lines.append("| " + " | ".join(row) + " |")
        lines.append("")
    return lines


def markdown(directory, env, summary, records=(), repeat=None):
    m, d = env["machine"], env["docker"]
    # Images of the pods that served the runs (recorded per run, after each deploy); older results
    # only have the snapshot environment.sh took before the first deploy.
    served = sorted({image for r in records for pod in r.get("fairness", {}).get("pods", []) for image in pod.get("images", {})})
    lines = [
        f"# Benchmark results: {directory.name}",
        "",
        "Local k3d cluster on a Mac mini (ADR 0018). Generated by `benchmarks/report.py` from the run",
        f"records in `benchmarks/results/{directory.name}/`; do not edit by hand.",
        "",
        "## Environment",
        "",
        f"- Machine: {m['model']}, {m['cpu']}, {m['cpus']} CPUs, {int(m['memory_bytes']) // 2**30 if str(m['memory_bytes']).isdigit() else m['memory_bytes']} GiB memory, macOS {m['os']}",
        f"- Docker: {d['operating_system']}, engine {d['server_version']}, VM {d['vm_cpus']} CPUs, MemTotal {d['vm_mem_total_bytes']} bytes",
        f"- k3d: {env['k3d']}",
        "- Nodes: " + "; ".join(f"{n['name']} ({'app' if n['app'] else ', '.join(n['roles']) or 'server'}, {n['kubelet']}, {n['containerd']})" for n in env["nodes"]),
        f"- Image tag: `{env['image_tag']}` (commit `{env['commit']}`)",
        "- Base images (`deploy/images.env`): " + ", ".join(f"`{line}`" for line in env["base_images"] if "=" in line and not line.startswith("#")),
        ("- Images of the pods measured: " + ", ".join(f"`{k}`" for k in served)) if served else
        ("- Running images (before the first deploy): " + ", ".join(f"`{k}`" for k in sorted(env["running_images"]))),
        (f"- October v4 on Laravel Octane (Swoole), {env.get('octane_workers', 2)} workers per pod, "
         f"recycled every {env.get('octane_max_requests', 500)} requests (ADR 0023)"
         if env.get("php_server") == "octane" else
         f"- php-fpm workers per October v4 pod: {env.get('php_fpm_max_children', 8)} (static pool)"),
        "- `mise.toml`: " + ", ".join(f"`{t}`" for t in env["mise_tools"]),
        "",
        "## Commands",
        "",
        "```bash",
        "mise run k8s:up",
        "scripts/k8s/build.sh all",
        env["command"].strip(),
        "```",
        "",
        "Per run: oha on the server node through Traefik, warm-up then measured window; per pod 1 CPU and",
        "1 GiB (requests = limits); the other edition at 0 pods; data reseeded at every deploy. CPU m/pod:",
        "each pod's cgroup CPU time over the measured window (all its containers), mean of the pods;",
        "Mem MiB/pod: the highest metrics-server sample.",
        "",
        "## Results (medians of valid runs)",
        "",
    ]
    for page in sorted({c["page"] for c in summary}, key=lambda p: list(PAGES).index(p) if p in PAGES else 99):
        lines += [f"### `{page}`", "", "| Edition | Pods | Concurrency | req/s | p50 ms | p99 ms | Scaling | CPU m/pod | Mem MiB/pod | Valid runs |",
                  "| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |"]
        for c in summary:
            if c["page"] != page:
                continue
            lines.append(
                f"| {c['edition']} | {c['pods']} | {c['concurrency']} | {fmt(c.get('rps_median'), 1)} | "
                f"{fmt(c.get('p50_ms_median'), 2)} | {fmt(c.get('p99_ms_median'), 2)} | "
                f"{fmt(c.get('scaling_efficiency'), 2)} | {fmt(c.get('cpu_m_per_pod'))} | "
                f"{fmt(c.get('mem_mib_per_pod'), 1)} | {c['valid_runs']}/{c['runs']} |")
        lines.append("")
    invalid = [i for c in summary for i in c["invalid"]]
    lines += ["## Invalid runs", ""]
    lines += [f"- `{i['file']}`: {'; '.join(i['why'])}" for i in invalid] or ["None."]
    if repeat:
        lines += [""] + repeat_section(directory, summary, *repeat)
    lines += ["", "Laravel's own \"18x\" figure is Laravel's, not a result of this benchmark.", ""]
    return "\n".join(lines)


def bars(values, title, unit, digits):
    """Grouped bars: values[(pods, edition)] -> number or None. Inline SVG, no script."""
    width, height, left, bottom, top = 360, 226, 44, 34, 46
    pods = sorted({p for p, _ in values})
    top_value = max([v for v in values.values() if v is not None] or [1])
    scale = (height - bottom - top) / top_value
    group = (width - left - 10) / max(len(pods), 1)
    bar = min(28, group / 3)
    out = [f'<svg viewBox="0 0 {width} {height}" role="img" aria-label="{html.escape(title)}">',
           f'<text x="0" y="14" class="t">{html.escape(title)}</text>',
           f'<line x1="{left}" y1="{height - bottom}" x2="{width - 6}" y2="{height - bottom}" class="axis"/>']
    for gi, p in enumerate(pods):
        x0 = left + gi * group + (group - 2 * bar - 6) / 2
        for ei, edition in enumerate(EDITIONS):
            v = values.get((p, edition))
            x = x0 + ei * (bar + 6)
            if v is None:
                out.append(f'<text x="{x + bar / 2:.1f}" y="{height - bottom - 4}" class="v" text-anchor="middle">—</text>')
                continue
            h = v * scale
            y = height - bottom - h
            out.append(f'<rect x="{x:.1f}" y="{y:.1f}" width="{bar:.1f}" height="{h:.1f}" class="{edition}"><title>{EDITIONS[edition]}, {p} pod(s): {fmt(v, digits)} {unit}</title></rect>')
            out.append(f'<text x="{x + bar / 2:.1f}" y="{y - 4:.1f}" class="v" text-anchor="middle">{fmt(v, digits)}</text>')
        out.append(f'<text x="{left + gi * group + group / 2:.1f}" y="{height - bottom + 16}" class="l" text-anchor="middle">{p} pod{"s" if p > 1 else ""}</text>')
    out.append("</svg>")
    return "".join(out)


def site(directory, env, summary, repeat=None):
    index = {(c["edition"], c["pods"], c["page"], c["concurrency"]): c for c in summary}
    again = {(c["edition"], c["pods"], c["page"], c["concurrency"]): c for c in repeat[1]} if repeat else {}
    concurrencies = sorted({c["concurrency"] for c in summary})
    chart_c = CHART_CONCURRENCY if CHART_CONCURRENCY in concurrencies else concurrencies[-1]
    sections = []
    again_head = '<th colspan="2" scope="colgroup">p99 ms, repeat run</th>' if again else ""
    again_sub = '<th scope="col">PHP</th><th scope="col">Rust</th>' if again else ""
    for page in sorted({c["page"] for c in summary}, key=lambda p: list(PAGES).index(p) if p in PAGES else 99):
        rps = {(p, e): index.get((e, p, page, chart_c), {}).get("rps_median") for e in EDITIONS for p in (1, 2, 3) if (e, p, page, chart_c) in index}
        p99 = {(p, e): index.get((e, p, page, chart_c), {}).get("p99_ms_median") for e in EDITIONS for p in (1, 2, 3) if (e, p, page, chart_c) in index}
        rows = []
        for c in concurrencies:
            for p in (1, 2, 3):
                cells = [index.get((e, p, page, c)) for e in EDITIONS]
                if not any(cells):
                    continue
                def col(key, digits, source=None):
                    if source is None:
                        return "".join(f"<td>{fmt((cell or {}).get(key), digits)}</td>" for cell in cells)
                    return "".join(f"<td class='again'>{fmt(source.get((e, p, page, c), {}).get(key), digits)}</td>" for e in EDITIONS)
                p99_again = col("p99_ms_median", 1, again) if again else ""
                rows.append(f"<tr><th scope='row'>{c}</th><td>{p}</td>{col('rps_median', 0)}{col('p99_ms_median', 1)}{p99_again}{col('scaling_efficiency', 2)}</tr>")
        sections.append(f"""
<section>
  <h2><code>{html.escape(page)}</code></h2>
  <p class="what">{html.escape(PAGES.get(page, ""))}</p>
  <div class="charts">{bars(rps, f"Requests per second, concurrency {chart_c}", "req/s", 0)}{bars(p99, f"p99 latency (ms), concurrency {chart_c}", "ms", 1)}</div>
  <div class="scroll"><table>
    <thead><tr><th rowspan="2" scope="col">Concurrency</th><th rowspan="2" scope="col">Pods</th><th colspan="2" scope="colgroup">req/s</th><th colspan="2" scope="colgroup">p99 ms</th>{again_head}<th colspan="2" scope="colgroup">Scaling efficiency</th></tr>
    <tr><th scope="col">PHP</th><th scope="col">Rust</th><th scope="col">PHP</th><th scope="col">Rust</th>{again_sub}<th scope="col">PHP</th><th scope="col">Rust</th></tr></thead>
    <tbody>{''.join(rows)}</tbody>
  </table></div>
</section>""")
    invalid = sum(len(c["invalid"]) for c in summary)
    m, d = env["machine"], env["docker"]
    repeat_note = ""
    if repeat:
        changes = [change(c.get("rps_median"), again.get((c["edition"], c["pods"], c["page"], c["concurrency"]), {}).get("rps_median")) for c in summary]
        within = sum(1 for x in changes if x is not None and abs(x) <= REPRO_TOLERANCE)
        repeat_note = (f"""
    <p>Repeat full run, <code>benchmarks/results/{html.escape(repeat[0].name)}/</code>: requests per second
    within {REPRO_TOLERANCE:.0%} in {within} of {len(changes)} cells. Its p99 is shown next to this run's: with pods at
    their CPU limit, queueing makes latency vary between runs more than throughput.</p>""")
    return f"""<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>October v4 and October RS: benchmark on a local k3d cluster</title>
<style>
:root {{ --ink:#1d232b; --muted:#5b6672; --rule:#d9dee4; --php:#4f5d95; --rust:#b0541c; --bg:#fbfbf9; }}
* {{ box-sizing:border-box; }}
body {{ margin:0; background:var(--bg); color:var(--ink); font:16px/1.55 "Iowan Old Style","Palatino Linotype",Palatino,Georgia,serif; }}
main {{ max-width:960px; margin:0 auto; padding:48px 24px 72px; }}
h1 {{ font-size:2rem; line-height:1.2; margin:0 0 .5rem; font-weight:600; }}
h2 {{ font:600 1.15rem/1.3 ui-sans-serif,system-ui,sans-serif; margin:0; }}
p {{ max-width:68ch; }}
.lede {{ color:var(--muted); margin-top:0; }}
.key {{ display:flex; gap:24px; font:14px ui-sans-serif,system-ui,sans-serif; margin:24px 0 8px; }}
.key span::before {{ content:""; display:inline-block; width:12px; height:12px; margin-right:8px; vertical-align:-1px; }}
.key .php::before {{ background:var(--php); }} .key .rust::before {{ background:var(--rust); }}
section {{ border-top:1px solid var(--rule); padding:28px 0 8px; }}
.what {{ color:var(--muted); margin:.25rem 0 12px; }}
.charts {{ display:grid; grid-template-columns:repeat(auto-fit,minmax(300px,1fr)); gap:16px; }}
svg {{ width:100%; height:auto; font:12px ui-sans-serif,system-ui,sans-serif; }}
svg .t {{ font-weight:600; fill:var(--ink); }} svg .v,svg .l {{ fill:var(--muted); }}
svg .axis {{ stroke:var(--rule); }} svg .php {{ fill:var(--php); }} svg .rust {{ fill:var(--rust); }}
.scroll {{ overflow-x:auto; }}
table {{ border-collapse:collapse; width:100%; margin:16px 0 8px; font:14px/1.4 ui-sans-serif,system-ui,sans-serif; font-variant-numeric:tabular-nums; }}
th,td {{ padding:6px 8px; border-bottom:1px solid var(--rule); text-align:right; }}
td.again {{ color:var(--muted); }}
thead th {{ color:var(--muted); font-weight:600; }}
footer {{ border-top:1px solid var(--rule); margin-top:32px; padding-top:16px; color:var(--muted); font-size:14px; }}
code {{ font-family:ui-monospace,SFMono-Regular,Menlo,monospace; font-size:.92em; }}
</style>
</head>
<body>
<main>
  <h1>October v4 and October RS on the same theme</h1>
  <p class="lede">Local k3d cluster on a Mac mini. One edition at a time, 1 CPU and 1 GiB per pod, the same
  ingress, database and seed. Medians of {max(c["runs"] for c in summary)} runs per cell; invalid runs left out: {invalid}.</p>
  <div class="key" aria-hidden="true"><span class="php">{EDITIONS["php"]}</span><span class="rust">{EDITIONS["rust"]}</span></div>
  {''.join(sections)}
  <footer>
    <p>Scaling efficiency = requests per second with n pods ÷ (n × requests per second with 1 pod).
    Runs with more than 0.1% errors are invalid and not shown.</p>{repeat_note}
    <p>{html.escape(m["model"])}, {html.escape(m["cpu"])}; Docker VM {html.escape(str(d["vm_cpus"]))} CPUs; images <code>{html.escape(env["image_tag"])}</code>.
    Full environment and commands: <code>benchmarks/results/{html.escape(directory.name)}.md</code>.
    Generated from <code>benchmarks/results/{html.escape(directory.name)}/</code> by <code>benchmarks/report.py</code>.</p>
  </footer>
</main>
</body>
</html>
"""


def main(argv):
    if not argv:
        sys.exit(__doc__)
    directory = Path(argv[0]).resolve()
    records = load(directory)
    env = json.loads((directory / "environment.json").read_text())
    if env.get("php_server") == "octane":   # ADR 0023: label the PHP edition by its server
        EDITIONS["php"] = "October v4 (PHP, Octane)"
    summary = summarize(records)
    repeat = None
    if "--repeat" in argv:
        other_dir = Path(argv[argv.index("--repeat") + 1]).resolve()
        repeat = (other_dir, summarize(load(other_dir)))
    outputs = {
        directory / "summary.json": json.dumps(summary, indent=1) + "\n",
        directory.with_suffix(".md"): markdown(directory, env, summary, records, repeat),
    }
    site_path = Path(argv[argv.index("--site") + 1]).resolve() if "--site" in argv else SITE
    if "--no-site" not in argv:
        outputs[site_path] = site(directory, env, summary, repeat)
    if "--check" in argv:
        stale = [p for p, text in outputs.items() if not p.exists() or p.read_text() != text]
        for p in stale:
            print(f"differs from the records: {p}")
        return 1 if stale else 0
    for path, text in outputs.items():
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)
        print(f"wrote {path}")
    bad = sum(len(c["invalid"]) for c in summary)
    print(f"{len(records)} runs, {len(summary)} cells, {bad} invalid run(s)")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
