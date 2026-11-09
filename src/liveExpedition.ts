import { Channel, invoke } from "@tauri-apps/api/core";
import type { ReceiverDescriptor } from "./receiverDiscovery";

export type ExplorationProfileId = "wireless_433_fixed" | "wireless_315_fixed" | "wireless_315_433_hop";

export interface ExplorationProfileRequest {
  profileId: ExplorationProfileId;
  durationSeconds?: number;
  dwellSeconds?: number;
  sampleRateHz?: number;
}

export interface ExplorationPlan {
  engine: "rtl_433";
  profileId: ExplorationProfileId;
  profileVersion: number;
  frequenciesHz: number[];
  hopping: boolean;
  dwellSeconds: number | null;
  durationSeconds: number;
  sampleRateHz: number | null;
  coverageKind: "fixed" | "sequential_hop";
  coverageNote: string;
  mode?: string | null;
  demodulator?: string | null;
  audioBackend?: string | null;
  audioFormat?: string | null;
  audioRateHz?: number | null;
  provenanceNote?: string | null;
  gain?: { mode: "automatic" } | { mode: "manual"; gainDb: number };
  commandArgs?: string[];
}

export interface LiveObservation {
  runId: string;
  sourceKind: "rtl_433_live";
  lineNumber: number;
  rawJson: string;
  fields: Record<string, unknown>;
  receiptTimestampMs: number;
  decoderTimestamp: unknown;
  model: string | null;
  protocol: unknown;
  configuredFrequencyHz: number | null;
  reportedFrequency: unknown;
  reportedRssi: unknown;
  reportedSnr: unknown;
}

export type LiveEvent =
  | { event: "stage"; data: { runId: string; stage: string; elapsedMs: number; message: string } }
  | { event: "started"; data: { runId: string; decoderVersion: string; receiver: ReceiverDescriptor; configuredFrequencyHz: number; maxDurationSeconds: number; plan: ExplorationPlan } }
  | { event: "observation"; data: LiveObservation }
  | { event: "diagnostic"; data: { runId: string; stream: string; message: string } }
  | { event: "issue"; data: { runId: string; lineNumber: number; message: string; rawLine: string } }
  | { event: "ended"; data: { runId: string; outcome: string; exitCode: number | null; observationCount: number; diagnosticTail: string[]; journalPersisted: boolean; journalError: string | null } };

export type LiveState = "idle" | "preparing" | "starting_decoder" | "process_running" | "stopping" | "completed" | "failed" | "cleanup_uncertain";

export function parseLiveEvent(value: unknown): LiveEvent | null {
  if (typeof value !== "object" || value === null) return null;
  const event = value as { event?: unknown; data?: unknown };
  if (typeof event.event !== "string" || typeof event.data !== "object" || event.data === null) return null;
  const data = event.data as { runId?: unknown };
  if (typeof data.runId !== "string" || data.runId.length === 0) return null;
  if (!["stage", "started", "observation", "diagnostic", "issue", "ended"].includes(event.event)) return null;
  return value as LiveEvent;
}

export function isCurrentLiveEvent(event: LiveEvent, activeRunId: string | null): boolean {
  return activeRunId === null || event.data.runId === activeRunId;
}

export function calculateLiveDurations(
  startupStartedAt: number | null,
  startedAt: number | null,
  endedAt: number | null,
  now: number,
): { startupSeconds: number; listeningSeconds: number } {
  return {
    startupSeconds: startupStartedAt === null ? 0 : Math.max(0, ((startedAt ?? endedAt ?? now) - startupStartedAt) / 1000),
    listeningSeconds: startedAt === null ? 0 : Math.max(0, ((endedAt ?? now) - startedAt) / 1000),
  };
}

export async function startLiveExpedition(receiver: ReceiverDescriptor, profile: ExplorationProfileRequest, onEvent: (event: LiveEvent) => void) {
  const channel = new Channel<LiveEvent>();
  channel.onmessage = (message) => {
    const event = parseLiveEvent(message);
    if (event) onEvent(event);
    else console.error("Rejected malformed rtl_433 lifecycle event", message);
  };
  return invoke<string>("start_live_expedition", { request: { receiver, profile }, channel });
}

export function previewExplorationPlan(receiver: ReceiverDescriptor, profile: ExplorationProfileRequest): Promise<ExplorationPlan> {
  return invoke("preview_exploration_plan", { request: { receiver, profile } });
}

export function stopLiveExpedition(): Promise<void> {
  return invoke("stop_live_expedition");
}
