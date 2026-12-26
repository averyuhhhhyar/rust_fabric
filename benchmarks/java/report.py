"""Summarize matched JVM forks. A batch is a sampling unit, never a trial."""
from collections import Counter, defaultdict
from functools import lru_cache
import json
import math
import random
from statistics import mean, median, stdev


def percentile(sorted_values, p):
    return sorted_values[math.ceil(len(sorted_values) * p) - 1]


@lru_cache(maxsize=16)
def median_ranks(n):
    # Replay the same bootstrap draws over all metrics. A resampled median
    # depends only on the middle one or two order statistics.
    rng = random.Random(0xFAB1C)
    ranks = Counter()
    for _ in range(5000):
        sample = sorted(rng.choices(range(n), k=n))
        ranks[sample[(n - 1) // 2], sample[n // 2]] += 1
    return ranks


def interval(values):
    data = sorted(values)
    medians = sorted(((data[a] + data[b]) / 2, count)
                     for (a, b), count in median_ranks(len(data)).items())
    limits = []
    cumulative = 0
    for value, count in medians:
        cumulative += count
        for threshold in (125, 4875)[len(limits):]:
            if cumulative >= threshold:
                limits.append(value)
    return limits


def estimate(values):
    """Keep unavailability distinct from a zero allocation or a zero delta."""
    if not values or any(x is None for x in values):
        return None
    result = dict(n=len(values), mean=mean(values), median=median(values),
                  min=min(values), max=max(values))
    if len(values) >= 2:
        result["stddev"] = stdev(values)
    if len(values) >= 5:
        result["bootstrap95"] = interval(values)
    return result


def per_fork(row):
    samples = sorted(row["samples_ns"])
    batch = row["batch"]
    count = batch * row["batches"]
    if min(samples) < 0 or len(samples) > row["batches"] or count <= 0 or row["timed_ns"] <= 0:
        raise ValueError("Invalid timing record")
    result = {
        "ns_op": row["timed_ns"] / count,
        "ops_s": 1e9 * count / row["timed_ns"],
        "wall_ns_op": row["wall_ns"] / count,
        "bytes_op": row["caller_bytes"] / count if row["caller_bytes"] >= 0 else None,
        "cpu_ns_op": row["process_cpu_ns"] / count if row["process_cpu_ns"] >= 0 else None,
    }
    for k in ("gc_count", "gc_ms", "heap_bytes", "direct_bytes", "first_ns"):
        result[k] = row[k] if row[k] >= 0 else None
    for label, p, minimum in [("50", .5, 2), ("90", .9, 10), ("95", .95, 20),
                              ("99", .99, 100), ("99_9", .999, 10000)]:
        # Dividing a batch duration does not give a per-operation tail.
        result[f"p{label}_ns_batch"] = percentile(samples, p) if len(samples) >= minimum else None
    return result


def process(rows, forks, balanced=False):
    groups = defaultdict(lambda: defaultdict(dict))
    order = defaultdict(list)
    probes = {}
    for row in rows:
        case, name, fork = row["case"], row["variant"], row["fork"]
        if row["schema"] != 1 or fork in groups[case][name]:
            raise ValueError(f"{case}/{name} duplicate or unknown schema in fork {fork}")
        order[case, fork].append(name)
        key = (row["batch"], row["verify"])
        if probes.setdefault((case, fork), key) != key:
            raise ValueError(f"{case}/{name} first batch differs from its control in fork {fork}")
        groups[case][name][fork] = per_fork(row)
    if not groups:
        raise ValueError("No benchmark results")
    output = []
    for case, variants in groups.items():
        for name, data in variants.items():
            if set(data) != set(range(forks)):
                raise ValueError(f"{case}/{name} missing or unexpected fork")
        baseline = order[case, 0][0]
        if balanced:
            positions = zip(*(order[case, i] for i in range(forks)), strict=True)
            for column in positions:
                counts = Counter(column)
                if any(counts[name] * len(variants) != forks for name in variants):
                    raise ValueError(f"{case} does not balance order across {forks} forks")
        for name, data in variants.items():
            measures = {}
            for metric in data[0]:
                values = [data[i][metric] for i in range(forks)]
                base = [variants[baseline][i][metric] for i in range(forks)]
                measures[metric] = {"value": estimate(values)}
                if name == baseline or None in values or None in base:
                    continue
                measures[metric]["delta"] = estimate([x - y for x, y in zip(values, base)])
                if all(base):
                    measures[metric]["change_pct"] = estimate(
                        [100 * (x / y - 1) for x, y in zip(values, base)])
            batch = probes[case, 0][0]
            if any(probes[case, i][0] != batch for i in range(forks)):
                raise ValueError(f"{case} changed batch size between forks")
            output.append(dict(case=case, variant=name, baseline=baseline, batch=batch,
                               metrics=measures))
    return output


def display(stat, interval=False):
    if stat is None:
        return "—"
    text = f"{stat['median']:.2f}"
    if interval and "bootstrap95" in stat:
        lo, hi = stat["bootstrap95"]
        text += f" [{lo:.2f}, {hi:.2f}]"
    return text


def write(out, forks, mode, balanced=False):
    def read():
        for i in range(forks):
            with (out / f"fork-{i}.jsonl").open() as log:
                for line in log:
                    row = json.loads(line)
                    if row["fork"] != i:
                        raise ValueError("Mismatched JVM fork index")
                    yield row

    summary = process(read(), forks, balanced)
    (out / "summary.json").write_text(json.dumps(summary, indent=2) + "\n")
    with (out / "summary.md").open("w") as md:
        print(f"# Java bridge measurements\n\n{forks} JVM forks in {mode} mode.", file=md)
        print("\nMedians across forks. Brackets give a 95% bootstrap interval across at least "
              "five independent forks. Changes compare paired variants in the same JVM. "
              "Negative latency changes are faster. Tail columns time complete batches. "
              "Allocated bytes cover only the calling platform thread.\n", file=md)
        print("| Case | Variant | Batch | ns/op | Change % | B/op | p50 ns | p95 ns | p99 ns |",
              file=md)
        print("| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |", file=md)
        for result in summary:
            metrics = result["metrics"]
            ns = metrics["ns_op"]
            change = display(ns.get("change_pct"), True)
            values = [display(metrics[x]["value"]) for x in
                      ("bytes_op", "p50_ns_batch", "p95_ns_batch", "p99_ns_batch")]
            print("|", result["case"], "|", result["variant"], "|", result["batch"],
                  "|", display(ns["value"], True), "|", change, "|", " | ".join(values), "|",
                  file=md)
