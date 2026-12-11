# GreekerMesh specification

GreekerMesh is a marketplace for sharded CPU inference of quantized
transformer networks. People with spare CPU capacity (providers) offer it
within limits they set; people who need inference (consumers) send
requests; a coordinator splits each network into layer ranges, places the
ranges on qualified providers, streams activations between them, checks
that the work was done honestly, meters it, and settles earnings in
credits.

Sections 1 to 9 restate the original product brief in our own words.
The brief stopped at the node registry; sections 10 to 16 extend it.
Code refers to this document by section number.

Status words used below: **done** means the code exists and is tested;
**pending** means a task in `docs/TASKS.md` owns it.

## 1. Goals

1. Run inference for networks too large or too slow for one ordinary
   machine by chaining several machines, each holding some layers.
2. Let providers contribute safely: their limits are enforced, their
   consent is explicit, and they can stop at any time.
3. Give consumers one common chat-completions-style streaming HTTP API,
   predictable prices and honest bills.
4. Never pay for work that was not done, and never pay twice.
5. Make every claim measurable: eight correctness bars and fifteen
   budgets, each with a seeded generator and a slow reference
   (see `docs/TESTING.md`).

## 2. Non-goals

- GPU support. The engine is CPU only.
- Training or fine-tuning.
- Hiding request contents from providers. A provider necessarily sees the
  activations it processes; see section 15 and `docs/THREATS.md`.
- Real money in development mode (ENV-010).

## 3. Roles

| Role | Does |
|---|---|
| Provider | runs the provider daemon, sets an envelope of limits, earns credits |
| Consumer | holds API keys, sends requests, pays in credits |
| Operator | qualifies providers, sets price bounds, closes settlement windows, handles fraud |
| Coordinator | the control plane: registry, scheduler, sessions, metering, ledger |
| Worker | a process on a provider machine executing one layer range |

## 4. Environment

| ID | Rule |
|---|---|
| ENV-001 | Reference machine: Linux, x86-64, 6 cores, 32 GB RAM, no GPU, no containers. |
| ENV-002 | Everything builds and runs offline. No package downloads at build or run time. |
| ENV-003 | The engine is C++20 using only the standard library; the control plane is Rust using only the standard library. |
| ENV-004 | Control-plane state lives in the system SQLite library, reached through a small hand-written binding; a framed journal replaces it where the library is missing. |
| ENV-005 | Tooling scripts and test doubles use the Python 3 standard library only. |
| ENV-006 | The dashboard is plain TypeScript compiled with `tsc`; the compiled files are committed so no compiler is needed to run it. |
| ENV-007 | All listening sockets bind to loopback unless an operator configures otherwise. |
| ENV-008 | All test data is generated from fixed seeds; nothing is downloaded. |
| ENV-009 | Generated data goes in `data/` (ignored by git) and stays under 3 GB at full scale. |
| ENV-010 | Development mode uses simulated credits only. Withdrawals and real payment rails are disabled and a test proves it (GM-463). |
| ENV-011 | Results count only on the full profile on the reference machine; anything smaller is NOT ELIGIBLE. |
| ENV-012 | Multi-worker results come from separate local processes talking over loopback TCP. They are labelled as such and never presented as physical multi-machine results. |

## 5. Architecture

```
consumer ──HTTP/SSE──► coordinator (Rust) ──frames/TCP──► worker 1 (C++) ─► worker 2 ─► worker 3
                         │  registry, scheduler, sessions,        ▲  layer ranges, KV cache
                         │  verification, metering, ledger        │
                         ▼                                        │
                       SQLite / journal                  provider daemon (Rust): consent, envelope,
                                                         benchmarks, admission, pause/drain/stop
```

