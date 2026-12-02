# Klavko build. `make run` builds everything and launches the app.
SHELL      := /bin/bash
CARGO      ?= $(shell command -v cargo || echo $(HOME)/.cargo/bin/cargo)
CONFIG     ?= release
LIB        := target/release/libklavko_ffi.a
FFI_DIR    := macos/Sources/klavko_ffiFFI
GEN_SWIFT  := macos/Sources/Klavko/Generated
APP        := build/Klavko.app
SIGN_ID    ?= -

.PHONY: all lib bindings swift app run test lint clean check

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
