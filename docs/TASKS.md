# Tasks

Every `NotImplemented` error in the code names one of these IDs, and a test (`crates/bars/tests/task_ids.rs`) fails if the code mentions an ID that is not listed here.

Sizes are relative: S is a small, contained change; M touches one module; L spans a module and its tests; XL is a subsystem in its own right.

**189 tasks: 26 done, 163 pending.** Pending by size: S 7, M 104, L 42, XL 10.


## M0 Foundation

Shared pieces every part stands on. Most of the finished work is here.

| ID | Size | Status | Task | Notes |
|---|---|---|---|---|
| GM-001 | S | done | Cargo workspace with one crate per module, standard library only, no crates.io dependencies |  |
| GM-002 | M | done | JSON reader and writer with depth limit, duplicate-key and lone-surrogate rejection | `crates/common/src/json.rs` |
| GM-003 | M | done | SHA-256 in Rust and in C++, both checked against the published vectors including one million `a` |  |
| GM-004 | S | done | Seeded generator, identical streams in Rust and C++ (asserted in both test suites) |  |
| GM-005 | S | done | Shared error type; `NotImplemented` always names a task in this file (Rust and C++) |  |
| GM-006 | M | done | Binary frame codec in Rust: header, kinds, flags, checksum, tensor payloads, limits, streaming decoder, golden vectors | `crates/frame`, `fixtures/frames/golden.txt` |
| GM-007 | M | done | Framed append-only journal with torn-tail recovery | Self-test cuts it at every byte |
| GM-008 | M | done | Hand-written binding to the system SQLite library (open, exec, scalar queries) |  |
| GM-009 | M | done | `gm` and `gm-engine` command lines: gen, check, bench, serve, probe, networks, ref, info |  |
| GM-010 | M | done | Scripts: preflight, build, start, stop, demo, test, benchmark, reset-demo | `demo.sh` lists the scenarios and which task blocks each |
| GM-011 | L | pending | C++ side of the frame codec, byte-identical with the Rust golden vectors | Workers are C++; they must speak the same frames |
| GM-012 | M | pending | Frame fuzzing harness for both codecs with a stored corpus and crash minimiser |  |
| GM-013 | M | pending | Structured logs with request, session and node IDs carried across processes |  |
| GM-014 | M | pending | Config files for coordinator, worker and provider daemon with validation and clear errors |  |
| GM-015 | M | pending | Prepared statements with bound parameters in the SQLite binding | Nothing may build SQL from strings |
| GM-016 | M | pending | Reproducible-build check: two clean builds give byte-identical binaries |  |
| GM-017 | M | pending | Injectable clock so schedules, leases and timeouts can be tested without sleeping |  |
| GM-018 | L | pending | Fast integrity hash for activation frames negotiated in Hello; SHA-256 stays for control frames | Needed for budget B13; bump the protocol version |
| GM-019 | M | pending | Zero-copy frame decode and vectored writes on the worker path | Budget B13 |

## M1 Engine

The C++ inference engine: weight format, kernels, the forward pass, KV cache.