| Part | Where | Status |
|---|---|---|
| Weight format, generator, float reference | `engine/src/weights.cpp`, `reference.cpp` | done |
| Quantisation and reference products | `engine/src/quant.cpp` | done |
| Fast kernels | `engine/src/kernels.cpp` | pending GM-105 to GM-110 |
| Worker, local cluster | `engine/src/cluster.cpp` | pending GM-151, GM-152, GM-165 |
| Frame codec (Rust) | `crates/frame` | done |
| Device probe | `crates/probe` | done, bandwidth pending GM-202 |
| Catalog reader | `crates/catalog` | done reader; registration pending |
| Registry | `crates/registry` | pending |
| Scheduler | `crates/scheduler` | rules done; placer pending GM-302 |
| Pipeline coordinator | `crates/pipeline` | pending GM-154 |
| Verification | `crates/verify` | pending GM-401 |
| Metering, ledger | `crates/metering`, `crates/ledger` | money rules done; ledger pending GM-453 |
| Provider daemon | `crates/provider` | envelope types done; daemon pending GM-204 |
| HTTP server, dashboard | `crates/server`, `dashboard/` | shell done; product routes pending |
| Fault proxy, mock payouts | `mock-services/` | done |

## 6. Weight format (GMW1)

All integers little-endian. Files are written to a temporary name and
renamed, so a reader never sees a half-written file.

**Header** (64 bytes)

| Offset | Size | Field |
|---|---|---|
| 0 | 8 | magic `GMW1` followed by four zero bytes |
| 8 | 4 | version, 1 |
| 12 | 4 | flags, 0 |
| 16 | 4 | vocabulary size |
| 20 | 4 | width (d_model) |
| 24 | 4 | layers |
| 28 | 4 | attention heads (must divide the width) |
| 32 | 4 | feed-forward width |
| 36 | 4 | maximum sequence length |
| 40 | 4 | tensor count |
| 44 | 8 | generator seed (0 if not generated) |
| 52 | 12 | zero |

**Directory**: one 96-byte entry per tensor, straight after the header:
name (32 bytes, zero padded, ASCII), dtype at +32 (0 = f32, 1 = Q8,
2 = Q4), rows at +36, columns at +40, data offset (u64) at +48, data
length (u64) at +56, SHA-256 of the data at +64.

**Data**: each tensor starts on a 64-byte boundary. Tensors may not
overlap and may not extend past the trailer.

**Trailer**: SHA-256 of every byte before it (32 bytes).

**Quantisation**: rows are split into blocks of 32 values. A Q8 block is
an f32 scale followed by 32 signed bytes (36 bytes); a Q4 block is an f32
scale followed by 16 bytes holding 32 four-bit values, low nibble first,
stored as value + 8 (20 bytes). The scale is max|x| / 127 (Q8) or
max|x| / 7 (Q4); values round half away from zero. Column counts must be
multiples of 32 for quantised tensors.

**Tensors**: `tok_emb`, `pos_emb`; for each layer `l{i}.attn_norm`,
`l{i}.wq`, `l{i}.wk`, `l{i}.wv`, `l{i}.wo`, `l{i}.ffn_norm`,
`l{i}.w_gate`, `l{i}.w_up`, `l{i}.w_down`; then `out_norm`, `out_proj`.

**Reader rules** (done, GM-101): reject a wrong magic or version, sizes of
zero, heads that do not divide the width, unknown dtypes, names that are
not NUL-terminated ASCII, duplicate names, misaligned, overlapping or
out-of-range tensors, wrong lengths for the declared shape, any tensor
hash mismatch, and a trailer mismatch. The self-test corrupts 300 files
at random and every one must be rejected.

**Reference networks** (done, GM-102): three networks generated from
fixed seeds, sized so the full bars run on the reference machine in
minutes. Their file hashes are pinned in `fixtures/networks.txt`.

| Name | Vocabulary | Width | Layers | Heads | Feed-forward | Max sequence |
|---|---|---|---|---|---|---|
| n0 | 256 | 64 | 2 | 4 | 192 | 64 |
| n1 | 512 | 96 | 4 | 4 | 288 | 96 |
| n2 | 1024 | 128 | 6 | 8 | 384 | 128 |

**Forward pass**: token plus position embedding; per layer, RMS
normalisation (epsilon 1e-5), causal multi-head attention with a KV
cache, residual add, RMS normalisation, gated feed-forward with a
sigmoid-weighted linear gate, residual add; final normalisation and
output projection. Decoding is greedy; ties go to the lowest token ID.
The float reference accumulates in double precision. When a request is
split into stages, the hidden state is rounded to f32 between stages,
exactly as it would be on the wire.

