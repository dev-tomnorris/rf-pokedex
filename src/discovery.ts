import { Channel, invoke } from "@tauri-apps/api/core";
import type { ReceiverDescriptor } from "./receiverDiscovery";

export interface SurveyRequest { receiver: ReceiverDescriptor; startFrequencyHz: number; endFrequencyHz: number; dwellSeconds: number; sampleRateHz?: number; passes?: number }
export interface SurveyPlan { engine: string; profileId: string; profileVersion: number; startFrequencyHz: number; endFrequencyHz: number; centerFrequenciesHz: number[]; sampleRateHz: number; dwellSeconds: number; fftSize: number; detectorVersion: string; coverageNote: string; passes: number; estimatedTotalSeconds: number; groupingVersion: string; groupingParameters: string }
export interface SurveyWindow { passIndex: number; windowIndex: number; centerFrequencyHz: number; coverageStartHz: number; coverageEndHz: number; startedAtMs: number; endedAtMs: number; dwellSeconds: number; sampleCount: number; actualBytes: number; status: string; diagnostic: string | null }
export interface SurveyMeasurement { measurementId: string; sourceCandidateId: string; passIndex: number; windowIndex: number; centerFrequencyHz: number; regionStartHz: number; regionEndHz: number; relativeLevelDb: number; prominenceDb: number; binResolutionHz: number }
export interface SurveyCandidate { candidateId: string; centerFrequencyHz: number; regionStartHz: number; regionEndHz: number; relativeLevelDb: number; prominenceDb: number; binResolutionHz: number; windowIndices: number[]; explanation: string; limitations: string[]; measurements: SurveyMeasurement[]; observedPasses: number[]; withinRequestedRange: boolean }

export function proposeCaptureCenter(candidateFrequencyHz: number, sampleRateHz: number, requestedOffsetHz = 100_000, minFrequencyHz = 1, maxFrequencyHz = 6_000_000_000): { centerFrequencyHz: number; offsetHz: number } {
  if (!Number.isFinite(candidateFrequencyHz) || !Number.isFinite(sampleRateHz) || sampleRateHz <= 0) return { centerFrequencyHz: candidateFrequencyHz, offsetHz: 0 };
  const usableOffset = Math.min(requestedOffsetHz, Math.max(0, sampleRateHz / 2 - 1_000));
  const centerFrequencyHz = Math.round(candidateFrequencyHz - usableOffset);
  return centerFrequencyHz >= minFrequencyHz && centerFrequencyHz <= maxFrequencyHz
    ? { centerFrequencyHz, offsetHz: Math.round(candidateFrequencyHz - centerFrequencyHz) }
    : { centerFrequencyHz: candidateFrequencyHz, offsetHz: 0 };
}
export type SurveyEvent =
  | { event: "stage"; data: { runId: string; stage: string; message: string } }
  | { event: "started"; data: { runId: string; receiver: ReceiverDescriptor; plan: SurveyPlan; totalWindows: number; estimatedTotalSeconds: number } }
  | { event: "window"; data: { runId: string; window: SurveyWindow; completedWindows: number; totalWindows: number } }
   | { event: "candidate"; data: { runId: string; candidate: SurveyCandidate } }
  | { event: "ended"; data: { runId: string; outcome: string; windows: SurveyWindow[]; candidates: SurveyCandidate[]; journalPersisted: boolean; diagnosticTail: string[] } };

function record(value: unknown): Record<string, unknown> | null {
  return typeof value === "object" && value !== null && !Array.isArray(value) ? value as Record<string, unknown> : null;
}

function string(value: unknown): value is string { return typeof value === "string"; }
function number(value: unknown): value is number { return typeof value === "number" && Number.isFinite(value); }
function nullableString(value: unknown): value is string | null { return value === null || string(value); }

function validReceiver(value: unknown): value is ReceiverDescriptor {
  const receiver = record(value);
  const usb = receiver && record(receiver.usb);
  const identity = receiver && record(receiver.identity);
  return !!receiver && number(receiver.index) && nullableString(receiver.name)
    && !!usb && nullableString(usb.manufacturer) && nullableString(usb.product)
    && nullableString(usb.serial) && (usb.read_error === null || number(usb.read_error))
    && !!identity && ["unique_serial", "duplicate_serial", "missing_serial", "descriptor_unavailable"].includes(String(identity.quality))
    && ["usb_serial", "enumeration_index"].includes(String(identity.selection_field))
    && nullableString(identity.selection_value) && nullableString(identity.warning);
}

function validPlan(value: unknown): value is SurveyPlan {
  const plan = record(value);
  return !!plan && string(plan.engine) && string(plan.profileId) && number(plan.profileVersion)
    && number(plan.startFrequencyHz) && number(plan.endFrequencyHz)
    && Array.isArray(plan.centerFrequenciesHz) && plan.centerFrequenciesHz.every(number)
    && number(plan.sampleRateHz) && number(plan.dwellSeconds) && number(plan.fftSize)
    && string(plan.detectorVersion) && string(plan.coverageNote) && number(plan.passes)
    && number(plan.estimatedTotalSeconds) && string(plan.groupingVersion) && string(plan.groupingParameters);
}

