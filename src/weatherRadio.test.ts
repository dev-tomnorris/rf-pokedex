import { describe, expect, it } from "vitest";
import { parseWeatherEvent, recoveredWeatherLiveState } from "./weatherRadio";

describe("Weather Radio lifecycle contract", () => {
  it("accepts only events with a run id", () => {
    expect(parseWeatherEvent({ event: "audioStatus", data: { runId: "weather-1", status: "pipeline_running", message: "started" } })).not.toBeNull();
    expect(parseWeatherEvent({ event: "started", data: { run_id: "weather-1" } })).toBeNull();
    expect(parseWeatherEvent({ event: "ended", data: {} })).toBeNull();
  });

  it("keeps process delivery distinct from audible confirmation", () => {
    const event = parseWeatherEvent({ event: "ended", data: { runId: "weather-1", outcome: "stopped", exitCode: 0, audioStatus: "not_confirmed", diagnosticTail: [], journalPersisted: true, journalError: null } });
    expect(event?.event).toBe("ended");
    if (event?.event === "ended") expect(event.data.audioStatus).toBe("not_confirmed");
  });

  it("recovers a missed terminal event without leaving a running state", () => {
    expect(recoveredWeatherLiveState("failed")).toBe("failed");
    expect(recoveredWeatherLiveState("stopped")).toBe("completed");
    expect(recoveredWeatherLiveState(null)).toBe("completed");
  });
});
