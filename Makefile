APP := Omap
VERSION := 1.0.0
BUNDLE := build/$(APP).app
DIST := dist
SDK := $(shell xcrun --show-sdk-path)
CC ?= clang
CFLAGS := -fobjc-arc -fblocks -O2 -Wall -Wextra -Wno-deprecated-declarations -isysroot $(SDK)
X86 := -target x86_64-apple-macosx10.11
ARM := -target arm64-apple-macosx11.0
SRC := src/main.m src/DMScanner.m src/DMWidgets.m src/DMTreemapView.m src/DMWindow.m
HEADERS := $(wildcard src/*.h)
FRAMEWORKS := -framework AppKit -framework Foundation
BINS := build/omap-x86_64 build/omap-arm64
RES := Resources/Info.plist Resources/AppIcon.icns
DMG := $(DIST)/$(APP)-$(VERSION).dmg

.PHONY: all build run test icon dmg release clean

all: build

build: $(BUNDLE)

build/omap-x86_64: $(SRC) $(HEADERS)
	@mkdir -p build
	$(CC) $(X86) $(CFLAGS) $(SRC) $(FRAMEWORKS) -o $@

build/omap-arm64: $(SRC) $(HEADERS)
	@mkdir -p build
	$(CC) $(ARM) $(CFLAGS) $(SRC) $(FRAMEWORKS) -o $@

$(BUNDLE): $(BINS) $(RES)
	@mkdir -p $(BUNDLE)/Contents/MacOS $(BUNDLE)/Contents/Resources
	lipo -create -output $(BUNDLE)/Contents/MacOS/$(APP) $(BINS)
	cp Resources/Info.plist $(BUNDLE)/Contents/Info.plist
	cp Resources/AppIcon.icns $(BUNDLE)/Contents/Resources/AppIcon.icns
	codesign --force --sign - $(BUNDLE)
	@echo "Built $(BUNDLE)"

run: build
	open $(BUNDLE)

icon:
	@mkdir -p build/Omap.iconset
	swift tools/make-icon.swift build/Omap.iconset
	iconutil -c icns build/Omap.iconset -o Resources/AppIcon.icns

test:
	@mkdir -p build
	$(CC) $(X86) $(CFLAGS) -Isrc tests/selftest.m src/DMScanner.m src/DMTreemapView.m $(FRAMEWORKS) -o build/selftest
	./build/selftest

dmg: build
	@mkdir -p $(DIST)
	rm -rf build/dmg
	mkdir -p build/dmg
	cp -R $(BUNDLE) build/dmg/$(APP).app
	ln -s /Applications build/dmg/Applications
	cp Resources/dmg.DS_Store build/dmg/.DS_Store
	cp Resources/dmg-background.tiff build/dmg/.background.tiff
	hdiutil create -volname "$(APP) $(VERSION)" -srcfolder build/dmg -ov -format UDZO $(DMG)
	rm -rf build/dmg
	cp $(DMG) site/public/$(APP)-$(VERSION).dmg
	@echo "Built $(DMG)"

release: build test dmg
	@mkdir -p $(DIST)
	rm -rf $(DIST)/$(APP).app
	cp -R $(BUNDLE) $(DIST)/$(APP).app
	ditto -c -k --keepParent $(DIST)/$(APP).app $(DIST)/$(APP)-$(VERSION)-universal.zip
	rm -rf $(DIST)/$(APP).app
	cp dist/$(APP)-$(VERSION)-universal.zip site/public/
	cd $(DIST) && shasum -a 256 $(APP)-$(VERSION)-universal.zip > $(APP)-$(VERSION)-universal.zip.sha256
	cd $(DIST) && shasum -a 256 $(APP)-$(VERSION).dmg > $(APP)-$(VERSION).dmg.sha256
	@cat $(DIST)/$(APP)-$(VERSION)-universal.zip.sha256
	@cat $(DIST)/$(APP)-$(VERSION).dmg.sha256

clean:
	rm -rf build dist
