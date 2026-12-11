# Third-party material and notices

## Original work

All code, documentation, scenarios and test data in this repository were
written for GreekerMesh by the GreekerMesh Maintainers and are released
under the MIT licence in `LICENSE`. No code, text, images or data were
copied from other projects, products or publications. The weight format,
the reference networks, the frame protocol and every dataset are original
to this project. Every dataset and every set of network weights is
produced by the seeded generators in `engine/` and `crates/bars/` and is
synthetic: the providers, consumers, events and weights are made up.

## Names of other products and standards

These names appear only to say what GreekerMesh runs on, builds with or
follows. They are trademarks or registered trademarks of their owners.
Mentioning them does not mean those owners endorse or are connected with
this project.

| Name | Owner | Why it is mentioned |
|---|---|---|
| Linux | its trademark holder, licensed through the Linux Foundation | target operating system of the reference machine |
| Mac, macOS | Apple Inc. | the README notes what was measured on a Mac during development |
| SQLite | public domain software; the name is used by Hipp, Wyrick & Company, Inc. | the control plane links the system SQLite library |
| Rust | the Rust Foundation | implementation language of the control plane |
| C++ | ISO/IEC JTC 1/SC 22/WG 21 (the standard) | implementation language of the engine |
| CMake | Kitware, Inc. | builds the engine |
| Python | the Python Software Foundation | language of the fault proxy and the mock payout service |
| TypeScript | Microsoft Corporation | language of the dashboard source |
| Node.js | the OpenJS Foundation | runs the TypeScript compiler when rebuilding the dashboard |
| Playwright | Microsoft Corporation | planned offline browser test tool (GM-559); not included |

Standards followed, described in our own words from their public
specifications: SHA-256 (FIPS 180-4), JSON (RFC 8259), HTTP/1.1
(RFC 9112) and server-sent events (the HTML standard). The SHA-256 test
vectors in `crates/common/src/sha256.rs` and `engine/src/sha256.cpp` are
the published values any correct implementation must reproduce.

## Ideas from published research

GreekerMesh builds on long-standing, widely taught ideas, described here
in our own words with nothing reproduced: transformer networks with
attention and gated feed-forward layers; root-mean-square normalisation;
block-wise integer quantisation of weights; splitting a network into
consecutive layer ranges (pipeline parallelism); caching attention keys
and values during decoding; verifying outsourced computation by random
spot checks and redundant execution; double-entry bookkeeping;
write-ahead journals; idempotency keys; and largest-remainder
apportionment. None of these is tied to a particular product.

## Packages and their licences

The repository has no third-party packages. Nothing is vendored
(`vendor/` is empty) and nothing is downloaded at build or run time.

| Used at | Package | Licence |
|---|---|---|
| build and run | Rust standard library | MIT or Apache-2.0 |
| build and run | C++ standard library of the system compiler | the toolchain's own licence |
| run | system SQLite library (`libsqlite3`), loaded through a hand-written binding | public domain |
| run | Python 3 standard library | Python Software Foundation License |
| rebuild only | TypeScript compiler (`tsc`) | Apache-2.0 |
