# Klavko build. `make run` builds everything and launches the app.
SHELL      := /bin/bash
CARGO      ?= $(shell command -v cargo || echo $(HOME)/.cargo/bin/cargo)
CONFIG     ?= release
# UNIVERSAL=1 builds for Apple Silicon and Intel (needs both Rust targets);
# by default only the host architecture is built.
UNIVERSAL  ?= 0
RUST_TARGETS := aarch64-apple-darwin x86_64-apple-darwin
LIB        := build/lib/libklavko_ffi.a
# uniffi-bindgen reads a single-architecture library.
BINDGEN_LIB := target/release/libklavko_ffi.a
ifeq ($(UNIVERSAL),1)
SWIFT_ARCH := --arch arm64 --arch x86_64
BINDGEN_LIB := target/aarch64-apple-darwin/release/libklavko_ffi.a
endif
VERSION    := $(shell scripts/version.sh)
DMG        := build/Klavko-$(VERSION)-macos.dmg
FFI_DIR    := macos/Sources/klavko_ffiFFI
GEN_SWIFT  := macos/Sources/Klavko/Generated
APP        := build/Klavko.app
SPARKLE    := $(APP)/Contents/Frameworks/Sparkle.framework
# Stable local identity (scripts/create-dev-cert.sh) keeps macOS permissions
# across rebuilds; falls back to ad-hoc signing (CI, fresh machines).
SIGN_ID    ?= $(shell security find-certificate -c "Klavko Dev" >/dev/null 2>&1 && echo "Klavko Dev" || echo -)

.PHONY: lint-windows all lib bindings swift app run install dmg test lint clean check models eval icon

all: app

lib:
	mkdir -p build/lib
ifeq ($(UNIVERSAL),1)
	for t in $(RUST_TARGETS); do $(CARGO) build -p klavko-ffi --release --target $$t || exit 1; done
	lipo -create $(foreach t,$(RUST_TARGETS),target/$(t)/release/libklavko_ffi.a) -output $(LIB)
else
	$(CARGO) build -p klavko-ffi --release
	cp target/release/libklavko_ffi.a $(LIB)
endif

bindings: lib
	$(CARGO) run -q -p klavko-ffi --bin uniffi-bindgen -- generate \
		--library $(BINDGEN_LIB) --language swift --out-dir build/bindings
	mkdir -p $(FFI_DIR) $(GEN_SWIFT)
	cp build/bindings/klavko_ffiFFI.h $(FFI_DIR)/
	cp build/bindings/klavko_ffiFFI.modulemap $(FFI_DIR)/module.modulemap
	cp build/bindings/klavko_ffi.swift $(GEN_SWIFT)/

swift: bindings
	cd macos && swift build -c $(CONFIG) $(SWIFT_ARCH)

app: swift
	rm -rf $(APP)
	mkdir -p $(APP)/Contents/MacOS $(APP)/Contents/Resources
	mkdir -p $(APP)/Contents/Frameworks
	BIN="$$(cd macos && swift build -c $(CONFIG) $(SWIFT_ARCH) --show-bin-path)"; \
		cp "$$BIN/Klavko" $(APP)/Contents/MacOS/ && \
		ditto "$$BIN/Sparkle.framework" $(APP)/Contents/Frameworks/Sparkle.framework
	cp macos/Resources/Info.plist $(APP)/Contents/
	cp macos/Resources/AppIcon.icns $(APP)/Contents/Resources/
	# Drop debug-map and local symbols: they double the size of a CI build.
	strip -S -x $(APP)/Contents/MacOS/Klavko
	# Inside out: Sparkle's helpers, the framework, then the app. One stable
	# identity for all, so an update keeps macOS permissions (see docs/updates.md).
	for f in $(SPARKLE)/Versions/B/Autoupdate $(SPARKLE)/Versions/B/Updater.app $(SPARKLE); do \
		codesign --force --sign "$(SIGN_ID)" "$$f" || exit 1; done
	codesign --force --sign "$(SIGN_ID)" $(APP)
	@echo "Built $(APP)"

run: app
	-pkill -x Klavko
	open $(APP)

# Copy the app to /Applications (launch at login then survives rebuilds).
install: app
	-pkill -x Klavko
	rm -rf /Applications/Klavko.app
	ditto $(APP) /Applications/Klavko.app
	open /Applications/Klavko.app

# Disk image with Klavko.app and an Applications shortcut to drag it onto.
dmg: app
	rm -rf build/dmg $(DMG)
	mkdir -p build/dmg
	ditto $(APP) build/dmg/Klavko.app
	ln -s /Applications build/dmg/Applications
	hdiutil create -volname "Klavko $(VERSION)" -srcfolder build/dmg -fs HFS+ \
		-format UDZO -imagekey zlib-level=9 -ov $(DMG)
	rm -rf build/dmg
	@echo "Built $(DMG)"

# Redraw macos/Resources/AppIcon.icns.
icon:
	swift scripts/make-icon.swift

test:
	$(CARGO) test --workspace

lint:
	$(CARGO) fmt --all -- --check
	$(CARGO) clippy --workspace -- -D warnings

# Check the Windows shell from macOS/Linux (needs `rustup target add x86_64-pc-windows-msvc`).
# Without the `updater` feature: Velopack's TLS needs Windows C headers. CI on
# Windows runs clippy with it.
lint-windows:
	$(CARGO) clippy -p klavko-windows --all-targets --target x86_64-pc-windows-msvc --no-default-features -- -D warnings

clean:
	$(CARGO) clean
	rm -rf build macos/.build $(GEN_SWIFT) $(FFI_DIR)/*.h $(FFI_DIR)/module.modulemap

check: app
	$(APP)/Contents/MacOS/Klavko --version
	$(APP)/Contents/MacOS/Klavko --self-test fixtures/config.json

FREQ_URL := https://raw.githubusercontent.com/hermitdave/FrequencyWords/master/content/2018

# Re-download the frequency lists and regenerate core/data/*.txt.
models:
	mkdir -p build/freq
	for l in en uk ru; do curl -sSfL -o build/freq/$${l}_50k.txt $(FREQ_URL)/$$l/$${l}_50k.txt; done
	python3 -I tools/gen_models.py

# Detector quality on held-out words (needs `make models` once).
eval:
	$(CARGO) run -q --release -p klavko-core --example eval
