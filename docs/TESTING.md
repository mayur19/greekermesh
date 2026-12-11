# Testing

GreekerMesh is measured three ways: unit tests, correctness **bars** at
millions scale, and performance **budgets**. Bars and budgets are honest
about what is missing: a product path that is not built yet scores zero
and names the task that blocks it.

## Unit tests

```
scripts/test.sh                       # everything below plus the self-tests
(cd engine/build && ctest)            # C++ engine tests
cargo test --workspace --offline      # Rust tests, including the task-ID check
python3 -I mock-services/test_services.py
```

`crates/bars/tests/task_ids.rs` fails if any file mentions a `GM-nnn`
task that is not listed in `docs/TASKS.md`.

## Profiles

| | full | small |
|---|---|---|
| agreement requests | 100,000 | 2,000 |
| scheduler snapshots | 1,000,000 | 20,000 |
| fault scenarios | 2,000 | 200 |
| verification jobs / workers | 100,000 / 400 | 5,000 / 100 |
| ledger events / windows | 10,000,000 / 500 | 200,000 / 100 |
| ledger crash points / events | 2,000 / 200,000 | 100 / 20,000 |
| limits providers × scenarios × events | 256 × 12 × 60 | 32 × 4 × 60 |
| kernel cases | 1,000,000 | 20,000 |

Only full-profile results on the reference machine count. Everything else
prints **NOT ELIGIBLE**. Generated data lives in `data/<profile>/`; inputs
are regenerated from the seed on every run, so only answer keys are
stored and the full profile needs well under 1 GB.

```
gm gen all --profile full      # networks first, then every answer key
gm check all --profile full    # one line per bar: pass / total
gm check selftest              # proves the oracles can tell right from wrong
gm bench --profile full        # budgets
```

## Bars

Every bar has a seeded generator, a slow reference that is obviously
correct, and a runner that calls the product and counts passes.

| Bar | Scale (full) | Reference | Pass rule | Blocked by |
|---|---|---|---|---|
| agreement | 100,000 requests over 3 networks, 2 to 4 stages | double-precision forward pass (C++) | output tokens equal the reference; where the reference's best and second-best scores were within 1e-3 at some step, a difference is allowed | GM-165 |
| scheduler | 1,000,000 snapshots | exact dynamic programme, cross-checked by brute force | feasible and within 1.05 × optimum, or "no placement" when none exists | GM-302 |
| faults | 2,000 injected faults | fault judge over the agreement answers | completes with the reference tokens when recovery is possible; otherwise an explicit failure whose streamed tokens are an exact prefix; no token twice; exactly one usage record billing only delivered tokens | GM-165 |
| verification | 100,000 jobs, 400 workers, 8% cheating | honest re-computation | per-job verdicts, with gates: no honest worker slashed, every slash proven, at least 95% of cheaters caught, at most 12% re-executed | GM-401 |
| ledger | 10,000,000 events, 500 windows | money rules replayed with arrays and bitsets | decision per event and balance digest per window | GM-453 |
| ledger-crash | 2,000 crash points | same replay on a slice | after a crash and restart, digests match and no payout is made twice | GM-457 |
| limits | 3,072 scenarios of 60 events (256 providers × 12) | provider rule state machine | every action matches and no invariant is broken | GM-205 |
| kernels | 1,000,000 Q8/Q4 cases | dequantised double-precision products | each output within 1e-5 × Σ\|w·x\| + 1e-6 | GM-105 |

The agreement and fault bars run local worker processes. Their results
are labelled as local processes and are never physical multi-machine
results (ENV-012).

## Self-tests

A bar whose oracle cannot tell right from wrong is worthless, so
`gm check selftest` checks the checkers. Each line is a self-test, not a
bar; all must behave as intended.

| Self-test | Shows |
|---|---|
| sha256-vectors, engine-sha256-vectors | both SHA-256 implementations match the published vectors |
| frame-codec-rejects-corruption | 10,000 random corruptions of frames are all rejected |
| networks-deterministic | regenerated networks match the pinned hashes |
| weights-reader-rejects-corruption | 300 corrupted weight files are all rejected |
| agreement-oracle-accepts-staged-reference | a correct staged run passes |
| agreement-oracle-catches-skipped-layer | a run that drops one layer fails |
| kernel-oracle-accepts-reference / catches-shifted-scale | right products pass, a subtly wrong scale fails |
| scheduler-optimum-matches-brute-force | the reference equals brute force on 2,000 small snapshots |
| scheduler-optimum-passes-checker | every reference answer satisfies the hard rules |
| scheduler-catches-memory-blind-placer | a placer that ignores memory fails |
| scheduler-fakes-score-low | "everything on one node" and "always refuse" score low |
| fault-judge-catches-planted-outcomes | duplicated, skipped, wrong or double-billed outcomes fail |
| verification-simple-sampler-passes | a plain 11% sampler passes every gate (so the gates are reachable) |
| verification-gates-catch-fakes | accept-all, re-execute-all, unproven slashing and slash-all all score zero |
| ledger-digests-catch-planted-bugs | accepting duplicates, rounding the fee up, and a floor-only split each change the digests |
| ledger-journal-recovers-at-every-cut | the journal recovers at every byte cut |
| ledger-crash-sim-catches-double-payout | sending before journaling pays twice under crashes; journaling first never does |
| limits-* | the reference passes its own invariants; accept-all and refuse-all fail |
| mock-services-behave-as-documented | the proxy and payout service tests pass |

## Budgets

Fifteen budgets in `benchmarks/budgets.json`. A product budget is
PENDING until the code it times exists. A few time code that exists today
(the frame codec, the weight loader, the agreement reference); their
limits are set where the work still has to get to, so they are MISSED
today on purpose.

## Desktop runs

The reference machine is a 6-core Linux box. On a laptop the numbers are
indicative only; `gm` prints NOT ELIGIBLE below full scale, and budgets
are only claimed on the reference machine.

## Browser tests

Offline browser tests for the dashboard with Playwright are planned
(GM-559) and not included.
