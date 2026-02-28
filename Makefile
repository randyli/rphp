.PHONY: build test clean run help

# Default target
help:
	@echo "RPHP - Rust PHP Interpreter"
	@echo ""
	@echo "Available targets:"
	@echo "  make build       - Build the project"
	@echo "  make test        - Run all tests"
	@echo "  make clean       - Clean build artifacts"
	@echo "  make run FILE=<file.php> - Run a PHP file"
	@echo "  make help        - Show this help message"

# Build the project
build:
	@echo "Building RPHP..."
	@cargo build

# Build in release mode
release:
	@echo "Building RPHP (release mode)..."
	@cargo build --release

# Run tests
test: build
	@echo "Running test suite..."
	@./run_tests.sh

# Clean build artifacts
clean:
	@echo "Cleaning build artifacts..."
	@cargo clean

# Run a specific PHP file
run: build
	@if [ -z "$(FILE)" ]; then \
		echo "Usage: make run FILE=<file.php>"; \
		exit 1; \
	fi
	@cargo run $(FILE)

# Development: watch and auto-test (requires cargo-watch)
watch:
	@cargo watch -x "build" -s "./run_tests.sh"

# Check code without building
check:
	@cargo check

# Format code
fmt:
	@cargo fmt

# Run clippy linter
lint:
	@cargo clippy