## 7. Data plane

A session is one request on one placement. The coordinator opens a
connection to each worker, sends `LoadShard` with the network hash and
layer range, waits for `ShardReady`, then drives the decode loop:

1. The first stage receives request tokens (`Tokens`) and produces the
   hidden state for each position.
2. Each stage receives an `Activation` frame, runs its layers, appends to
   its own KV cache and forwards the result.
3. The last stage produces the next token, which goes back to the
   coordinator, is streamed to the consumer, and is fed to the first
   stage for the next step.

In development mode activations go through the coordinator (GM-155); the
direct worker-to-worker path (GM-156) uses short-lived per-session tokens.
Stages own their KV caches and release them on every exit path (GM-158).
Queues between stages are bounded; a full queue slows the producer instead
of growing without limit (GM-163).

## 8. Frames

Every message between coordinator, workers and provider daemon is a frame
(done in Rust, GM-006; the C++ side is GM-011).

**Header** (24 bytes)

| Offset | Size | Field |
|---|---|---|
| 0 | 2 | magic `GM` |
| 2 | 1 | protocol version, 1 |
| 3 | 1 | kind |
| 4 | 1 | flags; bit 0 = last frame of the stream, other bits must be zero |
| 5 | 1 | zero |
| 6 | 2 | zero |
| 8 | 4 | stream ID |
| 12 | 4 | sequence number within the stream |
| 16 | 4 | payload length |
| 20 | 4 | check: first 4 bytes of SHA-256 over header bytes 0..20 followed by the payload |

**Kinds**: 1 Hello, 2 HelloAck, 3 LoadShard, 4 ShardReady, 5 Activation,
6 Tokens, 7 Heartbeat, 8 Cancel, 9 Error, 10 Drain, 11 Stop, 12 Usage.
Any other kind is an error.

**Tensor payload** (Activation and Tokens): dtype (1 byte: 0 = f32,
2 = u32 token IDs), number of dimensions (1 byte, 1 to 4), two zero bytes,
each dimension as u32, then the elements. The element count must match the
dimensions exactly.

**Limits and errors**: payloads above the negotiated maximum (16 MiB by
default) are rejected before any allocation. After any error the decoder
stays failed: there is no attempt to find the next frame boundary, and the
connection is closed. The golden vectors in `fixtures/frames/golden.txt`
pin the encoding; a test flips every bit of an encoded frame and every
flip must be rejected.

A cheaper integrity check for activation frames, negotiated in Hello, is
GM-018.

## 9. Provider daemon

The daemon runs on a provider's machine. It probes the device, runs
benchmarks, registers with the coordinator, accepts work within the
provider's envelope and enforces the provider's controls.

### 9.1 Envelope

| Field | Meaning |
|---|---|
| threads | worker threads in total |
| ram_mb | memory across all assigned shards and KV caches |
| disk_mb | cached weights |
| max_jobs | concurrent sessions |
| windows | allowed [start, end) ranges in minutes of the week |
| idle_only | accept work only while the machine is otherwise idle |
| min_price | refuse offers paying less than this |

### 9.2 Provider rules

| ID | Rule |
|---|---|
| PRV-001 | Nothing runs until the provider has accepted the current terms; the acceptance is stored with its version. |
| PRV-002 | Every offer is admitted or refused against the envelope; the refusal reason is recorded. |
| PRV-003 | Pause: accept no new work; running work finishes. |
| PRV-004 | Drain: accept no new work; sessions expected to need more than 30 minutes are moved or ended, the rest finish. |
| PRV-005 | Emergency stop: all work ends at once. |
| PRV-006 | After participation is disabled no work runs, and this is checked by inspecting processes, not by trusting a flag. |
| PRV-007 | Providers can see and delete cached networks. |
| PRV-008 | The daemon accepts only the typed frames of section 8; it never executes code or commands sent to it. |
| PRV-009 | Limits are enforced with operating-system resource limits where they exist, and the gaps are documented. |

