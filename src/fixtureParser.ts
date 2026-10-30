import type { NormalizedObservation, ParseResult } from "./types";

const isRecord = (value: unknown): value is Record<string, unknown> =>
  typeof value === "object" && value !== null && !Array.isArray(value);

const optionalString = (value: unknown) =>
  typeof value === "string" ? value : undefined;
const optionalNumber = (value: unknown) =>
  typeof value === "number" && Number.isFinite(value) ? value : undefined;
const optionalBoolean = (value: unknown) =>
  typeof value === "boolean" ? value : undefined;

export function parseSyntheticJsonl(input: string): ParseResult {
  const observations: NormalizedObservation[] = [];
  const issues: ParseResult["issues"] = [];
  const lines = input.split(/\r?\n/);
  const meaningfulLines = lines.filter((line) => line.trim().length > 0);

  lines.forEach((line, index) => {
    const lineNumber = index + 1;
    if (!line.trim()) return;

    let decoded: unknown;
    try {
      decoded = JSON.parse(line);
    } catch {
      issues.push({
        line_number: lineNumber,
        message: "Line is not valid JSON",
        raw_line: line,
      });
      return;
    }

    if (!isRecord(decoded)) {
      issues.push({
        line_number: lineNumber,
        message: "Observation must be a JSON object",
        raw_line: line,
      });
      return;
    }

    observations.push({
      source_kind: "synthetic_fixture",
      line_number: lineNumber,
      raw: decoded,
      observed_at: optionalString(decoded.observed_at),
      model: optionalString(decoded.model),
      channel: optionalNumber(decoded.channel),
      temperature_c: optionalNumber(decoded.temperature_c),
      battery_ok: optionalBoolean(decoded.battery_ok),
    });
  });

  return { observations, issues, line_count: meaningfulLines.length };
}
