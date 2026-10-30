import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, describe, expect, it, vi } from "vitest";
import App from "./App";

let root: Root | undefined;
let container: HTMLDivElement;

(
  globalThis as typeof globalThis & { IS_REACT_ACT_ENVIRONMENT?: boolean }
).IS_REACT_ACT_ENVIRONMENT = true;

afterEach(() => {
  if (root) act(() => root?.unmount());
  root = undefined;
  container?.remove();
  vi.useRealTimers();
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