| ID | Size | Status | Task | Notes |
|---|---|---|---|---|
| GM-101 | M | done | GMW1 weight format: writer and fully checked reader (bounds, overlaps, per-tensor and trailer hashes) | `engine/include/gm/weights.h` |
| GM-102 | M | done | Seeded synthetic weights for three reference networks, hashes pinned in `fixtures/networks.txt` |  |
| GM-103 | L | done | Double-precision reference forward pass with greedy decoding and margins, plus a staged variant | The answer key for the agreement bar |
| GM-104 | M | done | Q8 and Q4 block quantisation and the slow reference matrix-vector product |  |
| GM-105 | L | pending | Scalar quantised matrix-vector kernels (Q8, Q4) within the kernel bar's tolerance | Unblocks the kernel bar |
| GM-106 | L | pending | AVX2 and FMA kernels for Q8 and Q4 | Budgets B04, B05 |
| GM-107 | L | pending | AVX-512 kernels |  |
| GM-108 | L | pending | NEON and dot-product kernels for ARM providers |  |
| GM-109 | M | pending | Kernel dispatch chosen from the probe's flags, overridable for tests |  |
| GM-110 | L | pending | Quantised matrix-matrix kernel for processing input sequences in one pass |  |
| GM-111 | XL | pending | Product forward pass on one node: f32 and quantised weights, KV cache, thread limit | Budget B01 |
| GM-112 | M | pending | Thread pool honouring the provider's thread limit, with stable work splitting |  |
| GM-113 | L | pending | Paged KV cache with per-session memory accounting |  |
| GM-114 | M | pending | KV cache eviction under the memory limit, failing sessions explicitly instead of thrashing |  |
| GM-115 | M | pending | Memory-mapped, read-only weight loading | Budget B14 |
| GM-116 | M | pending | Single-pass streaming verification while loading; abort on the first bad hash | Budget B14 |
| GM-117 | M | pending | Quantised variants of the reference networks written by `gm gen networks` and loaded by the product |  |
| GM-118 | M | pending | Seeded sampling (temperature, top-k) that gives the same tokens however the network is split |  |
| GM-119 | S | pending | Stop sequences and output limits |  |
| GM-120 | L | pending | Batching decode steps of concurrent sessions on one worker | Budget B03 |
| GM-121 | M | pending | Reversible byte-level tokenizer with a generated vocabulary for the text API |  |
| GM-122 | M | pending | Engine benchmarks: matrix multiply, quantised matrix-vector, prompt-free decode, load time, as JSON | Feeds GM-211 |
| GM-123 | M | pending | Effective memory bandwidth probe in the engine |  |
| GM-124 | S | pending | Engine version embedded in binaries and reported with every benchmark |  |
| GM-125 | L | pending | f16 activations on the wire with an adjusted tolerance and its own reference |  |
| GM-126 | M | pending | Reduction order fixed per kernel class so results are bit-identical across thread counts | Needed for honest verification (GM-411) |
| GM-127 | M | pending | Clean failure when weights are corrupted or truncated while a session runs |  |

## M2 Sharded execution

Workers holding layer ranges, chained over localhost TCP.

| ID | Size | Status | Task | Notes |
|---|---|---|---|---|
| GM-151 | L | pending | Layer-range execution on a worker: no embedding or output unless it is the first or last stage |  |
| GM-152 | XL | pending | `gm-worker` process: loads its shard, serves frames over TCP, reports health |  |
| GM-153 | M | pending | Activation transfer format over frames with sequence checks |  |
| GM-154 | XL | pending | Pipeline coordinator: session setup, stage chain, decode loop, teardown | Budget B02 |
| GM-155 | L | pending | Coordinator-mediated activation forwarding (the development-mode path) |  |
| GM-156 | L | pending | Direct worker-to-worker forwarding with per-session tokens |  |
| GM-157 | L | pending | Pipelined micro-batches so stages overlap across sessions | Budget B03 |
| GM-158 | M | pending | Per-stage KV cache ownership and session teardown on every exit path |  |
| GM-159 | M | pending | Shard transfer from the content-addressed store with hash checks |  |
| GM-160 | M | pending | Local content-addressed artifact store with reference counts; providers can delete cached networks (PRV-007) |  |
| GM-161 | L | pending | Agreement bar passes: 100,000 requests match the reference across 2 to 4 stages |  |
| GM-162 | M | pending | Stream tokens to the consumer as they are produced |  |
| GM-163 | M | pending | Backpressure between stages with bounded queues |  |
| GM-164 | M | pending | Stage warm-up and cold-start measurement | Budget B02 |
| GM-165 | L | pending | Local cluster launcher: N workers, spares, proxy and coordinator on localhost (`gm cluster up`) | Unblocks the agreement and fault bars |
| GM-166 | S | pending | Every multi-process result labelled as local processes, not physical machines (ENV-012) |  |
| GM-167 | L | pending | Physical multi-machine run on a LAN with a written procedure |  |
| GM-168 | M | pending | Move sessions off a provider that pauses or drains (PRV-004) |  |

## M3 Provider daemon

What runs on a volunteer's machine: discovery, consent, limits, benchmarks.

