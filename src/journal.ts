import { invoke } from "@tauri-apps/api/core";
import type { ReceiverDescriptor } from "./receiverDiscovery";

export interface JournalDiagnostic {
  source: string;
  message: string;
  recordedAtMs: number;
}

export interface JournalSession {
  runId: string;
  sourceKind: "rtl_433_live";
  createdAtMs: number;
  startedAtMs: number | null;
  endedAtMs: number | null;
  decoderName: string;
  decoderVersion: string | null;
  configuredFrequencyHz: number;
  maxDurationSeconds: number;
  listeningDurationMs: number | null;
  receiverSnapshot: ReceiverDescriptor;
  outcome: "ended" | "stopped" | "timeout" | "failed" | "cleanup_uncertain" | "interrupted" | null;
  exitCode: number | null;
  observationCount: number;
  diagnostics: JournalDiagnostic[];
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
}

export function listJournalSessions(): Promise<JournalSession[]> {
  return invoke("list_journal_sessions");
}

export function getJournalSession(runId: string): Promise<JournalSessionDetail | null> {
  return invoke("get_journal_session", { runId });
}