function validWindow(value: unknown): value is SurveyWindow {
  const window = record(value);
  return !!window && number(window.passIndex) && number(window.windowIndex) && number(window.centerFrequencyHz)
    && number(window.coverageStartHz) && number(window.coverageEndHz)
    && number(window.startedAtMs) && number(window.endedAtMs) && number(window.dwellSeconds)
    && number(window.sampleCount) && number(window.actualBytes) && string(window.status)
    && nullableString(window.diagnostic);
}

function validCandidate(value: unknown): value is SurveyCandidate {
  const candidate = record(value);
  return !!candidate && string(candidate.candidateId) && number(candidate.centerFrequencyHz)
    && number(candidate.regionStartHz) && number(candidate.regionEndHz)
    && number(candidate.relativeLevelDb) && number(candidate.prominenceDb)
    && number(candidate.binResolutionHz) && Array.isArray(candidate.windowIndices)
    && candidate.windowIndices.every(number) && string(candidate.explanation)
    && Array.isArray(candidate.limitations) && candidate.limitations.every(string)
    && Array.isArray(candidate.measurements) && candidate.measurements.every((measurement) => {
      const item = record(measurement);
      return !!item && string(item.measurementId) && string(item.sourceCandidateId) && number(item.passIndex)
        && number(item.windowIndex) && number(item.centerFrequencyHz) && number(item.regionStartHz)
        && number(item.regionEndHz) && number(item.relativeLevelDb) && number(item.prominenceDb)
        && number(item.binResolutionHz);
    }) && Array.isArray(candidate.observedPasses) && candidate.observedPasses.every(number)
    && typeof candidate.withinRequestedRange === "boolean";
}

export function parseSurveyEvent(value: unknown): SurveyEvent | null {
  const envelope = record(value);
  const data = envelope && record(envelope.data);
  const event = envelope?.event;
  if (!data || !string(event) || !string(data.runId)) return null;
  const normalizeWindow = (window: unknown): unknown => {
    const item = record(window);
    return item && item.passIndex === undefined ? { ...item, passIndex: 0 } : window;
  };
  const normalizeCandidate = (candidate: unknown): unknown => {
    const item = record(candidate);
    return item && item.measurements === undefined ? { ...item, measurements: [], observedPasses: [0], withinRequestedRange: true } : item && item.observedPasses === undefined ? { ...item, observedPasses: [], withinRequestedRange: true } : item && item.withinRequestedRange === undefined ? { ...item, withinRequestedRange: true } : candidate;
  };
  const rawPlan = record(data.plan);
  const normalizedData: Record<string, unknown> = event === "started" && rawPlan
    ? { ...data, estimatedTotalSeconds: data.estimatedTotalSeconds ?? rawPlan.dwellSeconds, plan: { ...rawPlan, passes: rawPlan.passes ?? 1, estimatedTotalSeconds: rawPlan.estimatedTotalSeconds ?? rawPlan.dwellSeconds, groupingVersion: rawPlan.groupingVersion ?? "legacy-single-pass", groupingParameters: rawPlan.groupingParameters ?? "legacy grouping unavailable" } }
    : event === "window" ? { ...data, window: normalizeWindow(data.window) }
    : event === "candidate" ? { ...data, candidate: normalizeCandidate(data.candidate) }
    : event === "ended" ? { ...data, windows: Array.isArray(data.windows) ? data.windows.map(normalizeWindow) : data.windows, candidates: Array.isArray(data.candidates) ? data.candidates.map(normalizeCandidate) : data.candidates }
    : data;
  const normalized = { ...envelope, data: normalizedData };
  if (event === "stage" && string(normalizedData.stage) && string(normalizedData.message)) return normalized as SurveyEvent;
  if (event === "started" && validReceiver(normalizedData.receiver) && validPlan(normalizedData.plan) && number(normalizedData.totalWindows) && number(normalizedData.estimatedTotalSeconds)) return normalized as SurveyEvent;
  if (event === "window" && validWindow(normalizedData.window) && number(normalizedData.completedWindows) && number(normalizedData.totalWindows)) return normalized as SurveyEvent;
  if (event === "candidate" && validCandidate(normalizedData.candidate)) return normalized as SurveyEvent;
  if (event === "ended" && string(normalizedData.outcome) && Array.isArray(normalizedData.windows) && normalizedData.windows.every(validWindow)
    && Array.isArray(normalizedData.candidates) && normalizedData.candidates.every(validCandidate)
    && typeof normalizedData.journalPersisted === "boolean" && Array.isArray(normalizedData.diagnosticTail) && normalizedData.diagnosticTail.every(string)) return normalized as SurveyEvent;
  return null;
}

export function startDiscoverySurvey(request: SurveyRequest, onEvent: (event: SurveyEvent) => void, onInvalid?: (message: string) => void): Promise<string> {
  const channel = new Channel<SurveyEvent>();
  channel.onmessage = (message) => { const event = parseSurveyEvent(message); if (event) onEvent(event); else onInvalid?.("The discovery survey returned an invalid lifecycle event; no successful survey was recorded."); };
  return invoke("start_discovery_survey", { request, channel });
}
export function stopDiscoverySurvey(): Promise<void> { return invoke("stop_discovery_survey"); }
