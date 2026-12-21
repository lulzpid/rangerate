default-port := "8787"

[private]
default:
    @just --list

# Build the release CLI.
build:
    cargo build --release --locked

# Install locked dependencies, check types and build the dashboard.
[working-directory('web')]
web:
    aube install --frozen-lockfile
    aubr build

# Check Rust formatting and reject Clippy warnings.
lint:
    cargo fmt --all -- --check
    cargo clippy --locked --all-targets -- -D warnings

# Run the Rust unit tests.
unit:
    cargo test --locked

# Test complete and incomplete captures with the receiver stub.
receiver: build
    python3 tests/receiver.py

# Generate and verify the synthetic observation in observations/synthetic.
demo: build
    uv run --with skyfield==1.55 tests/skyfield_check.py

# Fit synthetic Skyfield passes and score a later pass.
fit: build
    uv run --with skyfield==1.55 tests/fit_check.py

# Run all tests that do not require a browser.
test: unit receiver demo fit

# Check the CLI and build the dashboard.
check: lint test web

# Serve the dashboard and the observation archive on localhost.
serve port=default-port archive="observations": build web
    target/release/rangerate serve {{ quote(archive) }} --port {{ quote(port) }}

# Test replay against a local server with the synthetic observation.
browser port=default-port:
    node web/check.mjs {{ quote(port) }}