The limits bar (section 16) drives a reference state machine for these
rules with generated events and checks the product decision by decision.

### 9.3 Device probe

Done (GM-201): operating system, architecture, CPU name, physical and
logical cores, instruction-set flags normalised across platforms, total
and available memory, free disk, and a kernel class (`avx512`,
`avx2-fma`, `neon-dot`, `neon`, `scalar`) used to choose kernels. Memory
bandwidth, CPU utilisation (GM-202) and network measurements (GM-203) are
pending. Self-reported numbers are shown but never used to qualify a
provider; only measured benchmarks are (GM-255).

## 10. Node registry and catalog

### 10.1 Identity

Each node holds a persistent key pair created on first start and stored
with owner-only permissions. Registration is a challenge-response: the
coordinator sends a random challenge, the node signs it together with its
device record, and the coordinator stores the public key as the node's
identity. Public-key manifest and node signatures are pending (GM-251);
they will be written in this repository and checked against published
test vectors.

### 10.2 Liveness

Nodes send `Heartbeat` frames; a node that misses its lease is marked
unavailable and its placements are re-planned (GM-254, GM-352).

### 10.3 Qualification and capability

A node becomes schedulable only after it passes the operator's
qualification rules (GM-256) using measured benchmarks: tokens per second
per layer of each network class, memory bandwidth, link latency to the
coordinator. Benchmarks are timestamped and tied to engine and network
versions (GM-211). Reputation rises with verified work and falls with
failed audits (GM-260). Nodes can be suspended or banned with a recorded
reason (GM-262).

### 10.4 Catalog

A catalog entry names a network by the SHA-256 of its GMW1 file and
records its shape, per-layer memory, licence and pricing class (GM-258).
The Rust reader (done, GM-259) verifies every hash and reports per-layer
byte counts, which the scheduler uses for memory fit. Manifest signatures
are GM-257.

## 11. Scheduling and placement

Input: a snapshot of eligible nodes and one request (network, layers,
per-layer memory, activation size, a latency tier). Output: an ordered
list of stages, each a node and a contiguous layer range, covering every
layer exactly once.

**Hard rules** (done in `crates/scheduler/src/rules.rs`, GM-301):
a node may be used only if it is qualified, not suspended, has a fresh
heartbeat and supports the request's kernel class; the stage's layers
must fit in the node's free memory; ranges are contiguous, in order and
cover all layers; the stage count is within the tier's limit.