| ID | Size | Status | Task | Notes |
|---|---|---|---|---|
| GM-201 | M | done | Device probe: OS, architecture, CPU model, cores, feature flags, memory, disk, kernel class | `crates/probe` |
| GM-202 | M | pending | Probe memory bandwidth and sample CPU utilisation |  |
| GM-203 | M | pending | Measure latency and throughput to the coordinator |  |
| GM-204 | XL | pending | Provider daemon process with an explicit consent record (PRV-001) | Budget B11 |
| GM-205 | L | pending | Admission control within the envelope: threads, memory, disk, jobs, schedule, idle-only, price (PRV-002) | Unblocks the limits bar |
| GM-206 | M | pending | Schedule windows and idle detection on Linux |  |
| GM-207 | M | pending | Pause, drain and emergency stop wired to running work (PRV-003 to PRV-005) |  |
| GM-208 | M | pending | Prove no work continues after participation is disabled, by scanning child processes (PRV-006) |  |
| GM-209 | S | pending | Minimum compensation filter on offers |  |
| GM-210 | M | pending | Background priority, plus thermal and battery limits where the OS exposes them |  |
| GM-211 | L | pending | Reproducible benchmark suite run by the daemon, timestamped and tied to engine and network versions |  |
| GM-212 | M | pending | Sustained-load benchmark that detects throttling |  |
| GM-213 | M | pending | Provider status page and CLI: assigned networks, use, earnings |  |
| GM-214 | M | pending | Uninstall removes caches, keys and config and leaves nothing running |  |
| GM-215 | M | pending | Daemon accepts only typed frames; a test sends every undefined kind and expects a disconnect (PRV-008) |  |
| GM-216 | M | pending | Resource limits with setrlimit on Linux, and the gaps documented (PRV-009) |  |
| GM-217 | L | pending | Limits bar passes: every scenario matches the reference with no invariant broken |  |
| GM-218 | S | pending | Consent and terms text stored with a version and shown before first use |  |
| GM-219 | M | pending | Earnings estimate shown to providers from measured speed and current prices |  |

## M4 Registry and catalog

Node identity, registration, measured capability, the network catalog.

| ID | Size | Status | Task | Notes |
|---|---|---|---|---|
| GM-251 | XL | pending | Persistent node key pair and public-key signatures, written in-repo with published test vectors |  |
| GM-252 | M | pending | Registration handshake: challenge, signed response, device record |  |
| GM-253 | M | pending | Hardware inventory records and their history |  |
| GM-254 | M | pending | Heartbeats and liveness leases |  |
| GM-255 | M | pending | Capability records from measured benchmarks only, never from self-report |  |
| GM-256 | M | pending | Provider qualification rules set by the operator |  |
| GM-257 | L | pending | Public-key signatures on catalog manifests and provider software releases |  |
| GM-258 | M | pending | Catalog registration: network hash, licence, per-layer memory, pricing class |  |
| GM-259 | M | done | Rust reader for GMW1 headers and hashes, used to describe local networks and per-layer memory | `crates/catalog` |
| GM-260 | M | pending | Reputation score fed by verification outcomes |  |
| GM-261 | L | pending | Registry persistence in SQLite | Budget B12 |
| GM-262 | M | pending | Suspend and ban with recorded reasons and an appeal record |  |

## M5 Scheduler

Turning a request and a fleet snapshot into a placement.

| ID | Size | Status | Task | Notes |
|---|---|---|---|---|
| GM-301 | M | done | Placement rules: eligibility, memory per stage, coverage, objective | `crates/scheduler/src/rules.rs` |
| GM-302 | XL | pending | Product placer that finds feasible, near-optimal placements fast | Unblocks the scheduler bar; budget B06 |
| GM-303 | L | pending | Cost function from measured per-layer speed, link latency and activation size |  |
| GM-304 | M | pending | Service tiers trading latency against price |  |
| GM-305 | M | pending | Choose between one node and a pipeline per request |  |
| GM-306 | L | pending | Re-place only the failed stage after a node loss |  |
| GM-307 | M | pending | Cluster lifecycle: warming, active, draining, retired |  |
| GM-308 | M | pending | Placement leases and expiry |  |
| GM-309 | L | pending | Placement p99 under 2 ms over a million snapshots | Budget B06 |
| GM-310 | M | pending | Request admission and fair queueing across consumers |  |
| GM-311 | M | pending | Consumer spending limits checked before scheduling |  |
| GM-312 | M | pending | Operator price bounds and per-network price discovery |  |
| GM-313 | L | pending | Scheduler bar passes |  |
| GM-314 | M | pending | Replica placement for verification on unrelated providers |  |
| GM-315 | M | pending | Trace replay tool for scheduler experiments |  |

