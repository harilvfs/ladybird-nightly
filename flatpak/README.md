# Vendored Flatpak manifest

`org.ladybird.Ladybird.json` is a snapshot of upstream's
`Meta/CMake/flatpak/org.ladybird.Ladybird.json` (taken from Ladybird commit
`3b108b36330420c9f8b0b820dd9b7d0aac05e9dc`, 2026-11-30), with two deliberate
changes.

The Flatpak workflow copies this file over the one in the unpacked upstream
source tree. Everything else in `Meta/CMake/flatpak/` (the ANGLE and Skia
scripts, `cargo-sources.json`, and the patches) still comes from upstream.

## Why

Upstream's Flatpak job only runs for releases. Changes on `master` can therefore
break the Flatpak for days without anyone noticing. We keep our own copy so an
upstream manifest change cannot break the nightly overnight; we take updates
deliberately instead.

## Changes from upstream

1. **`/app/bin` for gn** — `mkdir -p "$FLATPAK_DEST/bin"` is prepended to the
   `gn` module's `build-commands`. Upstream's `gn-whole-enchilada.sh` copies
   into that directory without creating it first.

2. **libyuv CMake config** — `Services/CameraServer/CMakeLists.txt` does
   `find_package(libyuv CONFIG REQUIRED)`, but libyuv installs only headers and
   libraries, no `libyuvConfig.cmake`. A `post-install` step writes a minimal
   config to `/app/share/libyuv/libyuvConfig.cmake`, and the `Ladybird` module
   gets `-Dlibyuv_DIR=/app/share/libyuv`. The path is outside the manifest's
   `cleanup` entries, so the config survives until Ladybird is configured.

   Remove this workaround once upstream's manifest (or libyuv) provides the
   config itself.

The `-DLADYBIRD_BASELINE_CPU_TARGET=ON` option is not a local change; upstream
already ships it, and it is kept so the bundle runs on older x86_64 CPUs.

## Updating

1. Copy the new upstream manifest over this file.
2. Re-apply the two changes above.
3. Check that the auxiliary files it references still exist upstream:
   `angle/`, `skia/`, `cargo-sources.json`, `gn-whole-enchilada.sh`, and the
   `../vcpkg/` patches.
4. Run the Flatpak workflow manually with `force` enabled before relying on it.
