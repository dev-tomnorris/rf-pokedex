import { describe, expect, it } from "vitest";
import { parseSyntheticJsonl } from "./fixtureParser";
import { formatObservationDate } from "./formatDate";

describe("parseSyntheticJsonl", () => {
  it("normalizes valid observations and preserves raw fields", () => {
    const result = parseSyntheticJsonl(
      '{"model":"SYNTHETIC_TEST_SENSOR","sequence":1}',
    );
    expect(result.observations[0]).toMatchObject({
      source_kind: "synthetic_fixture",
      model: "SYNTHETIC_TEST_SENSOR",
    });
    expect(result.observations[0].raw.sequence).toBe(1);
  });

  it("keeps unknown fields inspectable", () => {
    const result = parseSyntheticJsonl(
      '{"model":"SYNTHETIC_TEST_SENSOR","unknown_field":"kept"}',
    );
    expect(result.observations[0].raw.unknown_field).toBe("kept");
    expect(result.issues).toHaveLength(0);
  });

  it("reports malformed JSON without stopping later lines", () => {
    const result = parseSyntheticJsonl('bad-json\n{"sequence":2}');
    expect(result.issues[0].line_number).toBe(1);
    expect(result.observations).toHaveLength(1);
  });

  it("returns a useful empty result", () => {
    expect(parseSyntheticJsonl("").observations).toEqual([]);
    expect(parseSyntheticJsonl("").issues).toEqual([]);
  });

  it("allows incomplete observations without inventing values", () => {
    const result = parseSyntheticJsonl('{"fixture_tag":"only-tag"}');
    expect(result.observations[0].temperature_c).toBeUndefined();
    expect(result.observations[0].channel).toBeUndefined();
  });
});

describe("formatObservationDate", () => {
  it("handles missing and unexpected values safely", () => {
    expect(formatObservationDate(undefined)).toBe("Time not available");
    expect(formatObservationDate(null)).toBe("Time not available");
    expect(formatObservationDate(42)).toBe("Time not available");
    expect(formatObservationDate("")).toBe("Time not available");
  });

  it("handles invalid timestamps without producing Invalid Date", () => {
    expect(formatObservationDate("not-a-timestamp")).toBe("Time not available");
  });

  it("formats a valid timestamp", () => {
    expect(formatObservationDate("2026-10-29T18:42:00Z")).toMatch(/Oct 29/);
  });
});
