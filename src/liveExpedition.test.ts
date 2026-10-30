import { describe, expect, it, vi } from "vitest";

vi.mock("@tauri-apps/api/core", () => ({
  Channel: class {},
  invoke: vi.fn(),
}));

import { calculateLiveDurations, isCurrentLiveEvent, parseLiveEvent, type LiveEvent } from "./liveExpedition";

describe("live event run ownership", () => {
  it("accepts the first event and rejects late events from an earlier run", () => {
    const event: LiveEvent = {
      event: "diagnostic",
      data: { runId: "run-1", stream: "stderr", message: "late" },
    };
    expect(isCurrentLiveEvent(event, null)).toBe(true);
    expect(isCurrentLiveEvent(event, "run-1")).toBe(true);
    expect(isCurrentLiveEvent(event, "run-2")).toBe(false);
  });

  it("rejects lifecycle payloads that do not carry a camel-case run id", () => {
    expect(parseLiveEvent({ event: "started", data: { run_id: "run-1" } })).toBeNull();
    expect(parseLiveEvent({ event: "started", data: { runId: "run-1" } })).not.toBeNull();
  });
});

describe("live timers", () => {
  it("freezes startup at decoder start while listening continues", () => {
    expect(calculateLiveDurations(1000, 2500, null, 9000)).toEqual({ startupSeconds: 1.5, listeningSeconds: 6.5 });
  });

  it("freezes both durations after terminal state", () => {
    expect(calculateLiveDurations(1000, 2500, 4000, 9000)).toEqual({ startupSeconds: 1.5, listeningSeconds: 1.5 });
  });
});
