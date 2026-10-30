import { describe, expect, it, vi } from "vitest";

vi.mock("@tauri-apps/api/core", () => ({
  Channel: class {},
  invoke: vi.fn(),
}));

import { isCurrentLiveEvent, parseLiveEvent, type LiveEvent } from "./liveExpedition";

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
