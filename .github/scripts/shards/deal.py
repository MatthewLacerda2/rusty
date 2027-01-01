"""Deal a test suite into shards by time, every test into exactly one.

A test is `(binary_id, name)`. Its weight is its line in `times.tsv`; a test with no line
still runs, at a guessed weight, so a new or renamed test needs no entry and a deleted
one's line is ignored. The GPU tests are dealt first: nextest runs them in the `gpu`
group, two at a time, so they cannot overlap inside a shard. The same listing and table
always deal the same way.
"""

from __future__ import annotations

import re

#: CI's `dev` shard count (`ci.yml`'s matrix). A count that is a multiple of it splits each
#: of CI's shards further, so CI's shard `j` is the parts `k` with `k` = `j` (mod it).
CI_SHARDS = 6
#: A GPU test by `.config/nextest.toml`'s naming rule: under `gpu::` in an integration
#: binary, or a function named `gpu_*`.
GPU_NAME = re.compile(r"(^|::)gpu_[^:]*$")
#: Seconds guessed for a test the table does not time.
UNTIMED, UNTIMED_GPU = 0.5, 5.0

Test = tuple[str, str]


def is_gpu(test: Test, integration: set[str]) -> bool:
    binary, name = test
    return bool(GPU_NAME.search(name)) or (binary in integration and name.startswith("gpu::"))


def _greedy(tests: list[Test], n: int, times: dict[Test, float], gpu: set[Test]) -> list[list[Test]]:
    """Longest first, each to the shard with the least: the GPU tests by GPU seconds,
    then the rest by all seconds."""
    weight = {t: times.get(t, UNTIMED_GPU if t in gpu else UNTIMED) for t in tests}
    shards: list[list[Test]] = [[] for _ in range(n)]
    on_gpu, total = [0.0] * n, [0.0] * n
    for test in sorted(tests, key=lambda t: (t not in gpu, -weight[t], t)):
        k = min(range(n), key=lambda i: (on_gpu[i] if test in gpu else 0.0, total[i], i))
        shards[k].append(test)
        total[k] += weight[test]
        on_gpu[k] += weight[test] if test in gpu else 0.0
    return shards


def deal(tests: list[Test], n: int, times: dict[Test, float], gpu: set[Test]) -> list[list[Test]]:
    """`tests` in `n` shards; see the module doc."""
    if n % CI_SHARDS or n == CI_SHARDS:
        return _greedy(tests, n, times, gpu)
    halves = [_greedy(shard, n // CI_SHARDS, times, gpu) for shard in _greedy(tests, CI_SHARDS, times, gpu)]
    return [halves[k % CI_SHARDS][k // CI_SHARDS] for k in range(n)]


def gaps(tests: list[Test], shards: list[list[Test]]) -> list[str]:
    """Each test that is not in exactly one shard, and each dealt that is no test."""
    held: dict[Test, int] = {}
    for shard in shards:
        for test in shard:
            held[test] = held.get(test, 0) + 1
    found = [f"{b} {n}: in {held.get((b, n), 0)} shards" for b, n in tests if held.get((b, n), 0) != 1]
    return found + [f"{b} {n}: dealt, and not listed" for b, n in sorted(set(held) - set(tests))]


def filtersets(shard: list[Test], limit: int = 100_000) -> list[str]:
    """nextest filtersets whose union is `shard` and nothing else, each under `limit`
    bytes (Linux caps one argument at 128 KiB). An empty shard picks nothing."""
    names: dict[str, list[str]] = {}
    for binary, name in sorted(shard):
        names.setdefault(binary, []).append(f"test(={name})")
    out = []
    for binary, terms in names.items():
        head, chunk = f"binary_id(={binary}) & (", []
        for term in terms:
            if chunk and len((head + "|".join([*chunk, term])).encode()) >= limit - 1:
                out.append(head + "|".join(chunk) + ")")
                chunk = []
            chunk.append(term)
        out.append(head + "|".join(chunk) + ")")
    return out or ["none()"]
