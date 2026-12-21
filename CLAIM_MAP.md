# 🗺️ Specification & Guarantee Map (P1: Navigable Guarantees)

> **Traceability Policy:** Every numerical metric, physical channel model, and security guarantee in RedOcean traces directly to a code entity, unit test, or mechanized mathematical proof.

---

## 📑 System Guarantees to Evidence Navigation

| Spec ID | System Specification | Guarantee Level | Manifest / Input | Generating Script | Evidence / Output |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **C1** | **Decibel Path Loss Formulation:** Beer-Lambert extinction, geometric divergence, pointing jitter, and turbulence fade margin combine linearly in decibels ($\text{dB}$) across Jerlov water types; SNR/PER derived deterministically. | **R2 (Deterministic Numerical)** | `results/canonical/table2_metrics.json` | `crates/redocean-core/src/channel.rs`, `crates/redocean-core/src/main.rs` | `make verify-c1` (tests + regenerates manifest) |
| **C2** | **LO-AKA 3-Flight Handshake:** Authenticated key exchange completes in exactly 3 flights totaling 80 bytes (Flight 1: 24B, Flight 2: 36B, Flight 3: 20B). | **R1 (Exact Byte-Identical)** | Protocol Spec / `proto/redocean_events.proto` | `crates/redocean-core/src/protocol.rs` | `make verify-protocol` (byte-budget + encoded-length + state/replay tests) |
| **C3** | **Formal Logic Key/State Safety (model-level):** Handshake transitions enforce nonce distinctness, freshness window, PID progression, and key-binding consistency. | **R1 (Exact Symbolic Proof Check)** | `lean-correctness/RedOcean.lean` | `lean-correctness/RedOcean.lean`, `crates/redocean-core/src/protocol.rs` | `make verify-protocol` (Lean theorems + Rust negative tests). Full BAN logic narrative remains paper-level; this repo provides mechanized invariants. |
| **C4** | **Embedded Energy Savings:** LO-AKA cuts cryptographic computational energy by $99.8\%$ and transmission footprint by $95.1\%$ relative to DTLS-ECDHE (manifest-driven analytic model). | **R2 (Deterministic Numerical)** | `results/canonical/energy_benchmark.json` | `py-redocean/eval_energy.py` | `make verify-energy` |
| **C5** | **Optical Cliff Mitigation:** Compact LO-AKA framing degrades less abruptly than DTLS under steep dB loss (manifest-derived cross-check). | **R3 (Model-derived / tolerance-based)** | `results/canonical/table2_metrics.json` | `crates/redocean-core/src/channel.rs`, `r-analytics/analytics.R` | `make verify-c5` + `cargo test test_per_optical_cliff` |
| **C6** | **Mechanized Safety Invariants:** Nonce distinctness, freshness window, PID progression, and session-key binding are proven in Lean for valid transitions. | **R1 (Exact Symbolic Proof Check)** | `lean-correctness/RedOcean.lean` | Lean 4 Theorem Prover | `make verify-protocol` / `lean lean-correctness/RedOcean.lean` |

---

## 🔗 Specification Dependency Graph

```
C1 (Physical Decibel Channel Loss)
    └── motivates C2 (LO-AKA 80-byte Handshake)
        ├── proven by C3 (Logic Key Consensus)
        ├── benchmarked by C4 (99.8% Microcontroller Energy Savings)
        ├── validated by C5 (Optical Cliff Mitigation in Coastal Waters)
        └── verified on-the-fly by C6 (Lean 4 Runtime Proofs)
```