**Objective**: the coordinator-to-first-stage latency, plus the sum over
stages of (layers × the node's per-layer cost), plus for each hop between
stages the link latency and `MS_PER_KB` × activation kilobytes, plus the
last-stage-to-coordinator latency. Lower is better.

**Product placer** (GM-302): must return a feasible placement whenever one
exists, with cost at most 1.05 times the optimum, or refuse when none
exists, within the p99 budget B06. The bar's reference is an exact dynamic
programme over (stages used, last node, layers covered); a brute-force search checks the reference on
small snapshots.

Further pending work: a cost function from measured data (GM-303), tiers
(GM-304), choosing one node versus a pipeline (GM-305), re-placing only a
failed stage (GM-306), leases (GM-308) and fair queueing (GM-310).

## 12. Fault recovery

**Detection**: a stage is presumed failed after missing heartbeats or a
stage timeout of 2 seconds. Partitions shorter than that must be ridden
out without restarting anything (GM-352).

**Before the first token**: retry the whole request on a new placement
(GM-353).

**After streaming began**: re-place the failed stage, rebuild its KV cache
by replaying the request tokens and every token already emitted, and
continue. The consumer must see each token exactly once and the final
output must equal the fault-free output (GM-354).

**When recovery is impossible**: end the stream with an explicit error and
a reason; never stall silently (GM-355).

**Accounting**: exactly one usage record per request however many retries
happen (GM-356). A stage whose lease expired during a partition is fenced
so its late results are ignored (GM-357).

The network-fault proxy (done, GM-351) sits between coordinator and
worker and can delay, slow-drip, drop after N bytes, reset, or black-hole
traffic for a period; its mode can be changed while it runs.

## 13. Verified computation

Providers may cheat: return random output, skip layers, replay an earlier
result, or return the input untouched. The coordinator defends with:

1. **Nonces**: every job carries a fresh nonce mixed into its result
   digest, so a replayed result never matches (GM-404).
2. **Spot re-execution**: a sampled fraction of jobs is re-executed on the
   coordinator or a trusted node within a compute budget (GM-401).
3. **Redundant execution**: a sampled fraction runs on a second, unrelated
   provider (GM-402, GM-412).
4. **Stage digests**: per-stage activation digests let a mismatch be
   traced to one stage (GM-403, GM-405).
5. **Slashing with evidence**: a provider is slashed only when a
   re-executed result proves the claim false; the evidence is stored
   (GM-406).

Honest results must be bit-identical across machines of the same kernel
class, which needs a fixed reduction order per kernel (GM-126, GM-411).

The verification bar's gates: re-execution may not exceed 12% of jobs; at
least 95% of cheating workers must be caught; no honest worker may be
slashed; every slash must cite a re-executed job that disagrees.

## 14. Metering, ledger and settlement

### 14.1 Money rules (done, GM-451)

- All amounts are integer micro-credits. No floating point touches money.
- Charge = input tokens × input price + output tokens × output price,
  with prices in micro-credits per token.
- Platform fee = 10% of each charge, rounded down (`FEE_BPS = 1000`).
- The rest is split across the stages' providers in proportion to the
  layers each ran, using the largest-remainder method so the parts sum
  exactly to the total; ties go to the lower provider ID.
- A usage event is rejected if its event ID was seen before (duplicate),
  if its request ID was already billed (replay), if the consumer's balance
  is insufficient, or if it would exceed the consumer's per-window limit.
- A refund reverses a specific accepted charge once; a second refund or a
  refund of an unknown charge is rejected.
- Top-ups credit the consumer.
- Settlement closes a window: each provider whose earnings reach the
  minimum payout (1,000 micro-credits) is paid; smaller amounts carry over.

### 14.2 Ledger

A double-entry ledger (GM-453): every event becomes balanced postings
between consumer, provider, platform-fee and refund accounts, so the sum
of all balances is always zero. Ingest is durable before it is
acknowledged. Each window ends with a digest over the sorted balances so
two implementations can be compared exactly.

### 14.3 Crash-safe payouts

Settlement writes the payout intent to the journal before sending it,
sends it with an idempotency key, and records the reply. After a crash at
any point, recovery re-sends unfinished intents with the same keys; the
payout service returns the original result for a known key, so nothing is
paid twice and nothing is lost (GM-457). The mock payout service (done)
can drop the reply after committing, which is the case that breaks naive
retry.

## 15. API and dashboard

**Consumer API** (pending): a common chat-completions-style endpoint that
takes request tokens or text and streams the output as server-sent events
(GM-503); asynchronous batches (GM-504); a network list with measured
performance and prices (GM-505); usage (GM-506). Keys are stored hashed
(GM-502) and rate limited (GM-508).

**Operator API** (pending): qualification, suspension, pricing,
settlement, fraud cases (GM-507).

**Done today** (GM-501): `GET /api/v1/health`, `GET /api/v1/device`,
`GET /api/v1/networks`, and the dashboard files. Planned routes answer
501 with the task that builds them. The server binds to loopback and
rejects requests whose Host header is not a loopback name, which blocks
DNS-rebinding attacks from web pages.

**Privacy disclosure** (GM-512): consumers are told plainly that providers
process their activations and could, with effort, learn about their
inputs; sensitive data should not be sent to untrusted providers.

**Dashboard** (shell done, GM-551): overview, this device, local networks;
provider, consumer, health, clusters, fraud and settlement pages pending.
No assets are loaded from outside the server.

## 16. Bars and budgets

Eight bars (seven for the system plus one for the kernels), each with a seeded generator, a
slow reference, and a pass/total runner; and fifteen performance budgets.
They are described in `docs/TESTING.md`; the limits are in
`benchmarks/budgets.json`.
