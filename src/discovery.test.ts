import { describe, expect, it } from "vitest";
import { parseSurveyEvent, proposeCaptureCenter } from "./discovery";

const receiver = {
  index: 0,
  name: "Nooelec XTR v5",
  usb: { manufacturer: "Nooelec", product: "XTR v5", serial: "00000001", read_error: null },
  identity: { quality: "unique_serial", selection_field: "usb_serial", selection_value: "00000001", warning: null },
};

const plan = {
  engine: "rtl_sdr",
  profileId: "discovery_survey_cu8",
  profileVersion: 1,
  startFrequencyHz: 96_000_000,
  endFrequencyHz: 99_000_000,
  centerFrequenciesHz: [96_500_000],
  sampleRateHz: 1_024_000,
  dwellSeconds: 1,
  fftSize: 1024,
  detectorVersion: "rf-pokedex-survey-detector-1",
  coverageNote: "Sequential windows only",
  passes: 1,
  estimatedTotalSeconds: 1,
  groupingVersion: "rf-pokedex-candidate-grouping-1",
  groupingParameters: "overlap only",
};

const window = {
  passIndex: 0,
  windowIndex: 0,
  centerFrequencyHz: 96_500_000,
  coverageStartHz: 96_000_000,
  coverageEndHz: 97_000_000,
  startedAtMs: 1,
  endedAtMs: 2,
  dwellSeconds: 1,
  sampleCount: 1_024,
  actualBytes: 2_048,
  status: "measured",
  diagnostic: null,
};

const candidate = {
  candidateId: "candidate-0",
  centerFrequencyHz: 96_500_000,
  regionStartHz: 96_499_000,
  regionEndHz: 96_501_000,
  relativeLevelDb: 8.5,
  prominenceDb: 5,
  binResolutionHz: 1_000,
  windowIndices: [0],
  explanation: "Measured fixture activity",
  limitations: ["relative level"],
  measurements: [],
  observedPasses: [0],
  withinRequestedRange: true,
};

describe("discovery lifecycle contract", () => {
  it.each([
    ["stage", { runId: "survey-1", stage: "preflight", message: "ready" }],
    ["started", { runId: "survey-1", receiver, plan, totalWindows: 1, estimatedTotalSeconds: 1 }],
    ["window", { runId: "survey-1", window, completedWindows: 1, totalWindows: 1 }],
    ["candidate", { runId: "survey-1", candidate }],
    ["ended", { runId: "survey-1", outcome: "ended", windows: [window], candidates: [candidate], journalPersisted: true, diagnosticTail: [] }],
  ])("accepts the exact serialized %s event shape", (event, data) => {
    expect(parseSurveyEvent({ event, data })).not.toBeNull();
  });

  it("rejects the pre-007C snake-case field shape", () => {
    expect(parseSurveyEvent({ event: "stage", data: { run_id: "survey-1", stage: "preflight", message: "ready" } })).toBeNull();
  });

  it.each(["ended", "stopped", "failed", "empty"])("accepts truthful terminal outcome %s", (outcome) => {
    expect(parseSurveyEvent({ event: "ended", data: { runId: "survey-1", outcome, windows: [], candidates: [], journalPersisted: outcome !== "failed", diagnosticTail: [] } })).not.toBeNull();
  });

  it("requires nullable and nested fields to have their declared types", () => {
    expect(parseSurveyEvent({ event: "window", data: { runId: "survey-1", window: { ...window, diagnostic: 12 }, completedWindows: 1, totalWindows: 1 } })).toBeNull();
    expect(parseSurveyEvent({ event: "started", data: { runId: "survey-1", receiver: { ...receiver, usb: { ...receiver.usb, read_error: "none" } }, plan, totalWindows: 1 } })).toBeNull();
    expect(parseSurveyEvent({ event: "candidate", data: { runId: "survey-1", candidate: { ...candidate, limitations: ["ok", 4] } } })).toBeNull();
  });

  it("rejects malformed terminal evidence and unknown events", () => {
    expect(parseSurveyEvent({ event: "ended", data: { runId: "survey-1", outcome: "ended" } })).toBeNull();
    expect(parseSurveyEvent({ event: "unknown", data: { runId: "survey-1" } })).toBeNull();
  });
});

describe("candidate capture handoff", () => {
  it("keeps the measured target separate from a safe receiver center", () => {
    expect(proposeCaptureCenter(96_718_000, 1_024_000)).toEqual({ centerFrequencyHz: 96_618_000, offsetHz: 100_000 });
  });

  it("reduces the offset when the usable sample bandwidth is narrower", () => {
    expect(proposeCaptureCenter(10_000_000, 100_000)).toEqual({ centerFrequencyHz: 9_951_000, offsetHz: 50_000 - 1_000 });
  });

  it("does not apply an unsafe offset at the lower receiver boundary", () => {
    expect(proposeCaptureCenter(50_000, 1_024_000)).toEqual({ centerFrequencyHz: 50_000, offsetHz: 0 });
  });

  it("rejects invalid sample-rate inputs without inventing a center", () => {
    expect(proposeCaptureCenter(96_718_000, 0)).toEqual({ centerFrequencyHz: 96_718_000, offsetHz: 0 });
  });
});

describe("repeated observation evidence", () => {
  it("accepts activity, empty visits, and an incomplete terminal survey without collapsing statuses", () => {
    const repeatedCandidate = {
      ...candidate,
      observedPasses: [0, 2],
      measurements: [{ measurementId: "measurement-0-0-10", sourceCandidateId: "survey-0-0-10", passIndex: 0, windowIndex: 0, centerFrequencyHz: 96_500_000, regionStartHz: 96_499_000, regionEndHz: 96_501_000, relativeLevelDb: 16, prominenceDb: 12, binResolutionHz: 1_000 }],
    };
    expect(parseSurveyEvent({ event: "ended", data: {
      runId: "survey-repeat", outcome: "stopped", journalPersisted: true, diagnosticTail: ["remaining visit was not sampled"],
      windows: [{ ...window, status: "activity_detected" }, { ...window, passIndex: 1, windowIndex: 1, status: "observed_no_activity" }], candidates: [repeatedCandidate],
    } })).not.toBeNull();
  });

  it("preserves an explicitly measured region outside the requested range", () => {
    expect(parseSurveyEvent({ event: "candidate", data: {
      runId: "survey-boundary", candidate: { ...candidate, withinRequestedRange: false, centerFrequencyHz: 434_200_000 },
    } })).not.toBeNull();
  });
});
