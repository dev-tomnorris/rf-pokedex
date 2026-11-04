import { invoke } from "@tauri-apps/api/core";
import type { ReceiverDescriptor } from "./receiverDiscovery";
import type { ExplorationPlan, ExplorationProfileId, ExplorationProfileRequest } from "./liveExpedition";
import type { SurveyCandidate, SurveyWindow } from "./discovery";
import type { CapturePlan } from "./iqCapture";

export interface JournalDiagnostic {
  source: string;
  message: string;
  recordedAtMs: number;
}

export interface JournalSession {
  runId: string;
  sourceKind: "rtl_433_live" | "weather_radio_live" | "iq_capture_live" | "rf_survey_live";
  createdAtMs: number;
  startedAtMs: number | null;
  endedAtMs: number | null;
  decoderName: string;
  decoderVersion: string | null;
  configuredFrequencyHz: number | null;
  profileId: ExplorationProfileId;
  profileVersion: number;
  configuredFrequenciesHz: number[];
  hopping: boolean;
  dwellSeconds: number | null;
  sampleRateHz: number | null;
  coverageKind: "fixed" | "sequential_hop" | "fixed_center_frequency";
  coverageNote: string;
  requestedProfile: ExplorationProfileRequest;
  effectivePlan: ExplorationPlan | CapturePlan;
  maxDurationSeconds: number;
  listeningDurationMs: number | null;
  receiverSnapshot: ReceiverDescriptor;
  outcome: "ended" | "stopped" | "timeout" | "failed" | "cleanup_uncertain" | "interrupted" | null;
  exitCode: number | null;
  observationCount: number;
  diagnostics: JournalDiagnostic[];
  captureId: string | null;
  surveyStartFrequencyHz?: number | null;
  surveyEndFrequencyHz?: number | null;
}

export interface JournalObservation {
  observationId: string;
  sessionId: string;
  lineNumber: number;
  rawJson: string;
  fields: Record<string, unknown>;
  sourceKind: "rtl_433_live";
  receiptTimestampMs: number;
  decoderTimestamp: unknown;
  model: string | null;
  protocol: unknown;
  configuredFrequencyHz: number;
  reportedFrequency: unknown;
  reportedRssi: unknown;
  reportedSnr: unknown;
}

export interface JournalSessionDetail {
  session: JournalSession;
  observations: JournalObservation[];
  surveyWindows?: SurveyWindow[];
  surveyCandidates?: SurveyCandidate[];
}

export type EvidenceLabel = "unidentified" | "candidate" | "user_labeled";

export interface Discovery {
  discoveryId: string;
  title: string;
  note: string | null;
  evidenceLabel: EvidenceLabel;
  createdAtMs: number;
  updatedAtMs: number;
  observationCount: number;
}

export interface DiscoveryDetail {
  discovery: Discovery;
  observations: JournalObservation[];
}

export function listJournalSessions(): Promise<JournalSession[]> {
  return invoke("list_journal_sessions");
}

export function getJournalSession(runId: string): Promise<JournalSessionDetail | null> {
  return invoke("get_journal_session", { runId });
}

export function listDiscoveries(): Promise<Discovery[]> {
  return invoke("list_discoveries");
}

export function getDiscovery(discoveryId: string): Promise<DiscoveryDetail | null> {
  return invoke("get_discovery", { discoveryId });
}

export function createDiscovery(request: { title: string; note?: string; evidenceLabel: EvidenceLabel; observationIds: string[] }): Promise<string> {
  return invoke("create_discovery", { request });
}

export function updateDiscovery(discoveryId: string, request: { title: string; note?: string; evidenceLabel: EvidenceLabel; observationIds: string[] }): Promise<void> {
  return invoke("update_discovery", { discoveryId, request });
}

export function linkDiscoveryObservations(discoveryId: string, observationIds: string[]): Promise<void> {
  return invoke("link_discovery_observations", { discoveryId, observationIds });
}
