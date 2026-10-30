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

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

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
    expect(container.textContent).toContain(
      "Read-only receiver discovery is available",
    );
    expect(container.textContent).toContain("Active reception");
    expect(container.textContent).toContain(
      "future live decoding remains planned",
    );
    expect(container.textContent).toContain("No active reception");
  });
});
