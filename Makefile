# ═══════════════════════════════════════════════════════════════
# RedOcean Unified Build & Reproducibility Makefile
# Follows Design Dungeons Engineering Standards
# ═══════════════════════════════════════════════════════════════

.PHONY: all proto build test verify smoke clean paper

all: proto build test verify

# Compile Protocol Buffers IPC schemas
proto:
	@echo "📦 Compiling Protocol Buffers boundary schemas..."
	protoc --proto_path=proto --python_out=py-redocean proto/redocean_events.proto
	@echo "✅ Protobuf schemas compiled into py-redocean/"

# Build Rust simulation core
build: proto
	@echo "🦀 Building Rust core simulation engine..."
	cd crates/redocean-core && cargo build --release

# Run all unit tests and formal proof validations
test:
	@echo "🧪 Running Rust unit tests..."
	cd crates/redocean-core && cargo test
	@echo "🧪 Running Lean 4 mechanized proofs..."
	lean lean-correctness/RedOcean.lean
	@echo "🧪 Running Python energy profiling tests..."
	python3 py-redocean/eval_energy.py
	@echo "✅ All tests passed."

# C1: regenerate and sanity-check Table II/III manifest
verify-c1:
	@echo "🌊 Verifying C1 (decibel channel model)..."
	cd crates/redocean-core && cargo test --lib channel::tests
	cd crates/redocean-core && cargo run --quiet -- --emit-table2 > ../../results/canonical/table2_metrics.json
	python3 -c "import json; m=json.load(open('results/canonical/table2_metrics.json')); rows=m['canonical_metrics']; assert len(rows)==7; print('C1 rows:', len(rows), 'seed=', m['seed'])"
	@echo "✅ C1 verified."

# Fast verification path (System Audit: < 2 minutes)
verify: test verify-c1 verify-protocol verify-energy verify-c5
	@echo "✅ All specifications C1-C6 verification checks completed (see CLAIM_MAP for claim-level status)."

# 15-Minute Sanity Smoke Test
smoke:
	@echo "💨 Executing RedOcean smoke test..."
	cd crates/redocean-core && cargo run -- 42
	lean lean-correctness/RedOcean.lean
	python3 py-redocean/eval_energy.py
	@echo "✅ Smoke test completed successfully."

# C2/C3/C6: protocol + Lean verification
verify-protocol:
	@echo "🔐 Verifying C2/C3/C6 (protocol + Lean)..."
	cd crates/redocean-core && cargo test --lib protocol::tests
	lean lean-correctness/RedOcean.lean
	@echo "✅ Protocol/Lean verification completed."

# C4: energy manifest verification
verify-energy:
	@echo "🔋 Verifying C4 (energy model)..."
	python3 py-redocean/eval_energy.py
	@echo "✅ C4 verified."

# C5: manifest-derived statistical cross-check
verify-c5:
	@echo "📊 Verifying C5 (optical cliff / stats)..."
	Rscript r-analytics/analytics.R results/canonical/table2_metrics.json
	@echo "✅ C5 verified."

# Local manuscript compilation (Optional, local only)
paper:
	@if [ -d "artifact" ]; then \
		echo "📄 Compiling local LaTeX manuscript..."; \
		cd artifact && pdflatex -interaction=nonstopmode IEEE_Paper_Underwater_Optical_Authentication.tex > /dev/null && \
		pdflatex -interaction=nonstopmode IEEE_Paper_Underwater_Optical_Authentication.tex > /dev/null && \
		echo "✅ Generated artifact/IEEE_Paper_Underwater_Optical_Authentication.pdf"; \
	else \
		echo "ℹ️ artifact/ directory is local-only; skipping paper compilation."; \
	fi

# Clean build artifacts
clean:
	@echo "🧹 Cleaning build artifacts..."
	cd crates/redocean-core && cargo clean
	rm -rf py-redocean/__pycache__ py-redocean/*_pb2.py
	rm -f results/*.fresh.* results/fresh_run.log
	@echo "✅ Cleanup complete."
