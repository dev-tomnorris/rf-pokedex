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
});
