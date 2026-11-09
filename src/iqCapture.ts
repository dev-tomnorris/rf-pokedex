import { Channel, invoke } from "@tauri-apps/api/core";
import type { ReceiverDescriptor } from "./receiverDiscovery";
import type { CaptureQuality, LabCapture } from "./spectrumLab";

export const IQ_SAMPLE_RATE_HZ = 1_024_000;
export const NOAA_TUNING_FREQUENCY_HZ = 162_350_000;
export const NOAA_CHANNEL_FREQUENCY_HZ = 162_450_000;

export type CaptureGain = { mode: "automatic" } | { mode: "manual"; gainDb: number };
export interface CaptureRequest { receiver: ReceiverDescriptor; centerFrequencyHz: number; durationSeconds: 1 | 5 | 10; sampleRateHz?: number; gain?: CaptureGain; approvalToken?: string }
export interface CapturePlan { engine: string; profileId: string; profileVersion: number; frequenciesHz: number[]; durationSeconds: number; sampleRateHz: number | null; coverageKind: string; coverageNote: string; provenanceNote: string | null; gain?: CaptureGain; commandArgs?: string[] }
export type CaptureEvent =
  | { event: "stage"; data: { runId: string; stage: string; elapsedMs: number; message: string } }
  | { event: "started"; data: { runId: string; receiver: ReceiverDescriptor; plan: CapturePlan; expectedBytes: number } }
  | { event: "progress"; data: { runId: string; bytes: number; expectedBytes: number } }
  | { event: "diagnostic"; data: { runId: string; stream: string; message: string } }
  | { event: "ended"; data: { runId: string; outcome: string; exitCode: number | null; actualBytes: number; expectedBytes: number; capture: LabCapture | null; journalPersisted: boolean; journalError: string | null; diagnosticTail: string[]; quality?: CaptureQuality | null } };
export type CaptureState = "idle" | "preparing" | "recording" | "stopping" | "completed" | "stopped" | "failed";

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null;
}

function isFiniteNumber(value: unknown): value is number {
  return typeof value === "number" && Number.isFinite(value);
}

function isLabCapture(value: unknown): value is LabCapture {
  return isRecord(value)
    && typeof value.captureId === "string"
    && typeof value.interpretationKey === "string"
    && typeof value.title === "string"
    && (value.sourceKind === "imported_real_user_declared" || value.sourceKind === "generated_synthetic_fixture")
    && typeof value.sourceName === "string"
    && typeof value.dataSha256 === "string"
    && isFiniteNumber(value.dataBytes)
    && (value.datatype === "cu8" || value.datatype === "cf32_le")
    && isFiniteNumber(value.sampleRateHz)
    && (value.centerFrequencyHz === null || isFiniteNumber(value.centerFrequencyHz))
    && isFiniteNumber(value.sampleCount)
    && isFiniteNumber(value.durationSeconds)
    && typeof value.notes === "string"
    && isFiniteNumber(value.importedAtMs)
    && typeof value.integrity === "string"
    && Array.isArray(value.parameterCorrections);
}

function isCaptureQuality(value: unknown): value is CaptureQuality {
  if (!isRecord(value) || value.datatype !== "cu8") return false;
  const numeric = ["complexSampleCount", "endpointICount", "endpointQCount", "saturatedComplexCount", "saturationFraction", "iMin", "iMax", "qMin", "qMax", "iMean", "qMean", "dcOffsetMagnitude", "meanMagnitude", "rmsMagnitude", "maxMagnitude"];
  return numeric.every((key) => isFiniteNumber(value[key]));
}

export function parseCaptureEvent(value: unknown): CaptureEvent | null {
  if (!isRecord(value) || typeof value.event !== "string" || !isRecord(value.data) || typeof value.data.runId !== "string") return null;
  const data = value.data;
  if (value.event === "stage" && typeof data.stage === "string" && isFiniteNumber(data.elapsedMs) && typeof data.message === "string") return value as CaptureEvent;
  if (value.event === "started" && isRecord(data.plan) && isFiniteNumber(data.expectedBytes) && isRecord(data.receiver)) return value as CaptureEvent;
  if (value.event === "progress" && isFiniteNumber(data.bytes) && isFiniteNumber(data.expectedBytes)) return value as CaptureEvent;
  if (value.event === "diagnostic" && typeof data.stream === "string" && typeof data.message === "string") return value as CaptureEvent;
  if (value.event === "ended" && typeof data.outcome === "string" && (data.exitCode === null || typeof data.exitCode === "number") && isFiniteNumber(data.actualBytes) && isFiniteNumber(data.expectedBytes) && (data.capture === null || isLabCapture(data.capture)) && typeof data.journalPersisted === "boolean" && (data.journalError === null || typeof data.journalError === "string") && Array.isArray(data.diagnosticTail) && data.diagnosticTail.every((item) => typeof item === "string") && (data.quality === undefined || data.quality === null || isCaptureQuality(data.quality))) return value as CaptureEvent;
  return null;
}

export function startIqCapture(request: CaptureRequest, onEvent: (event: CaptureEvent) => void, onInvalidEvent?: (message: string) => void): Promise<string> {
  const channel = new Channel<CaptureEvent>();
  channel.onmessage = (event) => {
    const parsed = parseCaptureEvent(event);
    if (parsed) onEvent(parsed);
    else onInvalidEvent?.("The I/Q capture returned an invalid lifecycle event. The capture was not marked successful.");
  };
  return invoke("start_iq_capture", { request, channel });
}
export function stopIqCapture(): Promise<void> { return invoke("stop_iq_capture"); }
