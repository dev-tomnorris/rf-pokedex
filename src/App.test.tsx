import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, describe, expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import App from "./App";

let root: Root | undefined;
let container: HTMLDivElement;

(
  globalThis as typeof globalThis & { IS_REACT_ACT_ENVIRONMENT?: boolean }
).IS_REACT_ACT_ENVIRONMENT = true;

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
  Channel: class MockChannel<T> {
    onmessage?: (message: T) => void;
  },
}));

const invokeMock = vi.mocked(invoke);

afterEach(() => {
  if (root) act(() => root?.unmount());
  root = undefined;
  container?.remove();
  vi.useRealTimers();
  invokeMock.mockReset();
});

describe("observation detail dialog", () => {
  it("opens with focus, traps Tab, and restores focus after Escape", () => {
    vi.useFakeTimers();
    container = document.createElement("div");
    document.body.appendChild(container);
    const appRoot = createRoot(container);
    root = appRoot;

    act(() => appRoot.render(<App />));
    const openButton = [...container.querySelectorAll("button")].find(
      (button) => button.textContent?.includes("Open sample expedition"),
    );
    expect(openButton).toBeTruthy();

    act(() => {
      openButton?.click();
      vi.advanceTimersByTime(220);
    });

    const observationButton =
      container.querySelector<HTMLButtonElement>(".observation-card");
    expect(observationButton).toBeTruthy();
    act(() => {
      observationButton?.focus();
      observationButton?.click();
    });

    const dialog = container.querySelector('[role="dialog"]');
    const closeButton =
      container.querySelector<HTMLButtonElement>(".close-button");
    expect(dialog).toBeTruthy();
    expect(document.activeElement).toBe(closeButton);

    act(() => {
      closeButton?.dispatchEvent(
        new KeyboardEvent("keydown", { key: "Tab", bubbles: true }),
      );
    });
    expect(document.activeElement).toBe(closeButton);

    act(() => {
      document.dispatchEvent(
        new KeyboardEvent("keydown", { key: "Escape", bubbles: true }),
      );
    });
    expect(container.querySelector('[role="dialog"]')).toBeNull();
    expect(document.activeElement).toBe(observationButton);
  });
});