## M6 Fault recovery

Detecting failures and finishing requests without duplicate or missing tokens.

| ID | Size | Status | Task | Notes |
|---|---|---|---|---|
| GM-351 | M | done | Network-fault proxy and mock payout service, with tests | `mock-services/` |
| GM-352 | L | pending | Failure detection: heartbeats and stage timeouts | Partitions shorter than 2 s must be ridden out |
| GM-353 | L | pending | Retry on a new placement before the first token is streamed |  |
| GM-354 | XL | pending | Resume after streaming began: rebuild state on the new stage from input plus emitted tokens, continue without repeats | Budget B09 |
| GM-355 | M | pending | Explicit failure results with reasons when recovery is impossible |  |
| GM-356 | M | pending | One usage record per request across retries and resumes |  |
| GM-357 | M | pending | Fence a stage whose lease expired during a partition |  |
| GM-358 | M | pending | Detect slow nodes and hedge a stage |  |
| GM-359 | L | pending | Fault bar passes: 2,000 injected faults |  |
| GM-360 | M | pending | Recovery time instrumentation | Budget B09 |
| GM-361 | M | pending | Long chaos soak script driving the proxy |  |

## M7 Verification and fraud

Checking work from providers that may cheat.

| ID | Size | Status | Task | Notes |
|---|---|---|---|---|
| GM-401 | XL | pending | Spot re-execution verifier within a compute budget | Unblocks the verification bar; budget B10 |
| GM-402 | L | pending | Redundant execution on a second provider for a sampled fraction |  |
| GM-403 | M | pending | Per-stage activation digests for cheap comparison |  |
| GM-404 | M | pending | Results bound to a per-job nonce so replays never match |  |
| GM-405 | M | pending | Skipped-layer detection from stage digests |  |
| GM-406 | L | pending | Slashing with stored evidence; never without a re-executed proof |  |
| GM-407 | M | pending | Audit rate adapted to reputation and history |  |
| GM-408 | M | pending | Fraud case records and an operator investigation view |  |
| GM-409 | M | pending | Disputes resolved by deterministic re-execution |  |
| GM-410 | L | pending | Verification bar passes with every gate |  |
| GM-411 | M | pending | Deterministic kernels per dispatch class so honest results are bit-identical | Depends on GM-126 |
| GM-412 | M | pending | Collusion resistance: verifying replicas never share an operator or subnet |  |

## M8 Metering and ledger

Usage, billing and earnings in simulated credits (ENV-010).

| ID | Size | Status | Task | Notes |
|---|---|---|---|---|
| GM-451 | M | done | Ledger event and decision types, and the money rules as code: charges, fee, largest-remainder split, refunds, settlement | `crates/ledger` |
| GM-452 | L | pending | Usage metering at the coordinator, idempotent by request ID |  |
| GM-453 | XL | pending | Durable double-entry ledger in integer micro-credits | Unblocks the ledger bar; budget B07 |
| GM-454 | M | pending | Duplicate and replay rejection by event and request ID |  |
| GM-455 | M | pending | Consumer spending limits and holds |  |
| GM-456 | L | pending | Settlement windows: provider earnings, platform fee, carried-over remainders | Budget B08 |
| GM-457 | XL | pending | Crash-safe settlement: journal intent before paying, idempotency keys, recovery | Unblocks the ledger-crash bar |
| GM-458 | M | pending | Mock payout integration that reconciles dropped replies instead of retrying blindly |  |
| GM-459 | M | pending | Refunds for failed requests |  |
| GM-460 | M | pending | Billing history and statements |  |
| GM-461 | L | pending | Ledger ingest at 500,000 events per second | Budget B07 |
| GM-462 | L | pending | Ledger and ledger-crash bars pass |  |
| GM-463 | S | pending | Real withdrawals stay disabled in development mode, with a test |  |
| GM-464 | M | pending | Ledger export and reconciliation report |  |
| GM-465 | M | pending | Separate prices for input and output tokens per network class |  |

