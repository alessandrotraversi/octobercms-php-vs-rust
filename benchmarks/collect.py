"""Builds the JSON record of one benchmark run (F11). Called by benchmarks/run.sh.

    python3 -I benchmarks/collect.py <oha output file> <kubectl top samples file>

Run parameters come from environment variables set by run.sh. The record keeps oha's own JSON
untouched under "oha" and adds what the run checked: fairness, the load generator's node and the
per-pod CPU and memory samples.
"""
import json
import os
import sys


def parse_samples(path):
    """`<unix time> <pod> <cpu> <memory>` lines from `kubectl top pods` into numbers."""
    samples = []
    with open(path) as lines:
        for line in lines:
            parts = line.split()
            if len(parts) != 4:
                continue
            at, pod, cpu, mem = parts
            cpu_m = int(cpu[:-1]) if cpu.endswith("m") else int(float(cpu) * 1000)
            mem_mib = float(mem[:-2]) if mem.endswith("Mi") else float(mem[:-2]) * 1024 if mem.endswith("Gi") else float(mem[:-2]) / 1024
            samples.append({"t": int(at), "pod": pod, "cpu_m": cpu_m, "mem_mib": mem_mib})
    return samples


def main(oha_path, samples_path):
    text = open(oha_path).read()
    start = text.find("{")
    try:
        oha = json.loads(text[start:]) if start >= 0 else None
        problem = None if oha else "no JSON from oha"
    except ValueError as error:
        oha, problem = None, f"oha output is not JSON: {error}"
    record = {
        "edition": os.environ["EDITION"],
        "pods": int(os.environ["PODS"]),
        "page": os.environ["PAGE"],
        "concurrency": int(os.environ["CONC"]),
        "run": int(os.environ["RUN"]),
        "warmup": os.environ["WARMUP"],
        "duration": os.environ["DURATION"],
        "image_tag": os.environ["TAG"],
        "host": os.environ["HOST"],
        "job_status": os.environ["STATUS"],
        "load_node": os.environ["LOAD_NODE"],
        "server_node": os.environ["SERVER_NODE"],
        "fairness": json.loads(os.environ["FAIR"]),
        "samples": parse_samples(samples_path),
        "problem": problem if os.environ["STATUS"] == "complete" else f"job {os.environ['STATUS']}",
        "oha": oha,
        "oha_output_tail": None if oha else text[-2000:],
    }
    json.dump(record, sys.stdout, indent=1)
    sys.stdout.write("\n")


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