describe("receiver scan panel", () => {
  it("offers the verified NOAA Weather Radio mode without claiming audibility", () => {
    container = document.createElement("div");
    document.body.appendChild(container);
    const appRoot = createRoot(container);
    root = appRoot;
    act(() => appRoot.render(<App />));
    const mode = [...container.querySelectorAll("select")].find((select) => select.textContent?.includes("Weather Radio")) as HTMLSelectElement | undefined;
    expect(mode).toBeTruthy();
    act(() => {
      if (mode) {
        mode.value = "weather";
        mode.dispatchEvent(new Event("change", { bubbles: true }));
      }
    });
    expect(container.textContent).toContain("NOAA Weather Radio");
    expect(container.textContent).toContain("162.450 MHz");
    expect(container.textContent).toContain("Audio status");
  });

  it("renders multiple observed receivers, warns on duplicate serials, and clears selection on refresh", async () => {
    invokeMock.mockResolvedValueOnce({
      receivers: [
        {
          index: 0,
          name: "Generic RTL2832U OEM",
          usb: {
            manufacturer: "Nooelec",
            product: "SMArt XTR v5",
            serial: "same",
            read_error: null,
          },
          identity: {
            quality: "duplicate_serial",
            selection_field: "enumeration_index",
            selection_value: "0",
            warning:
              "USB serial is duplicated in this scan; selection is snapshot-only.",
          },
        },
        {
          index: 1,
          name: "Generic RTL2832U OEM",
          usb: {
            manufacturer: "Nooelec",
            product: "SMArt v5",
            serial: "same",
            read_error: null,
          },
          identity: {
            quality: "duplicate_serial",
            selection_field: "enumeration_index",
            selection_value: "1",
            warning:
              "USB serial is duplicated in this scan; selection is snapshot-only.",
          },
        },
      ],
    });
    container = document.createElement("div");
    document.body.appendChild(container);
    const appRoot = createRoot(container);
    root = appRoot;
    act(() => appRoot.render(<App />));

    const scanButton = [...container.querySelectorAll("button")].find(
      (button) => button.textContent?.includes("Scan receivers"),
    );
    expect(scanButton).toBeTruthy();
    await act(async () => {
      scanButton?.click();
      await Promise.resolve();
    });

    expect(container.textContent).toContain("SMArt XTR v5");
    expect(container.textContent).toContain("SMArt v5");
    expect(container.textContent).toContain("Duplicate USB serial");
    const selectButton = [...container.querySelectorAll("button")].find(
      (button) => button.textContent?.includes("Select for expedition"),
    );
    act(() => selectButton?.click());
    expect(container.textContent).toContain("Selected for a future expedition");

    invokeMock.mockResolvedValueOnce({ receivers: [] });
    const refreshButton = [...container.querySelectorAll("button")].find(
      (button) => button.textContent?.includes("Refresh scan"),
    );
    await act(async () => {
      refreshButton?.click();
      await Promise.resolve();
    });
    expect(container.textContent).toContain("No RTL-SDR receivers reported");
    expect(container.textContent).not.toContain(
      "Selected for a future expedition",
    );
  });

  it("renders a structured scan error without implying receiver state", async () => {
    invokeMock.mockRejectedValueOnce({
      kind: "library_unavailable",
      message: "RTL-SDR library unavailable",
    });
    container = document.createElement("div");
    document.body.appendChild(container);
    const appRoot = createRoot(container);
    root = appRoot;
    act(() => appRoot.render(<App />));
    const scanButton = [...container.querySelectorAll("button")].find(
      (button) => button.textContent?.includes("Scan receivers"),
    );
    await act(async () => {
      scanButton?.click();
      await Promise.resolve();
    });
    expect(container.textContent).toContain("Read-only scan failed");
    expect(container.textContent).toContain("RTL-SDR library unavailable");
    expect(container.textContent).not.toContain("available for acquisition");
  });

  it("distinguishes discovery from active reception and future decoding", () => {
    container = document.createElement("div");
    document.body.appendChild(container);
    const appRoot = createRoot(container);
    root = appRoot;
    act(() => appRoot.render(<App />));
    expect(container.textContent).toContain("Live listening is bounded");
    expect(container.textContent).toContain("Live RTL-433 expedition");
    expect(container.textContent).toContain("Select a receiver first");
    expect(container.textContent).toContain("No active reception");
  });

  it("exposes a separate bounded I/Q capture mode and sends the selected receiver parameters", async () => {
    invokeMock.mockImplementation((command) => command === "list_rtl_sdr_receivers" ? Promise.resolve({ receivers: [{ index: 0, name: "Fake receiver", usb: { manufacturer: "Test", product: "Fake", serial: "IQ-1", read_error: null }, identity: { quality: "unique_serial", selection_field: "usb_serial", selection_value: "IQ-1", warning: null } }] }) : command === "start_iq_capture" ? Promise.resolve("iq-run") : Promise.resolve(undefined));
    container = document.createElement("div"); document.body.appendChild(container); root = createRoot(container);
    act(() => root?.render(<App />));
    const getMode = () => [...container.querySelectorAll("select")].find((select) => select.textContent?.includes("I/Q Capture")) as HTMLSelectElement;
    const mode = getMode();
    act(() => { mode.value = "iq"; mode.dispatchEvent(new Event("change", { bubbles: true })); });
    expect(container.textContent).toContain("Center frequency is not the same as a channel frequency");
    expect(container.textContent).toContain("162.350 MHz");
    expect(container.textContent).toContain("1.024 MS/s");
    expect(container.textContent).toContain("Estimated size");
    expect(container.textContent).toContain("Select a receiver first");
    expect(container.textContent).not.toContain("60 seconds requested");
    expect(container.textContent).not.toContain("Live RTL-433 expedition");
    expect(container.querySelector(".explore-workspace .iq-capture-panel")).toBeTruthy();
    expect(container.querySelector(".source-grid .iq-capture-panel")).toBeNull();
    const scan = [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Scan receivers"));
    await act(async () => { scan?.click(); await Promise.resolve(); });
    const select = [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Select for expedition"));
    act(() => select?.click());
    const start = [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Start I/Q capture"));
    expect(start).toBeTruthy();
    await act(async () => { start?.click(); await Promise.resolve(); });
    const call = invokeMock.mock.calls.find(([command]) => command === "start_iq_capture");
    expect(call?.[1]).toEqual(expect.objectContaining({ request: expect.objectContaining({ centerFrequencyHz: 162350000, durationSeconds: 5, sampleRateHz: 1024000 }) }));
    act(() => { const currentMode = getMode(); currentMode.value = "wireless"; currentMode.dispatchEvent(new Event("change", { bubbles: true })); });
    expect(container.textContent).toContain("Live RTL-433 expedition");
    expect(container.textContent).toContain("60 seconds requested");
    act(() => { const currentMode = getMode(); currentMode.value = "weather"; currentMode.dispatchEvent(new Event("change", { bubbles: true })); });
    expect(container.textContent).toContain("NOAA Weather Radio");
    expect(container.textContent).toContain("Audio path");
    expect(container.querySelector(".iq-capture-panel")).toBeNull();
  });

  it("keeps Explore responsive after terminal I/Q delivery and ignores repeated completion", async () => {
    let channel: { onmessage?: (event: unknown) => void } | undefined;
    const receiver = { index: 0, name: "Fake receiver", usb: { manufacturer: "Test", product: "Fake", serial: "IQ-1", read_error: null }, identity: { quality: "unique_serial", selection_field: "usb_serial", selection_value: "IQ-1", warning: null } };
    const capture = { captureId: "capture-1", interpretationKey: "capture-1", title: "Native rtl_sdr I/Q capture", sourceKind: "imported_real_user_declared", sourceName: "rtl_sdr live capture iq-run.cu8", dataSha256: "sha256", dataBytes: 20_480_000, datatype: "cu8", sampleRateHz: 1_024_000, centerFrequencyHz: 162_350_000, sampleCount: 10_240_000, durationSeconds: 10, notes: "", importedAtMs: 1, integrity: "verified_at_import", parameterCorrections: [] };
    invokeMock.mockImplementation((command, args) => {
      if (command === "list_rtl_sdr_receivers") return Promise.resolve({ receivers: [receiver] });
      if (command === "start_iq_capture") {
        channel = (args as { channel?: { onmessage?: (event: unknown) => void } }).channel;
        channel?.onmessage?.({ event: "started", data: { runId: "iq-run", receiver, plan: { engine: "rtl_sdr", profileId: "iq_capture_cu8", profileVersion: 1, frequenciesHz: [162_350_000], durationSeconds: 10, sampleRateHz: 1_024_000, coverageKind: "fixed_center_frequency", coverageNote: "test", provenanceNote: "live" }, expectedBytes: 20_480_000 } });
        channel?.onmessage?.({ event: "progress", data: { runId: "iq-run", bytes: 20_480_000, expectedBytes: 20_480_000 } });
        const ended = { event: "ended", data: { runId: "iq-run", outcome: "ended", exitCode: 0, actualBytes: 20_480_000, expectedBytes: 20_480_000, capture, journalPersisted: true, journalError: null, diagnosticTail: ["native complete"] } };
        channel?.onmessage?.(ended);
        channel?.onmessage?.(ended);
        return Promise.resolve("iq-run");
      }
      return Promise.resolve(undefined);
    });
    container = document.createElement("div"); document.body.appendChild(container); root = createRoot(container);
    act(() => root?.render(<App />));
    const mode = [...container.querySelectorAll("select")].find((select) => select.textContent?.includes("I/Q Capture")) as HTMLSelectElement;
    act(() => { mode.value = "iq"; mode.dispatchEvent(new Event("change", { bubbles: true })); });
    const scan = [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Scan receivers"));
    await act(async () => { scan?.click(); await Promise.resolve(); });
    const select = [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Select for expedition"));
    act(() => select?.click());
    const start = [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Start I/Q capture"));
    await act(async () => { start?.click(); await Promise.resolve(); });
    expect(container.textContent).toContain("completed");
    expect(container.textContent?.match(/native complete/g)?.length).toBe(1);
    expect(container.querySelector(".iq-capture-panel")).toBeTruthy();
    const currentMode = [...container.querySelectorAll("select")].find((select) => select.textContent?.includes("I/Q Capture")) as HTMLSelectElement;
    act(() => { currentMode.value = "wireless"; currentMode.dispatchEvent(new Event("change", { bubbles: true })); });
    expect(container.textContent).toContain("Live RTL-433 expedition");
  });

  it("surfaces a malformed terminal update without marking the capture successful", async () => {
    const receiver = { index: 0, name: "Fake receiver", usb: { manufacturer: "Test", product: "Fake", serial: "IQ-1", read_error: null }, identity: { quality: "unique_serial", selection_field: "usb_serial", selection_value: "IQ-1", warning: null } };
    invokeMock.mockImplementation((command, args) => {
      if (command === "list_rtl_sdr_receivers") return Promise.resolve({ receivers: [receiver] });
      if (command === "start_iq_capture") {
        const channel = (args as { channel?: { onmessage?: (event: unknown) => void } }).channel;
        channel?.onmessage?.({ event: "ended", data: { runId: "iq-run", outcome: "ended" } });
        return Promise.resolve("iq-run");
      }
      return Promise.resolve(undefined);
    });
    container = document.createElement("div"); document.body.appendChild(container); root = createRoot(container);
    act(() => root?.render(<App />));
    const mode = [...container.querySelectorAll("select")].find((select) => select.textContent?.includes("I/Q Capture")) as HTMLSelectElement;
    act(() => { mode.value = "iq"; mode.dispatchEvent(new Event("change", { bubbles: true })); });
    const scan = [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Scan receivers"));
    await act(async () => { scan?.click(); await Promise.resolve(); });
    const select = [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Select for expedition"));
    act(() => select?.click());
    const start = [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Start I/Q capture"));
    await act(async () => { start?.click(); await Promise.resolve(); });
    expect(container.textContent).toContain("failed");
    expect(container.textContent).toContain("invalid lifecycle event");
    expect(container.textContent).not.toContain("completed");
  });

  it("renders intentional early Stop as canceled with truthful partial byte counts", async () => {
    const receiver = { index: 0, name: "Fake receiver", usb: { manufacturer: "Test", product: "Fake", serial: "IQ-1", read_error: null }, identity: { quality: "unique_serial", selection_field: "usb_serial", selection_value: "IQ-1", warning: null } };
    invokeMock.mockImplementation((command, args) => {
      if (command === "list_rtl_sdr_receivers") return Promise.resolve({ receivers: [receiver] });
      if (command === "start_iq_capture") {
        const channel = (args as { channel?: { onmessage?: (event: unknown) => void } }).channel;
        channel?.onmessage?.({ event: "started", data: { runId: "iq-stop", receiver, plan: { engine: "rtl_sdr", profileId: "iq_capture_cu8", profileVersion: 1, frequenciesHz: [162350000], durationSeconds: 5, sampleRateHz: 1024000, coverageKind: "fixed_center_frequency", coverageNote: "test", provenanceNote: "live" }, expectedBytes: 10240000 } });
        channel?.onmessage?.({ event: "ended", data: { runId: "iq-stop", outcome: "stopped", exitCode: null, actualBytes: 500, expectedBytes: 10240000, capture: null, journalPersisted: true, journalError: null, diagnosticTail: ["capture stopped by user"] } });
        return Promise.resolve("iq-stop");
      }
      return Promise.resolve(undefined);
    });
    container = document.createElement("div"); document.body.appendChild(container); root = createRoot(container);
    act(() => root?.render(<App />));
    const mode = [...container.querySelectorAll("select")].find((select) => select.textContent?.includes("I/Q Capture")) as HTMLSelectElement;
    act(() => { mode.value = "iq"; mode.dispatchEvent(new Event("change", { bubbles: true })); });
    const scan = [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Scan receivers"));
    await act(async () => { scan?.click(); await Promise.resolve(); });
    const select = [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Select for expedition"));
    act(() => select?.click());
    const start = [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Start I/Q capture"));
    await act(async () => { start?.click(); await Promise.resolve(); });
    expect(container.textContent).toContain("MANUALLY STOPPED / CANCELED");
    expect(container.textContent).toContain("500 of 10,240,000 bytes");
    expect(container.textContent).not.toContain("The capture did not produce a verified Laboratory reference.");
    expect(container.textContent).not.toContain("FAILED");
  });

  it("explains technical controls and locks them after the decoder starts", async () => {
    let channel: { onmessage?: (event: unknown) => void } | undefined;
    invokeMock.mockImplementation((command, args) => {
      if (command === "list_rtl_sdr_receivers") {
        return Promise.resolve({
          receivers: [{
            index: 0,
            name: "Fake receiver",
            usb: { manufacturer: "Test", product: "Fake", serial: "TEST-1", read_error: null },
            identity: { quality: "unique_serial", selection_field: "usb_serial", selection_value: "TEST-1", warning: null },
          }],
        });
      }
      if (command === "start_live_expedition") {
        channel = (args as { channel?: { onmessage?: (event: unknown) => void } }).channel;
        channel?.onmessage?.({
          event: "started",
          data: {
            runId: "run-controls",
            decoderVersion: "25.12",
            receiver: {
              index: 0,
              name: "Fake receiver",
              usb: { manufacturer: "Test", product: "Fake", serial: "TEST-1", read_error: null },
              identity: { quality: "unique_serial", selection_field: "usb_serial", selection_value: "TEST-1", warning: null },
            },
            configuredFrequencyHz: 433920000,
            maxDurationSeconds: 60,
            plan: {
              engine: "rtl_433",
              profileId: "wireless_433_fixed",
              profileVersion: 1,
              frequenciesHz: [433920000],
              hopping: false,
              dwellSeconds: null,
              durationSeconds: 60,
              sampleRateHz: 250000,
              coverageKind: "fixed",
              coverageNote: "fixed",
            },
          },
        });
        return new Promise(() => undefined);
      }
      return Promise.resolve(undefined);
    });
    container = document.createElement("div");
    document.body.appendChild(container);
    const appRoot = createRoot(container);
    root = appRoot;
    act(() => appRoot.render(<App />));
    expect(container.textContent).toContain("I/Q samples per second");
    expect(container.textContent).toContain("1.024 MS/s is wider, not inherently better");
    expect(container.textContent).toContain("Sequential hop visits one at a time");
    expect(container.textContent).not.toContain("Engine default · 250 kHz");
    const scanButton = [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Scan receivers"));
    await act(async () => {
      scanButton?.click();
      await Promise.resolve();
    });
    const selectButton = [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Select for expedition"));
    act(() => selectButton?.click());
    const startButton = [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Start listening"));
    await act(async () => {
      startButton?.click();
      await Promise.resolve();
    });
    expect(channel).toBeTruthy();
    expect(container.querySelectorAll(".live-field select:disabled")).toHaveLength(3);
    expect(container.querySelectorAll(".live-field input:disabled")).toHaveLength(1);
  });

  it("accepts lifecycle events delivered before start resolves and reaches terminal state", async () => {
    invokeMock.mockImplementation((command, args) => {
      if (command === "list_rtl_sdr_receivers") {
        return Promise.resolve({
          receivers: [{
            index: 0,
            name: "Fake receiver",
            usb: { manufacturer: "Test", product: "Fake", serial: "TEST-1", read_error: null },
            identity: { quality: "unique_serial", selection_field: "usb_serial", selection_value: "TEST-1", warning: null },
          }],
        });
      }
      if (command === "start_live_expedition") {
        const channel = (args as { channel?: { onmessage?: (event: unknown) => void } }).channel;
        channel?.onmessage?.({ event: "started", data: { runId: "run-test", decoderVersion: "fake", receiver: { index: 0, name: "Fake receiver", usb: { manufacturer: "Test", product: "Fake", serial: "TEST-1", read_error: null }, identity: { quality: "unique_serial", selection_field: "usb_serial", selection_value: "TEST-1", warning: null } }, configuredFrequencyHz: 433920000, maxDurationSeconds: 60 } });
        channel?.onmessage?.({ event: "ended", data: { runId: "run-test", outcome: "ended", exitCode: 0, observationCount: 0, diagnosticTail: [] } });
        return Promise.resolve("run-test");
      }
      return Promise.resolve(undefined);
    });
    container = document.createElement("div");
    document.body.appendChild(container);
    const appRoot = createRoot(container);
    root = appRoot;
    act(() => appRoot.render(<App />));
    const scanButton = [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Scan receivers"));
    await act(async () => {
      scanButton?.click();
      await Promise.resolve();
    });
    const selectButton = [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Select for expedition"));
    act(() => selectButton?.click());
    const startButton = [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Start listening"));
    await act(async () => {
      startButton?.click();
      await Promise.resolve();
    });
    expect(container.textContent).toContain("completed");
    expect(container.textContent).toContain("Expedition ended with zero decoded observations");
  });
});

describe("spectrum laboratory", () => {
  it("opens an explicitly synthetic demo and exposes measured controls", async () => {
    invokeMock.mockImplementation((command) => {
      if (command === "list_lab_captures") return Promise.resolve([]);
      if (command === "open_synthetic_lab_demo") return Promise.resolve({
         capture: { captureId: "iq-demo", title: "Deterministic two-tone burst", sourceKind: "generated_synthetic_fixture", sourceName: "synthetic-demo.sigmf-data", dataSha256: "abcdef1234567890", dataBytes: 16, datatype: "cu8", sampleRateHz: 8192, centerFrequencyHz: null, sampleCount: 8, durationSeconds: 0.001, notes: "not a field recording", importedAtMs: 1, integrity: "verified_at_import", parameterCorrections: [] },
        fftSize: 1024, hopSize: 512, window: "hann", algorithmVersion: "rf-pokedex-dsp-1", binResolutionHz: 8, spectrumOffsetsHz: [ -8, 0, 8 ], spectrumDb: [ -40, 0, -40 ], waterfall: [[ -40, 0, -40 ]], waterfallTimesSeconds: [0], peakOffsetHz: 0, peakLevelDb: 0, selectedDurationSeconds: 0.125,
      });
      return Promise.resolve(undefined);
    });
    container = document.createElement("div");
    document.body.appendChild(container);
    const appRoot = createRoot(container);
    root = appRoot;
    act(() => appRoot.render(<App />));
    const labButton = [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Laboratory"));
    await act(async () => { labButton?.click(); await Promise.resolve(); });
    expect(container.textContent).toContain("Import an I/Q recording");
    const demo = [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Open labeled demo"));
    await act(async () => { demo?.click(); await Promise.resolve(); });
    expect(container.textContent).toContain("SYNTHETIC DEMO");
    expect(container.textContent).toContain("baseband frequency offset");
    expect(container.textContent).toContain("FFT size");
    expect(container.textContent).toContain("relative dB");
    expect(container.querySelector("canvas.waterfall-canvas")).toBeTruthy();
    expect(container.querySelectorAll(".waterfall-row span")).toHaveLength(0);
  });

  it("keeps laboratory failures specific instead of showing a Journal error", async () => {
    invokeMock.mockImplementation((command) => {
      if (command === "list_lab_captures") return Promise.resolve([]);
      if (command === "open_synthetic_lab_demo") return Promise.reject("Rectangular analysis failed: FFT window validation");
      return Promise.resolve(undefined);
    });
    container = document.createElement("div");
    document.body.appendChild(container);
    const appRoot = createRoot(container);
    root = appRoot;
    act(() => appRoot.render(<App />));
    const labButton = [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Laboratory"));
    await act(async () => { labButton?.click(); await Promise.resolve(); });
    const demo = [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Open labeled demo"));
    await act(async () => { demo?.click(); await Promise.resolve(); });
    expect(container.textContent).toContain("Rectangular analysis failed: FFT window validation");
    expect(container.textContent).not.toContain("The local Journal could not be read");
  });
});

describe("durable journal", () => {
  it("loads saved real sessions and observation details through typed reads", async () => {
    invokeMock.mockImplementation((command, args) => {
      if (command === "list_journal_sessions") {
        return Promise.resolve([{
          runId: "saved-run",
          sourceKind: "rtl_433_live",
          createdAtMs: 1,
          startedAtMs: 2,
          endedAtMs: 3,
          decoderName: "rtl_433",
          decoderVersion: "25.12",
          configuredFrequencyHz: 433920000,
          maxDurationSeconds: 60,
          listeningDurationMs: 1,
          receiverSnapshot: { index: 0, name: "Receiver", usb: { manufacturer: "Test", product: "Dongle", serial: "S1", read_error: null }, identity: { quality: "unique_serial", selection_field: "usb_serial", selection_value: "S1", warning: null } },
          outcome: "ended",
          exitCode: 0,
          observationCount: 0,
          diagnostics: [],
        }]);
      }
      if (command === "get_journal_session") {
        expect((args as { runId: string }).runId).toBe("saved-run");
        return Promise.resolve({ session: { runId: "saved-run", sourceKind: "rtl_433_live", createdAtMs: 1, startedAtMs: 2, endedAtMs: 3, decoderName: "rtl_433", decoderVersion: "25.12", configuredFrequencyHz: 433920000, maxDurationSeconds: 60, listeningDurationMs: 1, receiverSnapshot: { index: 0, name: "Receiver", usb: { manufacturer: "Test", product: "Dongle", serial: "S1", read_error: null }, identity: { quality: "unique_serial", selection_field: "usb_serial", selection_value: "S1", warning: null } }, outcome: "ended", exitCode: 0, observationCount: 1, diagnostics: [] }, observations: [{ observationId: "saved-run:1", sessionId: "saved-run", lineNumber: 1, rawJson: '{"unknown":true}', fields: { unknown: true }, sourceKind: "rtl_433_live", receiptTimestampMs: 4, decoderTimestamp: null, model: null, protocol: null, configuredFrequencyHz: 433920000, reportedFrequency: null, reportedRssi: null, reportedSnr: null }] });
      }
      return Promise.resolve(undefined);
    });
    container = document.createElement("div");
    document.body.appendChild(container);
    const appRoot = createRoot(container);
    root = appRoot;
    act(() => appRoot.render(<App />));
    const journalButton = [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Journal"));
    await act(async () => { journalButton?.click(); await Promise.resolve(); });
    expect(container.textContent).toContain("Saved expeditions");
    expect(container.textContent).toContain("Dongle");
    const saved = container.querySelector<HTMLButtonElement>(".journal-session-card");
    await act(async () => { saved?.click(); await Promise.resolve(); });
    expect(container.textContent).toContain("{\"unknown\":true}");
    expect(container.textContent).toContain("saved real evidence");
  });

  it("renders persisted discoveries separately from synthetic sample material", async () => {
    invokeMock.mockImplementation((command) => {
      if (command === "list_discoveries") return Promise.resolve([{ discoveryId: "discovery-1", title: "Porch meter", note: "Watch again", evidenceLabel: "candidate", createdAtMs: 1, updatedAtMs: 2, observationCount: 2 }]);
      if (command === "get_discovery") return Promise.resolve({ discovery: { discoveryId: "discovery-1", title: "Porch meter", note: "Watch again", evidenceLabel: "candidate", createdAtMs: 1, updatedAtMs: 2, observationCount: 2 }, observations: [{ observationId: "saved-run:1", sessionId: "saved-run", lineNumber: 1, rawJson: '{"unknown":true}', fields: { unknown: true }, sourceKind: "rtl_433_live", receiptTimestampMs: 4, decoderTimestamp: null, model: "meter", protocol: null, configuredFrequencyHz: 433920000, reportedFrequency: null, reportedRssi: null, reportedSnr: null }] });
      return Promise.resolve(undefined);
    });
    container = document.createElement("div");
    document.body.appendChild(container);
    const appRoot = createRoot(container);
    root = appRoot;
    act(() => appRoot.render(<App />));
    const collectionButton = [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Collection"));
    await act(async () => { collectionButton?.click(); await Promise.resolve(); });
    expect(container.textContent).toContain("Porch meter");
    expect(collectionButton?.querySelector(".nav-count")?.textContent).toBe("1");
    expect(container.textContent).toContain("2 linked real observations");
    expect(container.textContent).toContain("Real decoder / rtl_433");
    expect(container.textContent).not.toContain("Synthetic demo");
    expect(container.textContent).not.toContain("Fictional fixture entity");
    const card = container.querySelector<HTMLButtonElement>(".discovery-card");
    await act(async () => { card?.click(); await Promise.resolve(); });
    expect(container.textContent).toContain("Real decoder / rtl_433 · curated");
    expect(container.textContent).toContain("{\"unknown\":true}");
  });

  it("uses curated discovery count instead of loaded synthetic fixture models", async () => {
    vi.useFakeTimers();
    invokeMock.mockImplementation((command) => command === "list_discoveries" ? Promise.resolve([]) : Promise.resolve(undefined));
    container = document.createElement("div");
    document.body.appendChild(container);
    const appRoot = createRoot(container);
    root = appRoot;
    act(() => appRoot.render(<App />));
    const openSample = [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Open sample expedition"));
    await act(async () => {
      openSample?.click();
      await vi.advanceTimersByTimeAsync(220);
    });
    expect(container.textContent).toContain("SYNTHETIC_TEST_SENSOR");
    const collectionButton = [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Collection"));
    await act(async () => { collectionButton?.click(); await Promise.resolve(); });
    expect(collectionButton?.querySelector(".nav-count")).toBeNull();
    expect(container.textContent).toContain("Sample Gallery");
    expect(container.textContent).toContain("SYNTHETIC DEMO");
    expect(invokeMock.mock.calls.some(([command]) => command === "create_discovery")).toBe(false);
  });

  it("creates a real discovery from selected saved evidence and closes accessibly", async () => {
    const session = { runId: "saved-run", sourceKind: "rtl_433_live", createdAtMs: 1, startedAtMs: 2, endedAtMs: 3, decoderName: "rtl_433", decoderVersion: "25.12", configuredFrequencyHz: 433920000, maxDurationSeconds: 60, listeningDurationMs: 1, receiverSnapshot: { index: 0, name: "Receiver", usb: { manufacturer: "Test", product: "Dongle", serial: "S1", read_error: null }, identity: { quality: "unique_serial", selection_field: "usb_serial", selection_value: "S1", warning: null } }, outcome: "ended", exitCode: 0, observationCount: 1, diagnostics: [] };
    const observation = { observationId: "saved-run:1", sessionId: "saved-run", lineNumber: 1, rawJson: '{"model":"meter"}', fields: { model: "meter" }, sourceKind: "rtl_433_live", receiptTimestampMs: 4, decoderTimestamp: null, model: "meter", protocol: null, configuredFrequencyHz: 433920000, reportedFrequency: null, reportedRssi: null, reportedSnr: null };
    invokeMock.mockImplementation((command) => {
      if (command === "list_journal_sessions") return Promise.resolve([session]);
      if (command === "get_journal_session") return Promise.resolve({ session, observations: [observation] });
      if (command === "create_discovery") return Promise.resolve("discovery-1");
      if (command === "list_discoveries") return Promise.resolve([]);
      return Promise.resolve(undefined);
    });
    container = document.createElement("div");
    document.body.appendChild(container);
    const appRoot = createRoot(container);
    root = appRoot;
    act(() => appRoot.render(<App />));
    const journalButton = [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Journal"));
    await act(async () => { journalButton?.click(); await Promise.resolve(); });
    const sessionButton = container.querySelector<HTMLButtonElement>(".journal-session-card");
    await act(async () => { sessionButton?.click(); await Promise.resolve(); });
    const checkbox = container.querySelector<HTMLInputElement>(".observation-select input");
    act(() => checkbox?.click());
    const curateButton = [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Curate selected evidence"));
    act(() => curateButton?.focus());
    await act(async () => { curateButton?.click(); await Promise.resolve(); });
    expect(container.querySelector('[role="dialog"]')).toBeTruthy();
    expect(document.activeElement).toBe(container.querySelector(".close-button"));
    expect(invokeMock.mock.calls.some(([command]) => command === "create_discovery")).toBe(false);
    act(() => document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true })));
    expect(container.querySelector('[role="dialog"]')).toBeNull();
    expect(document.activeElement).toBe(curateButton);
    await act(async () => { curateButton?.click(); await Promise.resolve(); });
    const saveButton = [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Save to Collection"));
    await act(async () => { saveButton?.click(); await Promise.resolve(); });
    const createCall = invokeMock.mock.calls.find(([command]) => command === "create_discovery");
    expect(createCall?.[1]).toEqual({ request: expect.objectContaining({ observationIds: ["saved-run:1"] }) });
  });
});