## M9 API and control plane

The consumer API, operator API and storage.

| ID | Size | Status | Task | Notes |
|---|---|---|---|---|
| GM-501 | M | done | HTTP server bound to loopback with a Host check; health, device and local network routes | `crates/server` |
| GM-502 | M | pending | Accounts and API keys, stored hashed |  |
| GM-503 | L | pending | Common chat-completions-style endpoint with streamed responses |  |
| GM-504 | M | pending | Asynchronous batch jobs |  |
| GM-505 | M | pending | Network list with measured performance and prices |  |
| GM-506 | M | pending | Usage endpoints |  |
| GM-507 | M | pending | Operator endpoints: qualification, pricing, settlement, incidents |  |
| GM-508 | M | pending | Rate limits per key |  |
| GM-509 | L | pending | SQLite schema and migrations for the control plane |  |
| GM-510 | M | pending | Journal-backed store when SQLite is missing |  |
| GM-511 | L | pending | Authenticated, encrypted transport between machines for production |  |
| GM-512 | M | pending | Privacy disclosure endpoint and text: providers can see the activations they process |  |
| GM-513 | M | pending | Graceful coordinator shutdown that drains sessions |  |
| GM-514 | M | pending | API reference document |  |
| GM-515 | M | pending | Operator sign-in with a separate scope, and CSRF protection on dashboard writes |  |
| GM-516 | M | pending | Operator action log |  |

## M10 Dashboard

The offline browser dashboard.

| ID | Size | Status | Task | Notes |
|---|---|---|---|---|
| GM-551 | S | done | Dashboard shell with device and local network pages, compiled from TypeScript, no outside assets | `dashboard/` |
| GM-552 | M | pending | Provider page |  |
| GM-553 | M | pending | Consumer page: keys, usage, spending limit |  |
| GM-554 | M | pending | Network health page |  |
| GM-555 | M | pending | Live cluster view: stages and placements |  |
| GM-556 | M | pending | Fraud and incident page |  |
| GM-557 | M | pending | Settlement page |  |
| GM-558 | M | pending | Live event stream to the dashboard |  |
| GM-559 | L | pending | Offline browser tests with Playwright |  |
| GM-560 | M | pending | Keyboard navigation and contrast checks |  |
| GM-561 | M | pending | Empty, loading and error states on every page |  |

## M11 Bars, benchmarks and docs

The measuring tools themselves and what is left to wire.

| ID | Size | Status | Task | Notes |
|---|---|---|---|---|
| GM-601 | L | done | Seeded generators for all eight bars |  |
| GM-602 | L | done | Slow reference oracles: exact placement search, fault judge, honest re-computation, ledger replay, provider state machine, float forward pass, dequantised products |  |
| GM-603 | M | done | Pass/total runners, result files, NOT ELIGIBLE below full scale |  |
| GM-604 | M | done | Self-tests: planted bugs are caught, correct references pass, allow-all and refuse-all fakes score low |  |
| GM-605 | M | done | Bench harness and `benchmarks/budgets.json` |  |
| GM-606 | M | pending | Wire a measurement to every product budget |  |
| GM-607 | M | pending | Resident-memory sampling for daemon and coordinator budgets | Budget B11 |
| GM-608 | M | pending | Result history and regression report |  |
| GM-609 | M | pending | Reference-machine run script that records the machine in the results |  |
| GM-610 | M | pending | Faster agreement reference generation | Budget B15 |
| GM-611 | L | pending | Runnable demo scenarios behind `scripts/demo.sh` |  |
| GM-612 | L | pending | End-to-end test: three providers register, a request is placed, run, billed and settled |  |
| GM-613 | M | pending | Operator guide |  |
| GM-614 | S | pending | Licence field validation for catalog entries |  |
