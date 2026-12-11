# Threats

What could go wrong in a marketplace where strangers run each other's
work, and what GreekerMesh does about it. Status: **done** or the task
that owns it.

| Threat | Who | Defence | Status |
|---|---|---|---|
| Provider returns made-up output to earn without working | provider | spot re-execution, redundant execution, stage digests, slashing only with proof | GM-401 to GM-406 |
| Provider replays an earlier result | provider | per-job nonce mixed into result digests | GM-404 |
| Provider skips layers to go faster | provider | stage digests and re-execution | GM-405 |
| Colluding providers vouch for each other | providers | redundant replicas on unrelated operators and subnets | GM-412 |
| Provider sees consumer data | provider | **not prevented.** A stage necessarily sees the activations it processes, and activations can leak information about inputs. Consumers are told plainly (GM-512); sensitive data should not be sent to untrusted providers. | limitation |
| Consumer or coordinator abuses a provider's machine | coordinator | the daemon accepts only typed frames and never runs code it is sent; envelope enforced with OS limits; emergency stop | PRV-008, GM-205, GM-216 |
| Work continues after a provider opts out | coordinator bug | process-level check after disable | GM-208 |
| Corrupted or tampered weights | anyone | per-tensor and file hashes checked on every load; catalog manifests signed | done (hashes), GM-257 |
| Malformed frames crash a worker | anyone on the path | strict decoder, size limit before allocation, no resync after errors, fuzzing | done (Rust), GM-011, GM-012 |
| Fake node identities (Sybil) | provider | key-pair identity, operator qualification from measured benchmarks, reputation | GM-251, GM-256, GM-260 |
| Self-reported hardware inflated | provider | only measured benchmarks qualify | GM-255 |
| Double billing on retries | coordinator bug | idempotent metering by request ID; one usage record per request | GM-452, GM-356 |
| Double payout after a crash | coordinator bug | journal intent before paying, idempotency keys, reconciliation | GM-457, GM-458 |
| Rounding drift creates or destroys credits | coordinator bug | integer micro-credits, largest-remainder split, balanced postings | done (rules), GM-453 |
| Stolen API keys | consumer | keys stored hashed, per-key rate limits, spending limits | GM-502, GM-508, GM-455 |
| A web page drives the local API (DNS rebinding) | browser | loopback bind and Host header check | done |
| Dashboard injection | anyone | API values written with textContent only; fixed file allow-list | done |
| Eavesdropping between machines | network | authenticated, encrypted transport for production | GM-511 |
| Real money lost in development | operator | simulated credits only; withdrawals disabled with a test | ENV-010, GM-463 |

## Out of scope

- Side channels on shared provider hardware.
- A provider with physical access defeating OS limits on their own machine.
- Denial of service from a large number of hosts.
