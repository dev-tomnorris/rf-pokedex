import { describe, expect, it } from "vitest";
import { parseCaptureEvent } from "./iqCapture";

describe("I/Q capture event validation", () => {
  it("accepts a complete terminal event with a verified Laboratory reference", () => {
    const event = parseCaptureEvent({
      event: "ended",
      data: {
        runId: "iq-run",
        outcome: "ended",
        exitCode: 0,
        actualBytes: 20_480_000,
        expectedBytes: 20_480_000,
        capture: {
          captureId: "capture-1",
          interpretationKey: "capture-1",
          title: "Native rtl_sdr I/Q capture",
          sourceKind: "imported_real_user_declared",
          sourceName: "rtl_sdr live capture iq-run.cu8",
          dataSha256: "sha256",
          dataBytes: 20_480_000,
          datatype: "cu8",
          sampleRateHz: 1_024_000,
          centerFrequencyHz: 162_350_000,
          sampleCount: 10_240_000,
          durationSeconds: 10,
          notes: "",
          importedAtMs: 1,
          integrity: "verified_at_import",
          parameterCorrections: [],
        },
        journalPersisted: true,
        journalError: null,
        diagnosticTail: [],
        quality: {
          datatype: "cu8",
          complexSampleCount: 10_240_000,
          endpointICount: 1,
          endpointQCount: 2,
          saturatedComplexCount: 2,
          saturationFraction: 0.0000002,
          iMin: 0,
          iMax: 255,
          qMin: 0,
          qMax: 255,
          iMean: 0,
          qMean: 0,
          dcOffsetMagnitude: 0,
          meanMagnitude: 1,
          rmsMagnitude: 1,
          maxMagnitude: 2,
        },
      },
    });
    expect(event?.event).toBe("ended");
  });

  it("rejects incomplete terminal payloads instead of allowing a false success", () => {
    expect(parseCaptureEvent({ event: "ended", data: { runId: "iq-run", outcome: "ended" } })).toBeNull();
    expect(parseCaptureEvent({ event: "ended", data: { runId: "iq-run", outcome: "ended", capture: { captureId: "not enough" } } })).toBeNull();
    expect(parseCaptureEvent({ event: "unknown", data: { runId: "iq-run" } })).toBeNull();
  });

  it("accepts the camelCase top-level fields emitted by Rust for every lifecycle variant", () => {
    const receiver = { index: 0, name: "Fake", usb: { manufacturer: null, product: null, serial: "IQ-1", read_error: null }, identity: { quality: "unique_serial", selection_field: "usb_serial", selection_value: "IQ-1", warning: null } };
    const plan = { engine: "rtl_sdr", profileId: "iq_capture_cu8", profileVersion: 1, frequenciesHz: [162350000], durationSeconds: 1, sampleRateHz: 1024000, coverageKind: "fixed_center_frequency", coverageNote: "test", provenanceNote: "live" };
    expect(parseCaptureEvent({ event: "stage", data: { runId: "run", stage: "preflight", elapsedMs: 1, message: "ready" } })?.event).toBe("stage");
    expect(parseCaptureEvent({ event: "started", data: { runId: "run", receiver, plan, expectedBytes: 2048000 } })?.event).toBe("started");
    expect(parseCaptureEvent({ event: "progress", data: { runId: "run", bytes: 2048000, expectedBytes: 2048000 } })?.event).toBe("progress");
    expect(parseCaptureEvent({ event: "diagnostic", data: { runId: "run", stream: "stderr", message: "done" } })?.event).toBe("diagnostic");
    expect(parseCaptureEvent({ event: "ended", data: { runId: "run", outcome: "failed", exitCode: 7, actualBytes: 0, expectedBytes: 2048000, capture: null, journalPersisted: true, journalError: null, diagnosticTail: ["failed"] } })?.event).toBe("ended");
    expect(parseCaptureEvent({ event: "stage", data: { run_id: "run", stage: "preflight", elapsed_ms: 1, message: "ready" } })).toBeNull();
  });
});
