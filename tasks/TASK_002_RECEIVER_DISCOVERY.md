# RF Pokédex — Task 002: RTL-SDR Receiver Discovery & Selection

**Roadmap:** P1A, first real hardware integration  
**Status:** Ready for implementation; not yet authorized to commit  
**Target:** Omarchy Linux (Arch / Hyprland), Tauri 2 + Rust + React + TypeScript  
**Baseline:** Existing P0 repository, with Explore / Collection / Journal and synthetic fixture parsing

## Goal

Implement read-only discovery of locally attached RTL-SDR receivers and an honest receiver-selection interface in the existing RF Pokédex app. The app should identify devices from observed library/USB data, not assumed product names or unstable device indices. It must work and be testable when zero devices are attached.

Known *potential* hardware: Nooelec NESDR SMArt v5 (R820T-family) and NESDR SMArt XTR v5 (E4000-family). Neither presence nor tuner identity may be inferred from this task description alone.

## Required research and inspection (before implementation)

1. Read `AGENTS.md`, `docs/PRODUCT_ROADMAP.md`, `docs/INTEGRATION_DECISIONS.md`, and inspect current P0 source and tests. Check Git status and HEAD; do not assume repository contents or branch name.
2. Verify `librtlsdr`/RTL-SDR installation, runtime/build dependencies and relevant headers or available Rust bindings on the target machine. Record actual findings. Do not reinstall software unnecessarily or upgrade the entire operating system.
3. Verify the installed library's enumeration API and the behavior of any Rust binding chosen. Relevant C API calls are `rtlsdr_get_device_count`, `rtlsdr_get_device_name`, `rtlsdr_get_device_usb_strings`; `rtlsdr_open` is **not** needed for read-only enumeration. Refer to the official librtlsdr header. Do not guess CLI flags.
4. Select the simplest maintainable Rust adapter approach. Prefer a small, well-tested read-only librtlsdr binding/FFI layer over parsing undocumented CLI output. Document runtime library requirements and trade-offs. Avoid building a generalized SDR abstraction framework.
5. Capture actual supported identity fields; distinguish device enumeration index, reported serial, and any verifiable stable physical identity. If physical identity cannot be derived, report that limitation.

## Functionality in scope

### Rust/Tauri

- Add a small `receiver_discovery` module with a separable enumeration interface and an injectable fake for Rust unit tests.
- Expose a typed, read-only Tauri command, e.g. `list_rtl_sdr_receivers`, returning observed receivers or a structured error. No privileged commands.
- Model only fields genuinely available: current scan/index, library-reported device name, USB manufacturer/product/serial when readable, and an explicit identity-quality/ambiguity indication. Keep unknown data unknown.
- Handle no devices, missing library, enumeration error, per-device USB string read failures, duplicate/empty serial strings, and partial information without panics or fabricated values.
- Enumeration must not open, tune, stream, reset, or write to the receiver. Do not spawn `rtl_test`/`rtl_eeprom` automatically: some diagnostics open hardware; `rtl_eeprom` can write EEPROM.
- Do not claim hardware is *free*, *ready*, or *available for acquisition* merely because the enumeration API returns it; busy and permission information may remain unknown without an active open/probe.

### React/TypeScript

- Preserve the existing visual identity and Explore/Collection/Journal/sample-exploration functionality.
- Add a compact `Receivers` panel to Explore, with a **Scan / Refresh** action, loading state, zero-device state, actionable error, and observed device cards with their reported information.
- Allow a user to select one currently discovered receiver in **session-only UI state**. Label this as *Selected for a future expedition*, not as *connected*, *locked*, or *listening*.
- Expose which identity field was used to associate the selection and warn clearly for missing/duplicate serial numbers. If two devices have identical identifiers, maintain selection only for the current unambiguous enumeration snapshot; never silently pin or persist an ambiguous identity. If the device disappears or mapping changes on refresh, clear/reconfirm selection safely.
- Explain that live decoding is still planned for the next task. Do not replace the existing synthetic sample provenance with live claims.
- Avoid adding any fictitious RF activity, tuner-specific frequency features, spectrum displays, or receiver status LEDs suggesting acquisition.

### Identity rules

- Enumeration index is temporary and must not be persisted as a stable hardware ID.
- USB serial is a *candidate* stable identifier only when nonempty and unique among current devices; don't assume factory serials are unique or immutable.
- Device description/brand and tuner type are not interchangeable: do **not** infer R820T versus E4000 solely from a generic RTL2832U USB product string.
- Do not auto-write EEPROM/serial strings, create permanent udev rules, or change USB permissions. A later explicitly authorized diagnostic may investigate these when needed.
- Reserve an interface boundary for P1B to re-enumerate and validate the selection before starting a decoder, but **do not implement acquisition or ownership locking now**.

## Required tests

**Rust backend:** Deterministic fake-injected tests for zero, one, two distinct receivers; duplicate serial strings; blank/missing descriptors; USB descriptor read failure; backend discovery error; changing order/index; disconnect/reconnect. Confirm errors are modeled rather than causing panics.

**Frontend:** Mock the Tauri command and test scanning, loading, no-device, multiple receiver rendering, selection, ambiguous identity warning, refresh after disconnect/identity change, and error messages. Verify existing sample expedition still works and continues to be labeled synthetic.

**Human hardware checks (separate from automated success):** If SDRs are available and not in use by SDR++ / SatDump / `rtl_433`, demonstrate scan with zero/one/both receivers if feasible and report displayed actual serial strings. Test unplug/refresh/replug where safe. If the hardware isn't available, clearly mark hardware testing incomplete; do not fabricate results. Enumeration may still show an SDR held open by another process; do not report it as available for acquisition.

## Explicitly prohibited

- Starting `rtl_433`, SatDump, or SDR++ as subprocesses.
- Opening/tuning receivers, sample acquisition, FFT, waterfall, decoding, recording, or playback changes.
- Reading, writing, or modifying EEPROM; changing serials, USB permissions, udev rules, kernel modules, or system packages without explicit permission.
- SQLite, cloud services, telemetry, LLM, Python, or ML.
- Global multi-process reservation system, auto-reconnect daemon, background polling loop, or nonessential abstraction layers.
- Committing, pushing, opening PRs, or starting Task 003.

## Validation gate

Run and report actual outcomes for:

- `npm run typecheck`
- `npm test -- --run`
- `npm run build`
- `cargo check --manifest-path src-tauri/Cargo.toml`
- `cargo test --manifest-path src-tauri/Cargo.toml`
- `npm run tauri build` if the environment allows it
- `git diff --check`

Check that tests **fail if the fake enumerator is broken**, that the app continues launching on Omarchy (note Wayland/GBM workaround if still needed), and that no backend call opens a receiver. Distinguish fixture/unit testing from actual USB hardware validation.

## Completion report

Provide (1) files changed and chosen backend strategy, (2) precise documented library/API evidence and installed dependency versions, (3) actual output from zero/one/two receiver probes where performed, (4) serial ambiguity and identity behavior, (5) test/build outputs, (6) screenshots or human test steps, (7) remaining risks and P1B prerequisites, and (8) exact Git status. Stop for human review without committing.

## Primary sources

- Official librtlsdr C API: https://github.com/steve-m/librtlsdr/blob/master/include/rtl-sdr.h
- Osmocom enumeration implementation: https://github.com/osmocom/rtl-sdr/blob/master/src/convenience/convenience.c
- Tauri 2 Rust commands: https://v2.tauri.app/develop/calling-rust/
- RTL EEPROM tool (avoid mutation): https://github.com/osmocom/rtl-sdr/blob/master/src/rtl_eeprom.c
