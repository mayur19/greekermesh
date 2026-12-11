# GreekerMesh

A marketplace for sharded CPU inference of quantized transformer
networks. People with idle CPUs offer them within limits they choose;
people who need inference send requests; a coordinator cuts each network
into layer ranges, runs the ranges on several providers in a pipeline,
checks the work, and settles earnings in credits.

**This is an early starter repository.** The foundations are built and
tested: the weight format, a reference forward pass, the binary frame
protocol, the device probe, and a full set of correctness bars and
budgets that measure the product at millions scale. The product itself
(kernels, workers, scheduler, verifier, ledger, provider daemon) is
mostly not written yet. Every missing piece fails loudly with a task ID
from [docs/TASKS.md](docs/TASKS.md).

## Why

Plenty of machines sit idle most of the day with several cores and
16–64 GB of RAM. One of them is too slow for a large network; a chain of
them, each holding a few layers, is not. The hard parts are not the
arithmetic. They are placing shards well, surviving machines that vanish
mid-stream, catching providers who fake their results, never billing or
paying twice, and respecting the limits of people who lend their
computers. GreekerMesh is built around measuring exactly those things.

## Stack

| Part | Language | Notes |
|---|---|---|
| Engine: weights, quantisation, reference forward pass, kernels, workers | C++20 | standard library only, built with CMake |
| Control plane: frames, probe, catalog, registry, scheduler, pipeline, verification, metering, ledger, provider daemon, HTTP server, CLI | Rust | standard library only, no crates.io dependencies |
| Storage | SQLite | the system library through a small hand-written binding; a framed journal when it is missing |
| Network-fault proxy, mock payout service | Python 3 | standard library only |
| Dashboard | TypeScript | compiled with `tsc`, compiled files committed, no outside assets |

Workers are local processes that speak length-prefixed binary frames over
TCP. Everything builds and runs offline.

## Quick start

```
scripts/preflight.sh          # check tools; installs nothing
scripts/build.sh              # engine + workspace, offline
scripts/test.sh               # unit tests, task-ID check, self-tests, small bars
scripts/demo.sh               # what runs today, and what blocks the rest
scripts/start.sh              # dashboard on http://127.0.0.1:7700/
scripts/stop.sh
scripts/benchmark.sh          # full-scale bars and budgets (reference machine)
scripts/reset-demo.sh         # delete generated data
```

## Done vs pending

| Area | Done | Pending |
|---|---|---|
| Weight format | GMW1 writer and fully checked reader, three seeded reference networks with pinned hashes | memory-mapped loading, streaming verification |
| Engine | double-precision reference forward pass with KV cache, staged variant, Q8/Q4 quantisation and reference products | fast kernels (scalar, AVX2, AVX-512, NEON), product forward pass, batching, paged KV cache |
| Frames | Rust codec with golden vectors and full bit-flip rejection | C++ codec, fuzzing, faster activation check |
| Sharded execution | — | worker process, coordinator, pipelining, local cluster launcher |
| Provider daemon | device probe, envelope types, schedule windows | consent, admission, pause/drain/stop, benchmarks, OS limits |
| Registry and catalog | Rust GMW1 reader for the catalog | identity, signatures, heartbeats, qualification, reputation |
| Scheduler | hard rules and objective | the placer itself |
| Fault recovery | network-fault proxy | detection, retry, resume mid-stream, fencing |
| Verification | — | spot re-execution, redundancy, nonces, slashing with evidence |
| Metering and ledger | money rules (charges, fee, largest-remainder split) | durable double-entry ledger, settlement, crash-safe payouts |
| API and dashboard | loopback server with Host check, health/device/networks, dashboard shell | chat-completions-style streaming endpoint, keys, usage, operator API, most pages |
| Bars and budgets | 8 generators, 8 slow references, runners, 23 self-tests, bench harness | wiring measurements to product budgets |

**Tasks:** 189 in total, 26 done, 163 pending (7 S, 104 M, 42 L, 10 XL).

## Current scores

Full profile, measured on a development Mac (see the note below). Every
bar fails today because the product code it exercises is not written.

| Bar | Score | Blocked by |
|---|---|---|
| agreement | 0 / 100,000 | GM-165 |
| scheduler | 0 / 1,000,000 | GM-302 |
| faults | 0 / 2,000 | GM-165 |
| verification | 0 / 100,000 | GM-401 |
| ledger | 0 / 10,000,000 | GM-453 |
| ledger-crash | 0 / 2,000 | GM-457 |
| limits | 0 / 3,072 | GM-205 |
| kernels | 0 / 1,000,000 | GM-105 |

Self-tests: **23 / 23** behaving as intended (the oracles accept correct
answers and reject planted bugs and lazy fakes).

Budgets: **0 / 15 met**. Twelve are PENDING on product code. Three time
code that exists and are MISSED on purpose, with limits set where the
work has to get to:

| Budget | Limit | Now |
|---|---|---|
| B13 frame codec round trip | ≥ 1.5 GB/s | about 0.11 GB/s |
| B14 load and verify the large network | ≤ 0.015 s | about 0.06 s |
| B15 agreement reference speed | ≥ 1,500 requests/s | 740–940 requests/s |

## A note on desktop numbers

The reference machine is Linux, 6 cores, 32 GB, no GPU. The numbers
above were taken on a 10-core Mac laptop, so they are indicative only and
none of them is claimed. Results from local worker processes on one
machine are labelled as such and are never presented as physical
multi-machine results. Runs below full scale print NOT ELIGIBLE.

## Layout

```
engine/            C++ engine, the agreement and kernel bars, gm-engine tool
crates/            Rust workspace (one crate per module; bars and bench too)
mock-services/     network-fault proxy and mock payout service
dashboard/         TypeScript source and the compiled static files
benchmarks/        budgets.json
fixtures/          pinned network hashes, golden frames
docs/              SPEC, TESTING, THREATS, TASKS, THIRD_PARTY
scripts/           preflight, build, start, stop, demo, test, benchmark, reset-demo
```

## Documents

- [docs/SPEC.md](docs/SPEC.md): what GreekerMesh is and how each part must behave
- [docs/TESTING.md](docs/TESTING.md): bars, self-tests and budgets
- [docs/THREATS.md](docs/THREATS.md): threats and defences, including what is not defended
- [docs/TASKS.md](docs/TASKS.md): every task, done and pending

## About this project

GreekerMesh is an independent side project, built on personal time and
personal equipment. It was not made for or on behalf of any employer,
client or team. It does not use any employer's code, data or confidential
information. Every dataset in it, including every set of network
weights, is generated by the seeded generators in this repository. Names
of other products appear only to describe what it runs on or builds
with; see [docs/THIRD_PARTY.md](docs/THIRD_PARTY.md).

## Licence

MIT. See `LICENSE`.
