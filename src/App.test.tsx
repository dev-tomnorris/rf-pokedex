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

function setInputValue(input: HTMLInputElement | HTMLTextAreaElement | null, value: string) {
  const prototype = input instanceof HTMLTextAreaElement ? HTMLTextAreaElement.prototype : HTMLInputElement.prototype;
  const setter = Object.getOwnPropertyDescriptor(prototype, "value")?.set;
  setter?.call(input, value);
  input?.dispatchEvent(new Event("input", { bubbles: true }));
}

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

  it("opens the bounded discovery survey with honest measurement language", () => {
    container = document.createElement("div");
    document.body.appendChild(container);
    const appRoot = createRoot(container);
    root = appRoot;
    act(() => appRoot.render(<App />));
    const mode = [...container.querySelectorAll("select")].find((select) => select.textContent?.includes("Explore Discovery")) as HTMLSelectElement;
    expect(mode).toBeTruthy();
    act(() => { mode.value = "survey"; mode.dispatchEvent(new Event("change", { bubbles: true })); });
    expect(container.textContent).toContain("Explore Discovery");
    expect(container.textContent).toContain("genuine I/Q windows");
    expect(container.textContent).toContain("Relative detector, not an identification");
    expect(container.textContent).toContain("Start measured survey");
  });

  it("uses one guided profile to populate editable survey controls", () => {
    container = document.createElement("div");
    document.body.appendChild(container);
    const appRoot = createRoot(container);
    root = appRoot;
    act(() => appRoot.render(<App />));
    const mode = [...container.querySelectorAll("select")].find((select) => select.textContent?.includes("Explore Discovery")) as HTMLSelectElement;
    act(() => { mode.value = "survey"; mode.dispatchEvent(new Event("change", { bubbles: true })); });
    const profile = [...container.querySelectorAll("select")].find((select) => select.textContent?.includes("FM Broadcast")) as HTMLSelectElement;
    expect(profile).toBeTruthy();
    act(() => { profile.value = "noaa_weather"; profile.dispatchEvent(new Event("change", { bubbles: true })); });
    const inputs = [...container.querySelectorAll<HTMLInputElement>(".discovery-panel input[type=number]")];
    expect(inputs[0]?.value).toBe("162400000");
    expect(inputs[1]?.value).toBe("162550000");
    act(() => setInputValue(inputs[0], "162425000"));
    expect(inputs[0]?.value).toBe("162425000");
    expect(container.textContent).toContain("Estimated sampling time");
  });

  it("keeps global exploration navigation available across survey profiles and modes", () => {
    container = document.createElement("div");
    document.body.appendChild(container);
    const appRoot = createRoot(container);
    root = appRoot;
    act(() => appRoot.render(<App />));
    const globalMode = () => container.querySelector<HTMLSelectElement>('select[aria-label="Exploration mode"]');
    const changeGlobalMode = (value: string) => act(() => { const select = globalMode(); if (!select) throw new Error("global exploration mode is missing"); select.value = value; select.dispatchEvent(new Event("change", { bubbles: true })); });
    expect(globalMode()).toBeTruthy();
    changeGlobalMode("survey");
    expect(globalMode()).toBeTruthy();
    const profile = [...container.querySelectorAll("select")].find((select) => select.textContent?.includes("FM Broadcast")) as HTMLSelectElement;
    act(() => { profile.value = "manual"; profile.dispatchEvent(new Event("change", { bubbles: true })); });
    const start = container.querySelector<HTMLInputElement>(".discovery-panel input[type=number]");
    act(() => setInputValue(start, "101000000"));
    act(() => { const current = [...container.querySelectorAll("select")].find((select) => select.textContent?.includes("1 second")) as HTMLSelectElement; current.value = "2"; current.dispatchEvent(new Event("change", { bubbles: true })); });
    changeGlobalMode("weather");
    expect(container.textContent).toContain("NOAA Weather Radio");
    expect(globalMode()).toBeTruthy();
    changeGlobalMode("wireless");
    expect(container.textContent).toContain("Live RTL-433 expedition");
    expect(globalMode()).toBeTruthy();
    changeGlobalMode("iq");
    expect(container.textContent).toContain("General-purpose raw recording");
    expect(globalMode()).toBeTruthy();
    changeGlobalMode("survey");
    expect(container.querySelector<HTMLInputElement>(".discovery-panel input[type=number]")?.value).toBe("101000000");
    expect(container.querySelectorAll('select[aria-label="Exploration mode"]')).toHaveLength(1);
    expect(invokeMock.mock.calls.some(([command]) => ["start_discovery_survey", "start_iq_capture", "start_live_expedition", "start_weather_radio"].includes(command as string))).toBe(false);
  });

  it("accepts serialized survey completion and ignores a duplicate terminal event", async () => {
    const receiver = { index: 0, name: "Nooelec XTR v5", usb: { manufacturer: "Nooelec", product: "XTR v5", serial: "00000001", read_error: null }, identity: { quality: "unique_serial", selection_field: "usb_serial", selection_value: "00000001", warning: null } };
    const plan = { engine: "rtl_sdr", profileId: "discovery_survey_cu8", profileVersion: 1, startFrequencyHz: 96000000, endFrequencyHz: 99000000, centerFrequenciesHz: [96500000], sampleRateHz: 1024000, dwellSeconds: 1, fftSize: 1024, detectorVersion: "rf-pokedex-survey-detector-1", coverageNote: "Sequential windows only" };
    const candidate = { candidateId: "candidate-1", centerFrequencyHz: 96500000, regionStartHz: 96499000, regionEndHz: 96501000, relativeLevelDb: 8.5, prominenceDb: 5, binResolutionHz: 1000, windowIndices: [0], explanation: "Measured fixture activity", limitations: ["relative level"] };
    const ended = { event: "ended", data: { runId: "survey-1", outcome: "ended", windows: [], candidates: [candidate], journalPersisted: true, diagnosticTail: ["survey complete"] } };
    const duplicateEnded = { event: "ended", data: { runId: "survey-1", outcome: "failed", windows: [], candidates: [], journalPersisted: false, diagnosticTail: ["duplicate terminal"] } };
    invokeMock.mockImplementation((command, args) => {
      if (command === "list_rtl_sdr_receivers") return Promise.resolve({ receivers: [receiver] });
      if (command === "start_discovery_survey") {
        const channel = (args as { channel?: { onmessage?: (event: unknown) => void } }).channel;
        channel?.onmessage?.({ event: "stage", data: { runId: "survey-1", stage: "preflight", message: "ready" } });
        channel?.onmessage?.({ event: "started", data: { runId: "survey-1", receiver, plan, totalWindows: 1 } });
        channel?.onmessage?.(ended);
        channel?.onmessage?.(duplicateEnded);
        return Promise.resolve("survey-1");
      }
      return Promise.resolve(undefined);
    });
    container = document.createElement("div"); document.body.appendChild(container); root = createRoot(container);
    act(() => root?.render(<App />));
    const mode = [...container.querySelectorAll("select")].find((select) => select.textContent?.includes("Explore Discovery")) as HTMLSelectElement;
    act(() => { mode.value = "survey"; mode.dispatchEvent(new Event("change", { bubbles: true })); });
    const scan = [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Scan receivers"));
    await act(async () => { scan?.click(); await Promise.resolve(); });
    const select = [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Select for expedition"));
    act(() => select?.click());
    const start = [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Start measured survey"));
    await act(async () => { start?.click(); await Promise.resolve(); });
    expect(container.textContent).toContain("completed");
    expect(container.textContent).toContain("96.500000 MHz");
    expect(container.textContent).not.toContain("duplicate terminal");
    const globalMode = container.querySelector<HTMLSelectElement>('select[aria-label="Exploration mode"]');
    expect(globalMode).toBeTruthy();
    act(() => { globalMode!.value = "weather"; globalMode!.dispatchEvent(new Event("change", { bubbles: true })); });
    expect(container.textContent).toContain("NOAA Weather Radio");
  });

  it("exposes a separate bounded I/Q capture mode and sends the selected receiver parameters", async () => {
     const receiver = { index: 0, name: "Fake receiver", usb: { manufacturer: "Test", product: "Fake", serial: "IQ-1", read_error: null }, identity: { quality: "unique_serial", selection_field: "usb_serial", selection_value: "IQ-1", warning: null } };
     invokeMock.mockImplementation((command) => command === "list_rtl_sdr_receivers" ? Promise.resolve({ receivers: [receiver] }) : command === "start_iq_capture" ? Promise.resolve("iq-run") : Promise.resolve(undefined));
    container = document.createElement("div"); document.body.appendChild(container); root = createRoot(container);
    act(() => root?.render(<App />));
    const getMode = () => [...container.querySelectorAll("select")].find((select) => select.textContent?.includes("I/Q Capture")) as HTMLSelectElement;
    const mode = getMode();
    act(() => { mode.value = "iq"; mode.dispatchEvent(new Event("change", { bubbles: true })); });
     expect(container.textContent).toContain("General-purpose raw recording");
     expect(container.textContent).toContain("Approximate sampled bandwidth");
     expect(container.textContent).toContain("1,024,000 samples/s");
     expect(container.textContent).toContain("Estimated output");
     expect(container.textContent).toContain("Start I/Q capture");
    expect(container.textContent).not.toContain("60 seconds requested");
    expect(container.textContent).not.toContain("Live RTL-433 expedition");
    expect(container.querySelector(".explore-workspace .iq-capture-panel")).toBeTruthy();
    expect(container.querySelector(".source-grid .iq-capture-panel")).toBeNull();
    const scan = [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Scan receivers"));
    await act(async () => { scan?.click(); await Promise.resolve(); });
     const select = [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Select for expedition"));
     act(() => select?.click());
     const frequency = container.querySelector<HTMLInputElement>('.iq-capture-panel input[type="number"]');
     act(() => setInputValue(frequency, "97600000"));
     const start = [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Start I/Q capture"));
    expect(start).toBeTruthy();
    await act(async () => { start?.click(); await Promise.resolve(); });
    const call = invokeMock.mock.calls.find(([command]) => command === "start_iq_capture");
     expect(call?.[1]).toEqual(expect.objectContaining({ request: expect.objectContaining({ centerFrequencyHz: 97600000, receiver, durationSeconds: 5, sampleRateHz: 1024000 }) }));
    act(() => { const currentMode = getMode(); currentMode.value = "wireless"; currentMode.dispatchEvent(new Event("change", { bubbles: true })); });
    expect(container.textContent).toContain("Live RTL-433 expedition");
    expect(container.textContent).toContain("60 seconds requested");
    act(() => { const currentMode = getMode(); currentMode.value = "weather"; currentMode.dispatchEvent(new Event("change", { bubbles: true })); });
    expect(container.textContent).toContain("NOAA Weather Radio");
    expect(container.textContent).toContain("Audio path");
     expect(container.querySelector(".iq-capture-panel")).toBeNull();
   });

  it("exposes reported manual gains and sends the selected gain contract", async () => {
    const receiver = { index: 0, name: "E4000 fixture", usb: { manufacturer: "Nooelec", product: "SMArt XTR v5", serial: "00000001", read_error: null }, identity: { quality: "unique_serial", selection_field: "usb_serial", selection_value: "00000001", warning: null }, gainCapabilities: { tuner: "E4000", supportedGainsDb: [-1, 1.5, 14], readError: null } };
    invokeMock.mockImplementation((command) => command === "list_rtl_sdr_receivers" ? Promise.resolve({ receivers: [receiver] }) : command === "start_iq_capture" ? Promise.resolve("iq-gain-run") : Promise.resolve(undefined));
    container = document.createElement("div"); document.body.appendChild(container); root = createRoot(container);
    act(() => root?.render(<App />));
    const mode = [...container.querySelectorAll("select")].find((select) => select.textContent?.includes("I/Q Capture")) as HTMLSelectElement;
    act(() => { mode.value = "iq"; mode.dispatchEvent(new Event("change", { bubbles: true })); });
    const scan = [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Scan receivers"));
    await act(async () => { scan?.click(); await Promise.resolve(); });
    const select = [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Select for expedition"));
    act(() => select?.click());
    const frequency = container.querySelector<HTMLInputElement>('.iq-capture-panel input[type="number"]');
    act(() => setInputValue(frequency, "97700000"));
    const gainMode = [...container.querySelectorAll<HTMLSelectElement>(".iq-capture-panel select")].find((select) => select.textContent?.includes("Automatic"));
    expect(gainMode?.textContent).toContain("Manual · reported values");
    act(() => { gainMode!.value = "manual"; gainMode!.dispatchEvent(new Event("change", { bubbles: true })); });
    const manualGain = container.querySelector<HTMLSelectElement>('[aria-label="Manual gain value"]');
    expect(manualGain).toBeTruthy();
    act(() => { manualGain!.value = "14"; manualGain!.dispatchEvent(new Event("change", { bubbles: true })); });
    const start = [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Start I/Q capture"));
    await act(async () => { start?.click(); await Promise.resolve(); });
    const call = invokeMock.mock.calls.find(([command]) => command === "start_iq_capture");
    expect(call?.[1]).toEqual(expect.objectContaining({ request: expect.objectContaining({ gain: { mode: "manual", gainDb: 14 } }) }));
  });

  it("shows invalid-frequency and backend-start errors, then permits retry", async () => {
    const receiver = { index: 0, name: "Fake receiver", usb: { manufacturer: "Test", product: "Fake", serial: "IQ-1", read_error: null }, identity: { quality: "unique_serial", selection_field: "usb_serial", selection_value: "IQ-1", warning: null } };
    let attempts = 0;
    invokeMock.mockImplementation((command) => {
      if (command === "list_rtl_sdr_receivers") return Promise.resolve({ receivers: [receiver] });
      if (command === "start_iq_capture") { attempts += 1; return attempts === 1 ? Promise.reject(new Error("receiver is busy")) : Promise.resolve("iq-retry"); }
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
    const frequency = container.querySelector<HTMLInputElement>('.iq-capture-panel input[type="number"]');
    const start = () => [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Start I/Q capture"));
    act(() => setInputValue(frequency, "97600000"));
    await act(async () => { start()?.click(); await Promise.resolve(); });
    expect(container.textContent).toContain("receiver is busy");
    await act(async () => { start()?.click(); await Promise.resolve(); });
    expect(attempts).toBe(2);
    expect(container.textContent).toContain("preparing");
  });

  it("shows a visible validation error for an invalid capture frequency", async () => {
    const receiver = { index: 0, name: "Fake receiver", usb: { manufacturer: "Test", product: "Fake", serial: "IQ-1", read_error: null }, identity: { quality: "unique_serial", selection_field: "usb_serial", selection_value: "IQ-1", warning: null } };
    invokeMock.mockImplementation((command) => command === "list_rtl_sdr_receivers" ? Promise.resolve({ receivers: [receiver] }) : Promise.resolve("unused"));
    container = document.createElement("div"); document.body.appendChild(container); root = createRoot(container);
    act(() => root?.render(<App />));
    const mode = [...container.querySelectorAll("select")].find((select) => select.textContent?.includes("I/Q Capture")) as HTMLSelectElement;
    act(() => { mode.value = "iq"; mode.dispatchEvent(new Event("change", { bubbles: true })); });
    const scan = [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Scan receivers"));
    await act(async () => { scan?.click(); await Promise.resolve(); });
    const select = [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Select for expedition"));
    act(() => select?.click());
    const frequency = container.querySelector<HTMLInputElement>('.iq-capture-panel input[type="number"]');
    const start = [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Start I/Q capture"));
    act(() => setInputValue(frequency, "0"));
    await act(async () => { start?.click(); await Promise.resolve(); });
    expect(container.textContent).toContain("Center frequency must be an integer");
    expect(invokeMock.mock.calls.some(([command]) => command === "start_iq_capture")).toBe(false);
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
     const frequency = container.querySelector<HTMLInputElement>('.iq-capture-panel input[type="number"]');
      act(() => setInputValue(frequency, "97600000"));
     const start = [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Start I/Q capture"));
    await act(async () => { start?.click(); await Promise.resolve(); });
     expect(container.textContent).toContain("completed");
     expect(container.textContent?.match(/native complete/g)?.length).toBe(1);
     expect(container.textContent).toContain("View in Journal");
     expect(container.textContent).toContain("Analyze in Laboratory");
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
     const frequency = container.querySelector<HTMLInputElement>('.iq-capture-panel input[type="number"]');
      act(() => setInputValue(frequency, "97600000"));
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
     const frequency = container.querySelector<HTMLInputElement>('.iq-capture-panel input[type="number"]');
      act(() => setInputValue(frequency, "97600000"));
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
    expect(container.querySelectorAll(".live-field select:disabled")).toHaveLength(4);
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

  it("renders reopened survey sessions as measured spectrum evidence", async () => {
    const session = { runId: "survey-run", sourceKind: "rf_survey_live", createdAtMs: 1, startedAtMs: 2, endedAtMs: 3, decoderName: "rtl_sdr", decoderVersion: null, configuredFrequencyHz: 96000000, surveyStartFrequencyHz: 96000000, surveyEndFrequencyHz: 99000000, maxDurationSeconds: 3, listeningDurationMs: 3000, receiverSnapshot: { index: 0, name: "Receiver", usb: { manufacturer: "Test", product: "Dongle", serial: "S1", read_error: null }, identity: { quality: "unique_serial", selection_field: "usb_serial", selection_value: "S1", warning: null } }, outcome: "ended", exitCode: 0, observationCount: 0, diagnostics: [], effectivePlan: { frequenciesHz: [96500000], coverageKind: "sequential_survey" } };
    invokeMock.mockImplementation((command) => command === "list_journal_sessions" ? Promise.resolve([session]) : command === "get_journal_session" ? Promise.resolve({ session, observations: [], surveyWindows: [{ windowIndex: 0 }], surveyCandidates: [{ candidateId: "candidate-1", centerFrequencyHz: 96718000, regionStartHz: 96717000, regionEndHz: 96719000, relativeLevelDb: 8, prominenceDb: 5, windowIndices: [0], explanation: "Measured activity", limitations: ["relative"] }] }) : Promise.resolve(undefined));
    container = document.createElement("div");
    document.body.appendChild(container);
    const appRoot = createRoot(container);
    root = appRoot;
    act(() => appRoot.render(<App />));
    const journalButton = [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Journal"));
    await act(async () => { journalButton?.click(); await Promise.resolve(); });
    expect(container.textContent).toContain("RTL-SDR spectrum survey");
    const sessionButton = container.querySelector<HTMLButtonElement>(".journal-session-card");
    await act(async () => { sessionButton?.click(); await Promise.resolve(); });
    expect(container.textContent).toContain("Measured activity is not an identification");
    expect(container.textContent).toContain("Completed windows");
    expect(container.textContent).toContain("Candidates");
    expect(container.textContent).toContain("96.718000 MHz");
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

describe("research investigations workspace", () => {
  const investigation = {
    investigationId: "investigation-97",
    title: "Activity near 97.7 MHz",
    description: null,
    frequencyHz: 97700000,
    rangeStartHz: null,
    rangeEndHz: null,
    identityStatus: "unknown",
    archived: false,
    createdAtMs: 1,
    updatedAtMs: 2,
    entryCount: 0,
    evidenceCount: 0,
  };
  const emptyDetail = { investigation, entries: [], evidence: [], fieldGuideVersion: "field-guide-1", fieldGuide: [{ ruleId: "empty", title: "Should not render without evidence", measured: "fabricated", maySuggest: "fabricated", unknown: "unknown", nextExperiment: "repeat" }] };

  function renderResearch() {
    container = document.createElement("div");
    document.body.appendChild(container);
    const appRoot = createRoot(container);
    root = appRoot;
    act(() => appRoot.render(<App />));
  }

  it("orders the workflow navigation and creates an investigation from the visible form", async () => {
    invokeMock.mockImplementation((command) => {
      if (command === "list_investigations") return Promise.resolve([]);
      if (command === "list_collection_specimens") return Promise.resolve([]);
      if (command === "list_investigation_evidence") return Promise.resolve([]);
      if (command === "create_investigation") return Promise.resolve("investigation-new");
      if (command === "get_investigation") return Promise.resolve(emptyDetail);
      return Promise.resolve(undefined);
    });
    renderResearch();
    const navLabels = [...container.querySelectorAll("nav[aria-label='Primary navigation'] button")].map((button) => button.textContent?.replace(/\d+$/, "").replace(/\s+/g, " ").trim());
    expect(navLabels.slice(0, 5)).toEqual(["⌁Explore", "⌬Laboratory", "✎Investigations", "✦Collection", "▤Journal"]);
    await act(async () => { [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Investigations"))?.click(); await Promise.resolve(); });
    await act(async () => { [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("New investigation"))?.click(); await Promise.resolve(); });
    expect(container.querySelector('[role="dialog"]')).toBeTruthy();
    const title = container.querySelector<HTMLInputElement>('[role="dialog"] input');
    act(() => setInputValue(title, "Activity near 433.92 MHz"));
    await act(async () => { ([...container.querySelectorAll('[role="dialog"] button')].find((button) => button.textContent?.includes("Save investigation")) as HTMLButtonElement | undefined)?.click(); await Promise.resolve(); });
    expect(invokeMock.mock.calls.some(([command, args]) => command === "create_investigation" && (args as { request: { title: string } }).request.title === "Activity near 433.92 MHz")).toBe(true);
  });

  it("keeps the empty Field Guide honest and uses a searchable deduplicating evidence picker", async () => {
    const candidate = { sourceType: "survey_candidate", sourceId: "candidate-97", title: "Measured candidate near 97.700000 MHz", recordedAtMs: 1000, frequencyHz: 97700000, rangeStartHz: 97700000, rangeEndHz: 97710000, summary: "Relative prominence 8.0 dB; uncalibrated survey evidence.", quality: "rf_survey_live", available: true };
    const capture = { sourceType: "lab_capture", sourceId: "iq-97", title: "97.7 MHz evening capture", recordedAtMs: 2000, frequencyHz: 97700000, rangeStartHz: null, rangeEndHz: null, summary: "imported; verified_at_import", quality: "verified_at_import", available: true };
    const synthetic = { sourceType: "lab_capture", sourceId: "synthetic-demo", title: "Synthetic demo", recordedAtMs: 3000, frequencyHz: 97700000, rangeStartHz: null, rangeEndHz: null, summary: "generated_synthetic_fixture", quality: "generated_synthetic_fixture", available: false };
    invokeMock.mockImplementation((command) => {
      if (command === "list_investigations") return Promise.resolve([investigation]);
      if (command === "list_collection_specimens") return Promise.resolve([]);
      if (command === "list_investigation_evidence") return Promise.resolve([candidate, capture, synthetic]);
      if (command === "get_investigation") return Promise.resolve(emptyDetail);
      if (command === "link_investigation_evidence") return Promise.resolve(undefined);
      return Promise.resolve(undefined);
    });
    renderResearch();
    await act(async () => { [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Investigations"))?.click(); await Promise.resolve(); });
    await act(async () => { ([...container.querySelectorAll(".journal-session-card")].find((button) => button.textContent?.includes("Activity near 97.7")) as HTMLButtonElement | undefined)?.click(); await Promise.resolve(); });
    expect(container.textContent).toContain("Attach authentic evidence to ground this guide.");
    expect(container.textContent).not.toContain("Should not render without evidence");
    await act(async () => { [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Attach evidence"))?.click(); await Promise.resolve(); });
    const picker = container.querySelector('[role="dialog"]');
    expect(picker?.textContent).toContain("97.7 MHz evening capture");
    expect(picker?.textContent).not.toContain("Synthetic demo");
    const search = picker?.querySelector<HTMLInputElement>('input[placeholder*="97.7"]');
    act(() => setInputValue(search ?? null, "97.7"));
    expect(picker?.textContent).toContain("Measured candidate near 97.700000 MHz");
    const checkbox = picker?.querySelector<HTMLInputElement>('.picker-result input[type="checkbox"]');
    await act(async () => { checkbox?.click(); checkbox?.click(); });
    expect((picker?.querySelector('.picker-footer')?.textContent ?? "")).toContain("0 selected");
    await act(async () => { checkbox?.click(); [...picker?.querySelectorAll("button") ?? []].find((button) => button.textContent?.includes("Attach selected"))?.click(); await Promise.resolve(); });
    expect(invokeMock.mock.calls.some(([command, args]) => command === "link_investigation_evidence" && (args as { evidence: unknown[] }).evidence.length === 1)).toBe(true);
  });

  it("renders the typed research summary with cited findings and source navigation", async () => {
    const candidate = { sourceType: "survey_candidate", sourceId: "candidate-97", title: "Measured candidate", recordedAtMs: 1000, frequencyHz: 97700000, rangeStartHz: 97700000, rangeEndHz: 97710000, summary: "Relative prominence 8.0 dB", quality: "rf_survey_live", available: true, surveyRunId: "survey-run-97", prominenceDb: 8, observedPassCount: 3 };
    const capture = { sourceType: "lab_capture", sourceId: "capture-97", title: "Verified capture", recordedAtMs: 2000, frequencyHz: 97700000, rangeStartHz: null, rangeEndHz: null, summary: "cu8; verified_at_import", quality: "verified_at_import", available: true };
    const linked = { ...emptyDetail, evidence: [candidate, capture], researchSummary: { summaryVersion: "research-summary-1", availableEvidenceCount: 2, unavailableEvidenceCount: 0, measuredFacts: [{ itemId: "candidate:candidate-97", title: "Measured survey candidate", statement: "A bounded survey stored measured activity near 97.700000 MHz in 97.700000–97.710000 MHz. The detector recorded 8.0 dB relative prominence.", citations: [{ sourceType: "survey_candidate", sourceId: "candidate-97", sourceTitle: "Measured candidate", available: true, field: "prominenceDb" }], fields: ["frequencyHz", "prominenceDb"], ruleId: null, reason: null }], interpretations: [{ itemId: "capture-replay", title: "A capture preserves samples, not an interpretation", statement: "Verified I/Q samples can support a Laboratory replay.", citations: [{ sourceType: "lab_capture", sourceId: "capture-97", sourceTitle: "Verified capture", available: true, field: "captureId" }], fields: ["quality"], ruleId: "capture-quality", reason: null }], unknowns: [{ itemId: "identity-unknown", title: "Physical identity remains unknown", statement: "The linked measurements do not establish a station, device, modulation, location, or unique physical transmitter.", citations: [{ sourceType: "survey_candidate", sourceId: "candidate-97", sourceTitle: "Measured candidate", available: true, field: "linked evidence" }], fields: ["sourceId"], ruleId: null, reason: "unsupported_identity_inference" }], conflicts: [], recommendations: [{ recommendationId: "focused-iq-capture", title: "Preserve a focused sample", question: "Does a deliberate recording preserve a repeatable feature?", statement: "Use the existing bounded I/Q capture flow.", destination: "Explore → I/Q Capture → Laboratory", citations: [{ sourceType: "survey_candidate", sourceId: "candidate-97", sourceTitle: "Measured candidate", available: true, field: "candidate frequency" }] }] } };
    invokeMock.mockImplementation((command) => {
      if (command === "list_investigations") return Promise.resolve([investigation]);
      if (command === "list_collection_specimens") return Promise.resolve([]);
      if (command === "list_investigation_evidence") return Promise.resolve([]);
      const humanLinked = { ...linked, entries: [{ entryId: "note-97", investigationId: "investigation-97", entryType: "observation", body: "Human listener reported hearing audio near this activity.", hypothesisStatus: null, createdAtMs: 20, editedAtMs: null }] };
      if (command === "get_investigation") return Promise.resolve(humanLinked);
      if (command === "list_lab_captures") return Promise.resolve([]);
      return Promise.resolve(undefined);
    });
    renderResearch();
    await act(async () => { [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Investigations"))?.click(); await Promise.resolve(); });
    await act(async () => { container.querySelector<HTMLButtonElement>(".journal-session-card")?.click(); await Promise.resolve(); });
    expect(container.querySelector('[data-testid="investigation-glance"]')).toBeTruthy();
    expect(container.textContent).toContain("Investigation at a glance");
    expect(container.textContent).toContain("Human-authored observation");
    expect(container.textContent).toContain("Software does not verify this statement.");
    expect(container.textContent).toContain("Measured facts");
    expect(container.textContent).toContain("8.0 dB relative prominence");
    expect(container.textContent).toContain("Physical identity remains unknown");
    expect(container.textContent).toContain("Preserve a focused sample");
    expect(container.querySelectorAll("details.summary-item").length).toBeGreaterThan(0);
    await act(async () => { [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Open Verified capture"))?.click(); await Promise.resolve(); });
    expect(invokeMock.mock.calls.some(([command]) => command === "list_lab_captures")).toBe(true);
  });

  it("shows honest glance fallback when linked evidence is unavailable or incomplete", async () => {
    const missing = { ...emptyDetail, evidence: [{ sourceType: "lab_capture", sourceId: "missing-capture", title: "Unavailable capture", recordedAtMs: null, frequencyHz: null, rangeStartHz: null, rangeEndHz: null, summary: "original record unavailable", quality: "unavailable", available: false }], researchSummary: { summaryVersion: "research-summary-1", availableEvidenceCount: 0, unavailableEvidenceCount: 1, measuredFacts: [], interpretations: [], unknowns: [{ itemId: "unavailable:lab_capture:missing-capture", title: "Linked source is unavailable", statement: "The linked lab_capture record is unavailable; no replacement evidence was created.", citations: [{ sourceType: "lab_capture", sourceId: "missing-capture", sourceTitle: "Unavailable capture", available: false, field: null }], fields: ["sourceId"], ruleId: null, reason: "unavailable_source" }], conflicts: [], recommendations: [] } };
    invokeMock.mockImplementation((command) => {
      if (command === "list_investigations") return Promise.resolve([investigation]);
      if (command === "list_collection_specimens") return Promise.resolve([]);
      if (command === "list_investigation_evidence") return Promise.resolve([]);
      if (command === "get_investigation") return Promise.resolve(missing);
      return Promise.resolve(undefined);
    });
    renderResearch();
    await act(async () => { [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Investigations"))?.click(); await Promise.resolve(); });
    await act(async () => { container.querySelector<HTMLButtonElement>(".journal-session-card")?.click(); await Promise.resolve(); });
    expect(container.textContent).toContain("No available measured values are present");
    expect(container.textContent).toContain("Linked source is unavailable");
    expect(container.textContent).toContain("unavailable links");
  });

  it("renders chronological entries and only exposes curation after authentic evidence is linked", async () => {
    const linked = { ...emptyDetail, evidence: [{ sourceType: "lab_capture", sourceId: "iq-real", title: "Verified capture", recordedAtMs: 10, frequencyHz: 433920000, rangeStartHz: null, rangeEndHz: null, summary: "imported; verified_at_import", quality: "verified_at_import", available: true }], fieldGuide: [{ ruleId: "real", title: "Capture preserves samples", measured: "real bytes", maySuggest: "inspect", unknown: "identity unknown", nextExperiment: "repeat" }] };
    invokeMock.mockImplementation((command) => {
      if (command === "list_investigations") return Promise.resolve([investigation]);
      if (command === "list_collection_specimens") return Promise.resolve([]);
      if (command === "list_investigation_evidence") return Promise.resolve([]);
      if (command === "get_investigation") return Promise.resolve(linked);
      if (command === "add_research_entry") return Promise.resolve("entry-1");
      if (command === "create_collection_specimen") return Promise.resolve("specimen-1");
      return Promise.resolve(undefined);
    });
    renderResearch();
    await act(async () => { [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Investigations"))?.click(); await Promise.resolve(); });
    await act(async () => { container.querySelector<HTMLButtonElement>(".journal-session-card")?.click(); await Promise.resolve(); });
    expect(container.textContent).toContain("Review for Collection");
    expect(container.textContent).toContain("Capture preserves samples");
    const selects = container.querySelectorAll(".research-entry-form select");
    act(() => { (selects[0] as HTMLSelectElement).value = "hypothesis"; selects[0].dispatchEvent(new Event("change", { bubbles: true })); });
    const textarea = container.querySelector<HTMLTextAreaElement>(".research-entry-form textarea");
    act(() => setInputValue(textarea, "Possible recurring activity"));
    await act(async () => { [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Add timestamped entry"))?.click(); await Promise.resolve(); });
    expect(invokeMock.mock.calls.some(([command]) => command === "add_research_entry")).toBe(true);
    await act(async () => { [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Review for Collection"))?.click(); await Promise.resolve(); });
    const specimenInput = container.querySelector<HTMLInputElement>('.curation-section input');
    act(() => setInputValue(specimenInput, "Evening band activity"));
    await act(async () => { [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Save specimen"))?.click(); await Promise.resolve(); });
    expect(invokeMock.mock.calls.some(([command]) => command === "create_collection_specimen")).toBe(true);
    expect(container.textContent).toContain("View in Collection");
  });

  it("reviews and persists a guided experiment plan without starting acquisition", async () => {
    const linked = { ...emptyDetail, researchSummary: { summaryVersion: "research-summary-1", availableEvidenceCount: 0, unavailableEvidenceCount: 0, measuredFacts: [], interpretations: [], unknowns: [], conflicts: [], recommendations: [{ recommendationId: "focused-iq-capture", title: "Preserve a focused sample", question: "Does a deliberate recording preserve a repeatable feature?", statement: "A focused capture can support later Laboratory inspection.", destination: "Explore -> I/Q Capture -> Laboratory", citations: [] }] }, experiments: [] };
    invokeMock.mockImplementation((command) => {
      if (command === "list_investigations") return Promise.resolve([investigation]);
      if (command === "list_collection_specimens") return Promise.resolve([]);
      if (command === "list_investigation_evidence") return Promise.resolve([]);
      if (command === "get_investigation") return Promise.resolve(linked);
      if (command === "create_experiment") return Promise.resolve("experiment-1");
      return Promise.resolve(undefined);
    });
    renderResearch();
    await act(async () => { [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Investigations"))?.click(); await Promise.resolve(); });
    await act(async () => { container.querySelector<HTMLButtonElement>(".journal-session-card")?.click(); await Promise.resolve(); });
    expect(container.textContent).toContain("APPLICATION SUGGESTION");
    await act(async () => { [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Review and plan"))?.click(); await Promise.resolve(); });
    const dialog = container.querySelector('[aria-labelledby="experiment-plan-title"]');
    expect(dialog?.textContent).toContain("This is a user-reviewed plan");
    expect(dialog?.querySelector<HTMLTextAreaElement>("textarea")?.value).toContain("Does a deliberate recording");
    await act(async () => { [...dialog?.querySelectorAll("button") ?? []].find((button) => button.textContent?.includes("Save reviewed plan"))?.click(); await Promise.resolve(); });
    expect(invokeMock.mock.calls.some(([command, args]) => command === "create_experiment" && (args as { investigationId: string; request: { templateId: string; templateVersion: number } }).investigationId === "investigation-97" && (args as { request: { templateId: string; templateVersion: number } }).request.templateId === "focused-iq-capture")).toBe(true);
  });

  it("shows persisted experiment status and warns when completion has no evidence", async () => {
    const experiment = { experimentId: "experiment-1", investigationId: "investigation-97", templateId: "repeat-bounded-survey", templateVersion: 1, question: "Does activity recur?", purpose: "Reduce uncertainty", method: "Review bounded visits", expectedObservations: "Differences are possible", limitations: "No identity inference", notes: "", plannedSettings: {}, status: "in_progress", createdAtMs: 1, updatedAtMs: 2, startedAtMs: 2, endedAtMs: null, evidence: [], history: [{ historyId: 1, eventType: "created", fromStatus: null, toStatus: "planned", note: null, createdAtMs: 1 }], outcome: null };
    const linked = { ...emptyDetail, researchSummary: { summaryVersion: "research-summary-1", availableEvidenceCount: 0, unavailableEvidenceCount: 0, measuredFacts: [], interpretations: [], unknowns: [], conflicts: [], recommendations: [] }, experiments: [experiment] };
    invokeMock.mockImplementation((command) => {
      if (command === "list_investigations") return Promise.resolve([investigation]);
      if (command === "list_collection_specimens") return Promise.resolve([]);
      if (command === "list_investigation_evidence") return Promise.resolve([]);
      if (command === "get_investigation") return Promise.resolve(linked);
      return Promise.resolve(undefined);
    });
    renderResearch();
    await act(async () => { [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Investigations"))?.click(); await Promise.resolve(); });
    await act(async () => { container.querySelector<HTMLButtonElement>(".journal-session-card")?.click(); await Promise.resolve(); });
    expect(container.textContent).toContain("in progress");
    await act(async () => { [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Record outcome"))?.click(); await Promise.resolve(); });
    const dialog = container.querySelector('[aria-labelledby="experiment-outcome-title"]');
    const text = dialog?.querySelector<HTMLTextAreaElement>("textarea");
    act(() => setInputValue(text ?? null, "Completed by review only; no intended RF observation was confirmed."));
    await act(async () => { [...dialog?.querySelectorAll("button") ?? []].find((button) => button.textContent?.includes("Save outcome"))?.click(); await Promise.resolve(); });
    expect(invokeMock.mock.calls.some(([command, args]) => command === "record_experiment_outcome" && (args as { request: { evidenceState: string; status: string } }).request.status === "completed" && (args as { request: { evidenceState: string } }).request.evidenceState === "none")).toBe(true);
  });

  it("selects authentic baseline and follow-up records without implying identity", async () => {
    const experiment = { experimentId: "experiment-compare", investigationId: "investigation-97", templateId: "before-after-review", templateVersion: 1, question: "Did the measured properties change?", purpose: "Compare two saved records", method: "Review compatible stored fields", expectedObservations: "Some metadata may differ", limitations: "No transmitter identity", notes: "", plannedSettings: {}, status: "planned", createdAtMs: 1, updatedAtMs: 2, startedAtMs: null, endedAtMs: null, evidence: [], history: [], outcome: null, comparisons: [] };
    const baseline = { sourceType: "lab_capture", sourceId: "capture-a", title: "Baseline capture", recordedAtMs: 1, frequencyHz: 97700000, rangeStartHz: null, rangeEndHz: null, summary: "cu8; verified_at_import", quality: "verified_at_import", available: true };
    const followUp = { ...baseline, sourceId: "capture-b", title: "Follow-up capture", recordedAtMs: 2 };
    invokeMock.mockImplementation((command) => {
      if (command === "list_investigations") return Promise.resolve([investigation]);
      if (command === "list_collection_specimens") return Promise.resolve([]);
      if (command === "list_investigation_evidence") return Promise.resolve([baseline, followUp]);
      if (command === "get_investigation") return Promise.resolve({ ...emptyDetail, experiments: [experiment] });
      if (command === "create_experiment_comparison") return Promise.resolve({ comparisonId: "comparison-1", experimentId: experiment.experimentId, baseline: { role: "baseline", sourceType: "lab_capture", sourceId: "capture-a", available: true }, followUp: { role: "follow_up", sourceType: "lab_capture", sourceId: "capture-b", available: true }, assessment: "limited", values: [], limitations: ["No durable FFT"], recommendations: ["Repeat with matching settings"], algorithmVersion: "rf-pokedex-evidence-comparison-1", createdAtMs: 3, learning: null });
      return Promise.resolve(undefined);
    });
    renderResearch();
    await act(async () => { [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Investigations"))?.click(); await Promise.resolve(); });
    await act(async () => { container.querySelector<HTMLButtonElement>(".journal-session-card")?.click(); await Promise.resolve(); });
    expect(container.textContent).toContain("Compare selected records");
    const baselineSelect = container.querySelector<HTMLSelectElement>('select[aria-label="Baseline evidence"]');
    const followUpSelect = container.querySelector<HTMLSelectElement>('select[aria-label="Follow-up evidence"]');
    expect(baselineSelect?.textContent).toContain("I/Q capture · 97.700 MHz");
    expect(baselineSelect?.textContent).toMatch(/1969|1970/);
    act(() => { if (baselineSelect && followUpSelect) { baselineSelect.value = "lab_capture:capture-a"; baselineSelect.dispatchEvent(new Event("change", { bubbles: true })); followUpSelect.value = "lab_capture:capture-b"; followUpSelect.dispatchEvent(new Event("change", { bubbles: true })); } });
    await act(async () => { ([...container.querySelectorAll(".comparison-workspace button")].find((button) => button.textContent?.includes("Save comparison")) as HTMLButtonElement | undefined)?.click(); await Promise.resolve(); });
    expect(invokeMock.mock.calls.some(([command, args]) => command === "create_experiment_comparison" && (args as { request: { baseline: { sourceId: string }; followUp: { sourceId: string } } }).request.baseline.sourceId === "capture-a" && (args as { request: { followUp: { sourceId: string } } }).request.followUp.sourceId === "capture-b")).toBe(true);
  });

  it("filters comparison evidence and keeps metadata separate from signal measurement", async () => {
    const experiment = { experimentId: "experiment-compare", investigationId: "investigation-97", templateId: "before-after-review", templateVersion: 1, question: "Does the feature recur?", purpose: "Compare saved records", method: "Review compatible fields", expectedObservations: "Metadata may differ", limitations: "No identity inference", notes: "", plannedSettings: {}, status: "planned", createdAtMs: 1, updatedAtMs: 2, startedAtMs: null, endedAtMs: null, evidence: [{ role: "input", sourceType: "lab_capture", sourceId: "capture-a", available: true }], history: [], outcome: null, comparisons: [{ comparisonId: "comparison-1", experimentId: "experiment-compare", baseline: { role: "baseline", sourceType: "lab_capture", sourceId: "capture-a", available: true }, followUp: { role: "follow_up", sourceType: "lab_capture", sourceId: "capture-b", available: true }, assessment: "comparable", values: [{ property: "center_frequency_hz", label: "Center frequency", baseline: "97700000.000000 Hz", followUp: "97700000.000000 Hz", difference: 0, unit: "Hz", interpretation: "Metadata only", comparable: true }, { property: "sample_rate_hz", label: "Sample rate", baseline: "1024000.000000 Hz", followUp: "1024000.000000 Hz", difference: 0, unit: "Hz", interpretation: "Metadata only", comparable: true }, { property: "duration_seconds", label: "Recording duration", baseline: "1.000000 s", followUp: "1.000000 s", difference: 0, unit: "s", interpretation: "Metadata only", comparable: true }], limitations: ["No durable FFT"], recommendations: ["Repeat with matching settings"], algorithmVersion: "rf-pokedex-evidence-comparison-1", createdAtMs: 3, learning: null }] };
    const baseline = { sourceType: "lab_capture", sourceId: "capture-a", title: "Evening capture", recordedAtMs: 1, frequencyHz: 97700000, rangeStartHz: null, rangeEndHz: null, summary: "cu8; verified_at_import", quality: "verified_at_import", available: true, captureDatatype: "cu8", captureSampleRateHz: 1024000, captureDurationSeconds: 1 };
    const followUp = { ...baseline, sourceId: "capture-b", title: "Morning capture", recordedAtMs: 2 };
    const other = { ...baseline, sourceId: "capture-other", title: "Unrelated capture", recordedAtMs: 3, frequencyHz: 144800000 };
    invokeMock.mockImplementation((command) => {
      if (command === "list_investigations") return Promise.resolve([investigation]);
      if (command === "list_collection_specimens") return Promise.resolve([]);
      if (command === "list_investigation_evidence") return Promise.resolve([baseline, followUp, other]);
      if (command === "get_investigation") return Promise.resolve({ ...emptyDetail, evidence: [baseline, followUp], experiments: [experiment] });
      return Promise.resolve(undefined);
    });
    renderResearch();
    await act(async () => { [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Investigations"))?.click(); await Promise.resolve(); });
    await act(async () => { container.querySelector<HTMLButtonElement>(".journal-session-card")?.click(); await Promise.resolve(); });
    expect(container.textContent).toContain("Metadata compatibility: comparable");
    expect(container.textContent).toContain("Not evaluated:");
    expect(container.textContent).toContain("1.024 MS/s");
    expect(container.textContent).toContain("1 s");
    const search = container.querySelector<HTMLInputElement>('.comparison-search input');
    act(() => setInputValue(search, "unrelated"));
    expect(container.querySelector('select[aria-label="Baseline evidence"]')?.textContent).toContain("Unrelated capture");
    expect(container.querySelector('select[aria-label="Baseline evidence"]')?.textContent).not.toContain("Evening capture");
  });

  it("saves, cancels, and edits inline human learning without prompts", async () => {
    const comparison = { comparisonId: "comparison-1", experimentId: "experiment-compare", baseline: { role: "baseline", sourceType: "lab_capture", sourceId: "capture-a", available: true }, followUp: { role: "follow_up", sourceType: "lab_capture", sourceId: "capture-b", available: true }, assessment: "limited", values: [], limitations: ["No durable FFT"], recommendations: ["Repeat with matching settings"], algorithmVersion: "rf-pokedex-evidence-comparison-1", createdAtMs: 3, learning: null };
    const experiment = { experimentId: "experiment-compare", investigationId: "investigation-97", templateId: "before-after-review", templateVersion: 1, question: "Does the feature recur?", purpose: "Compare saved records", method: "Review compatible fields", expectedObservations: "Metadata may differ", limitations: "No identity inference", notes: "", plannedSettings: {}, status: "planned", createdAtMs: 1, updatedAtMs: 2, startedAtMs: null, endedAtMs: null, evidence: [], history: [], outcome: null, comparisons: [comparison] };
    const evidence = { sourceType: "lab_capture", sourceId: "capture-a", title: "Evening capture", recordedAtMs: 1, frequencyHz: 97700000, rangeStartHz: null, rangeEndHz: null, summary: "verified", quality: "verified_at_import", available: true };
    const followUp = { ...evidence, sourceId: "capture-b", title: "Morning capture", recordedAtMs: 2 };
    invokeMock.mockImplementation((command) => {
      if (command === "list_investigations") return Promise.resolve([investigation]);
      if (command === "list_collection_specimens") return Promise.resolve([]);
      if (command === "list_investigation_evidence") return Promise.resolve([evidence, followUp]);
      if (command === "get_investigation") return Promise.resolve({ ...emptyDetail, evidence: [evidence, followUp], experiments: [experiment] });
      if (command === "save_experiment_learning") return Promise.resolve(undefined);
      return Promise.resolve(undefined);
    });
    renderResearch();
    await act(async () => { [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Investigations"))?.click(); await Promise.resolve(); });
    await act(async () => { container.querySelector<HTMLButtonElement>(".journal-session-card")?.click(); await Promise.resolve(); });
    await act(async () => { [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Record learning"))?.click(); await Promise.resolve(); });
    expect(container.textContent).toContain("Record what was learned");
    const form = container.querySelector(".comparison-learning-form");
    const fields = form?.querySelectorAll("textarea");
    act(() => { setInputValue(fields?.[0] ?? null, "The metadata changed, but the signal question remains unresolved."); setInputValue(fields?.[1] ?? null, "Repeat with a durable FFT result."); });
    await act(async () => { [...form?.querySelectorAll("button") ?? []].find((button) => button.textContent?.includes("Cancel"))?.click(); await Promise.resolve(); });
    expect(container.textContent).not.toContain("Record what was learned");
    await act(async () => { [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Record learning"))?.click(); await Promise.resolve(); });
    const editForm = container.querySelector(".comparison-learning-form");
    const editFields = editForm?.querySelectorAll("textarea");
    act(() => { setInputValue(editFields?.[0] ?? null, "The metadata changed, but the signal question remains unresolved."); setInputValue(editFields?.[1] ?? null, "Repeat with a durable FFT result."); });
    await act(async () => { [...editForm?.querySelectorAll("button") ?? []].find((button) => button.textContent?.includes("Save learning"))?.click(); await Promise.resolve(); });
    expect(invokeMock.mock.calls.some(([command, args]) => command === "save_experiment_learning" && (args as { comparisonId: string }).comparisonId === "comparison-1")).toBe(true);
  });

  it("renders research specimens as compact human-named cards and opens their investigation", async () => {
    const specimen = { specimenId: "specimen-97", name: "Evening band activity", identityStatus: "unidentified", notes: "Curated from investigation Activity near 97.7 MHz.", classification: null, investigationId: "investigation-97", createdAtMs: 3, updatedAtMs: 4, evidenceCount: 4 };
    invokeMock.mockImplementation((command) => {
      if (command === "list_investigations") return Promise.resolve([investigation]);
      if (command === "list_collection_specimens") return Promise.resolve([specimen]);
      if (command === "list_discoveries") return Promise.resolve([]);
      if (command === "get_investigation") return Promise.resolve({ ...emptyDetail, fieldGuideVersion: "field-guide-2", evidence: [{ sourceType: "survey_candidate", sourceId: "candidate-97", title: "Measured candidate", recordedAtMs: 10, frequencyHz: 97700000, rangeStartHz: 97700000, rangeEndHz: 97710000, summary: "Relative prominence 8.0 dB", quality: "rf_survey_live", available: true, prominenceDb: 8, observedPassCount: 3 }, { sourceType: "lab_capture", sourceId: "iq-97", title: "Verified I/Q capture", recordedAtMs: 11, frequencyHz: 97700000, rangeStartHz: null, rangeEndHz: null, summary: "cu8; verified_at_import", quality: "verified_at_import", available: true, captureDatatype: "cu8", captureSampleRateHz: 1024000, captureDurationSeconds: 1 }], fieldGuide: [{ ruleId: "energy-relative", title: "Relative prominence", measured: "8.0 dB", maySuggest: "closer look", unknown: "identity unknown", nextExperiment: "repeat" }] });
      return Promise.resolve(undefined);
    });
    renderResearch();
    await act(async () => { [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Collection"))?.click(); await Promise.resolve(); });
    expect(container.querySelector(".specimen-card h2")?.textContent).toBe("Evening band activity");
    expect(container.textContent).toContain("unidentified");
    expect(container.textContent).toContain("97.700 MHz");
    expect(container.textContent).toContain("4 authentic references");
    expect(container.textContent).toContain("Specimen ID · specimen-97");
    expect(container.textContent).not.toContain("The collection is waiting");
    await act(async () => { [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Open investigation"))?.click(); await Promise.resolve(); });
    expect(container.textContent).toContain("FIELD GUIDE · field-guide-2");
    expect(container.textContent).toContain("Relative prominence");
    expect(container.textContent).toContain("8.0 dB");
    expect(container.textContent).toContain("Already in Collection as “Evening band activity”");
    expect(container.textContent).toContain("View in Collection");
  });

  it("opens a survey candidate card in its originating Journal session by keyboard", async () => {
    const surveyEvidence = { sourceType: "survey_candidate", sourceId: "candidate-97", title: "Measured candidate", recordedAtMs: 10, frequencyHz: 97700000, rangeStartHz: 97700000, rangeEndHz: 97710000, summary: "Relative prominence 8.0 dB", quality: "rf_survey_live", available: true, surveyRunId: "survey-run-97" };
    const surveySession = { runId: "survey-run-97", sourceKind: "rf_survey_live", createdAtMs: 1, startedAtMs: 2, endedAtMs: 3, decoderName: "rtl_sdr", decoderVersion: null, configuredFrequencyHz: 97700000, surveyStartFrequencyHz: 97700000, surveyEndFrequencyHz: 97710000, maxDurationSeconds: 4, listeningDurationMs: 4000, receiverSnapshot: {}, outcome: "ended", exitCode: 0, observationCount: 0, diagnostics: [], surveyWindows: [], surveyCandidates: [] };
    const linked = { ...emptyDetail, evidence: [surveyEvidence], fieldGuideVersion: "field-guide-2", fieldGuide: [] };
    invokeMock.mockImplementation((command) => {
      if (command === "list_investigations") return Promise.resolve([investigation]);
      if (command === "list_collection_specimens") return Promise.resolve([]);
      if (command === "list_investigation_evidence") return Promise.resolve([]);
      if (command === "get_investigation") return Promise.resolve(linked);
      if (command === "list_journal_sessions") return Promise.resolve([]);
      if (command === "get_journal_session") return Promise.resolve({ session: surveySession, observations: [], surveyWindows: [], surveyCandidates: [] });
      return Promise.resolve(undefined);
    });
    renderResearch();
    await act(async () => { [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Investigations"))?.click(); await Promise.resolve(); });
    await act(async () => { container.querySelector<HTMLButtonElement>(".journal-session-card")?.click(); await Promise.resolve(); });
    const card = container.querySelector<HTMLElement>(".evidence-reference-card");
    expect(card?.getAttribute("tabindex")).toBe("0");
    await act(async () => { card?.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true })); await Promise.resolve(); });
    expect(invokeMock.mock.calls.some(([command, args]) => command === "get_journal_session" && (args as { runId: string }).runId === "survey-run-97")).toBe(true);
    expect(container.textContent).toContain("Discovery survey survey-run-97");
  });

  it("opens an I/Q evidence card in Laboratory using its exact capture ID", async () => {
    const capture = { captureId: "iq-97", interpretationKey: "iq-97", title: "97.7 MHz capture", sourceKind: "imported_real_user_declared", sourceName: "capture.cu8", dataSha256: "sha", dataBytes: 8, datatype: "cu8", sampleRateHz: 1024000, centerFrequencyHz: 97700000, sampleCount: 4, durationSeconds: 0.000004, notes: "", importedAtMs: 1, integrity: "verified_at_import", parameterCorrections: [] };
    const linked = { ...emptyDetail, evidence: [{ sourceType: "lab_capture", sourceId: "iq-97", title: capture.title, recordedAtMs: 10, frequencyHz: 97700000, rangeStartHz: null, rangeEndHz: null, summary: "verified", quality: "verified_at_import", available: true }], fieldGuideVersion: "field-guide-2", fieldGuide: [] };
    invokeMock.mockImplementation((command) => {
      if (command === "list_investigations") return Promise.resolve([investigation]);
      if (command === "list_collection_specimens") return Promise.resolve([]);
      if (command === "list_investigation_evidence") return Promise.resolve([]);
      if (command === "get_investigation") return Promise.resolve(linked);
      if (command === "list_lab_captures") return Promise.resolve([capture]);
      if (command === "analyze_lab_capture") return Promise.resolve(undefined);
      return Promise.resolve(undefined);
    });
    renderResearch();
    await act(async () => { [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Investigations"))?.click(); await Promise.resolve(); });
    await act(async () => { container.querySelector<HTMLButtonElement>(".journal-session-card")?.click(); await Promise.resolve(); });
    await act(async () => { container.querySelector<HTMLElement>(".evidence-reference-card")?.click(); await Promise.resolve(); });
    expect(invokeMock.mock.calls.some(([command, args]) => command === "analyze_lab_capture" && (args as { request: { captureId: string } }).request.captureId === "iq-97")).toBe(true);
  });

  it("reviews a stored handoff, does not start acquisition, and attaches a selected real output", async () => {
    const output = { sourceType: "lab_capture", sourceId: "iq-new", title: "New verified capture", recordedAtMs: 4, frequencyHz: 97_700_000, rangeStartHz: null, rangeEndHz: null, summary: "imported; verified_at_import", quality: "verified_at_import", available: true };
    const experiment = { experimentId: "experiment-1", investigationId: "investigation-97", templateId: "focused-iq-capture", templateVersion: 1, question: "Does the focused recording preserve the feature?", purpose: "Review a candidate", method: "Use native capture", expectedObservations: "A bounded file is persisted", limitations: "No identity inference", notes: "", plannedSettings: { centerFrequencyHz: 97_700_000, durationSeconds: 5, sampleRateHz: 1_024_000 }, status: "planned", createdAtMs: 1, updatedAtMs: 2, startedAtMs: null, endedAtMs: null, evidence: [], history: [], outcome: null };
    const linked = { ...emptyDetail, evidence: [], experiments: [experiment] };
    invokeMock.mockImplementation((command) => {
      if (command === "list_investigations") return Promise.resolve([investigation]);
      if (command === "list_collection_specimens") return Promise.resolve([]);
      if (command === "list_investigation_evidence") return Promise.resolve([output]);
      if (command === "get_investigation") return Promise.resolve(linked);
      if (command === "attach_experiment_evidence") return Promise.resolve(undefined);
      return Promise.resolve(undefined);
    });
    renderResearch();
    await act(async () => { [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Investigations"))?.click(); await Promise.resolve(); });
    await act(async () => { container.querySelector<HTMLButtonElement>(".journal-session-card")?.click(); await Promise.resolve(); });
    await act(async () => { [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Review proposed workflow"))?.click(); await Promise.resolve(); });
    expect(container.textContent).toContain("97700000");
    expect(container.textContent).toContain("No receiver starts");
    await act(async () => { ( [...container.querySelectorAll('[role="dialog"] button')].find((button) => button.textContent?.includes("Open existing workflow")) as HTMLButtonElement | undefined)?.click(); await Promise.resolve(); });
    expect(invokeMock.mock.calls.some(([command]) => ["start_iq_capture", "start_discovery_survey"].includes(command as string))).toBe(false);
    await act(async () => { [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Investigations"))?.click(); await Promise.resolve(); });
    await act(async () => { container.querySelector<HTMLButtonElement>(".journal-session-card")?.click(); await Promise.resolve(); });
    await act(async () => { [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Attach result"))?.click(); await Promise.resolve(); });
    const picker = container.querySelector('[aria-labelledby="experiment-output-title"]');
    expect(picker?.textContent).toContain("New verified capture");
    await act(async () => { picker?.querySelector<HTMLInputElement>('input[type="checkbox"]')?.click(); [...picker?.querySelectorAll("button") ?? []].find((button) => button.textContent?.includes("Confirm attachment"))?.click(); await Promise.resolve(); });
    expect(invokeMock.mock.calls.some(([command, args]) => command === "attach_experiment_evidence" && (args as { experimentId: string; evidence: Array<{ sourceId: string }> }).experimentId === "experiment-1" && (args as { evidence: Array<{ sourceId: string }> }).evidence[0]?.sourceId === "iq-new")).toBe(true);
  });

  it("keeps the legacy empty state only when both collection types are empty", async () => {
    invokeMock.mockImplementation((command) => {
      if (command === "list_investigations") return Promise.resolve([]);
      if (command === "list_collection_specimens") return Promise.resolve([]);
      if (command === "list_discoveries") return Promise.resolve([]);
      return Promise.resolve(undefined);
    });
    renderResearch();
    await act(async () => { [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Collection"))?.click(); await Promise.resolve(); });
    expect(container.textContent).toContain("The collection is waiting");
  });

  it("keeps mixed Collection content visible without replacing it with an empty state", async () => {
    invokeMock.mockImplementation((command) => {
      if (command === "list_investigations") return Promise.resolve([investigation]);
      if (command === "list_collection_specimens") return Promise.resolve([{ specimenId: "specimen-tentative", name: "Tentative band", identityStatus: "tentative", notes: null, classification: "User note only", investigationId: "investigation-97", createdAtMs: 1, updatedAtMs: 1, evidenceCount: 1 }]);
      if (command === "list_discoveries") return Promise.resolve([{ discoveryId: "discovery-rtl", title: "Legacy decoder record", note: null, evidenceLabel: "candidate", createdAtMs: 1, updatedAtMs: 1, observationCount: 1 }]);
      return Promise.resolve(undefined);
    });
    renderResearch();
    await act(async () => { [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Collection"))?.click(); await Promise.resolve(); });
    expect(container.textContent).toContain("Tentative band");
    expect(container.textContent).toContain("tentative");
    expect(container.textContent).toContain("Legacy decoder record");
    expect(container.textContent).not.toContain("The collection is waiting");
  });
});
