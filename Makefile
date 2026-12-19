CXX ?= g++
PREFIX ?= /usr
DESTDIR ?=
OUT_DIR ?= target/release

HYPRLAND_CFLAGS := $(shell pkg-config --cflags hyprland 2>/dev/null)
ifeq ($(HYPRLAND_CFLAGS),)
  ifneq ($(HYPRLAND_HEADERS),)
    HYPRLAND_CFLAGS := -I$(HYPRLAND_HEADERS) -I$(HYPRLAND_HEADERS)/hyprland -I$(HYPRLAND_HEADERS)/hyprland/src -I$(HYPRLAND_HEADERS)/hyprland/protocols
  endif
endif

BRIDGE_SRC := crates/hyprsplit-plugin/cpp/bridge.cpp
BRIDGE_HDR := crates/hyprsplit-plugin/cpp/bridge.hpp
BRIDGE_OBJ := $(OUT_DIR)/hyprsplit_bridge.o
RUST_LIB := $(OUT_DIR)/libhyprsplit_rs.a
PLUGIN_SO := $(OUT_DIR)/libhyprsplit.so
CTL_BIN := $(OUT_DIR)/hyprsplit-ctl

CXXFLAGS := -std=gnu++23 -fPIC -fvisibility=hidden -O2 -Wall -Wextra

.PHONY: all plugin ctl install-ctl check-version pin release-tag clean

all:
	cargo build --release --locked
	$(MAKE) plugin

plugin: $(PLUGIN_SO)

$(BRIDGE_OBJ): $(BRIDGE_SRC) $(BRIDGE_HDR)
	@mkdir -p $(OUT_DIR)
	$(CXX) $(CXXFLAGS) $(HYPRLAND_CFLAGS) -c $(BRIDGE_SRC) -o $(BRIDGE_OBJ)

$(PLUGIN_SO): $(BRIDGE_OBJ) $(RUST_LIB)
	$(CXX) -shared -fPIC $(BRIDGE_OBJ) $(RUST_LIB) -Wl,--exclude-libs,ALL -o $(PLUGIN_SO)

ctl:
	cargo build --release --locked -p hyprsplit-ctl

install-ctl: $(CTL_BIN)
	install -Dm755 $(CTL_BIN) $(DESTDIR)$(PREFIX)/bin/hyprsplit-ctl

check-version:
	python3 scripts/version.py check

pin:
	python3 scripts/version.py pin

release-tag:
	python3 scripts/version.py tag

clean:
	rm -f $(BRIDGE_OBJ) $(PLUGIN_SO)
