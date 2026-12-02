# Klavko build. `make run` builds everything and launches the app.
SHELL      := /bin/bash
CARGO      ?= $(shell command -v cargo || echo $(HOME)/.cargo/bin/cargo)
CONFIG     ?= release
LIB        := target/release/libklavko_ffi.a
FFI_DIR    := macos/Sources/klavko_ffiFFI
GEN_SWIFT  := macos/Sources/Klavko/Generated
APP        := build/Klavko.app
# Stable local identity (scripts/create-dev-cert.sh) keeps macOS permissions
# across rebuilds; falls back to ad-hoc signing (CI, fresh machines).
SIGN_ID    ?= $(shell security find-certificate -c "Klavko Dev" >/dev/null 2>&1 && echo "Klavko Dev" || echo -)

.PHONY: all lib bindings swift app run test lint clean check models eval

all: app

lib:
	$(CARGO) build -p klavko-ffi --release

bindings: lib
	$(CARGO) run -q -p klavko-ffi --bin uniffi-bindgen -- generate \
		--library $(LIB) --language swift --out-dir build/bindings
	mkdir -p $(FFI_DIR) $(GEN_SWIFT)
	cp build/bindings/klavko_ffiFFI.h $(FFI_DIR)/
	cp build/bindings/klavko_ffiFFI.modulemap $(FFI_DIR)/module.modulemap
	cp build/bindings/klavko_ffi.swift $(GEN_SWIFT)/

swift: bindings
	cd macos && swift build -c $(CONFIG)

app: swift
	rm -rf $(APP)
	mkdir -p $(APP)/Contents/MacOS $(APP)/Contents/Resources
	cp macos/.build/$(CONFIG)/Klavko $(APP)/Contents/MacOS/
	cp macos/Resources/Info.plist $(APP)/Contents/
	codesign --force --sign "$(SIGN_ID)" $(APP)
	@echo "Built $(APP)"

run: app
	-pkill -x Klavko
	open $(APP)

test:
	$(CARGO) test --workspace

lint:
	$(CARGO) fmt --all -- --check
	$(CARGO) clippy --workspace -- -D warnings

clean:
	$(CARGO) clean
	rm -rf build macos/.build $(GEN_SWIFT) $(FFI_DIR)/*.h $(FFI_DIR)/module.modulemap

check: app
	$(APP)/Contents/MacOS/Klavko --version
	$(APP)/Contents/MacOS/Klavko --self-test

FREQ_URL := https://raw.githubusercontent.com/hermitdave/FrequencyWords/master/content/2018

# Re-download the frequency lists and regenerate core/data/*.txt.
models:
	mkdir -p build/freq
	for l in en uk ru; do curl -sSfL -o build/freq/$${l}_50k.txt $(FREQ_URL)/$$l/$${l}_50k.txt; done
	python3 -I tools/gen_models.py

# Detector quality on held-out words (needs `make models` once).
eval:
	$(CARGO) run -q --release -p klavko-core --example eval
