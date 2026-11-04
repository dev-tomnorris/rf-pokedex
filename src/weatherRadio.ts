import { Channel, invoke } from "@tauri-apps/api/core";
import type { ReceiverDescriptor } from "./receiverDiscovery";

export const WEATHER_FREQUENCY_HZ = 162_450_000;
export const WEATHER_CHANNELS_HZ = [162_400_000, 162_425_000, 162_450_000, 162_475_000, 162_500_000, 162_525_000, 162_550_000] as const;

export interface WeatherRadioPlan {
  engine: "rtl-sdr-tools";
  profileId: string;
  profileVersion: number;
  frequenciesHz: number[];
  hopping: false;
  dwellSeconds: null;
  sampleRateHz: number;
  coverageKind: "fixed";
  coverageNote: string;
  mode: "NFM";
  demodulator: "rtl_fm";
  audioBackend: string;
  audioFormat: string;
  audioRateHz: number;
  durationSeconds: number;
  provenanceNote: string;
}

export function weatherChannelLabel(frequencyHz: number): string {
  return `${(frequencyHz / 1_000_000).toFixed(3)} MHz`;
}

export type WeatherEvent =
  | { event: "stage"; data: { runId: string; stage: string; elapsedMs: number; message: string } }
  | { event: "started"; data: { runId: string; receiver: ReceiverDescriptor; plan: WeatherRadioPlan; backendVersion: string } }
  | { event: "audioStatus"; data: { runId: string; status: string; message: string } }
  | { event: "diagnostic"; data: { runId: string; stream: string; message: string } }
  | { event: "ended"; data: { runId: string; outcome: string; exitCode: number | null; audioStatus: string; diagnosticTail: string[]; journalPersisted: boolean; journalError: string | null } };

export interface WeatherStatus {
  runId: string;
  state: "active" | "terminal" | "unknown";
  outcome: string | null;
  audioStatus: string | null;
  diagnostics: string[];
}

export function parseWeatherEvent(value: unknown): WeatherEvent | null {
  if (typeof value !== "object" || value === null) return null;
  const event = value as { event?: unknown; data?: unknown };
  if (typeof event.event !== "string" || typeof event.data !== "object" || event.data === null) return null;
  const data = event.data as { runId?: unknown };
  if (typeof data.runId !== "string" || !data.runId) return null;
  if (!["stage", "started", "audioStatus", "diagnostic", "ended"].includes(event.event)) return null;
  return value as WeatherEvent;
}

export async function startWeatherRadio(receiver: ReceiverDescriptor, durationSeconds: number | undefined, onEvent: (event: WeatherEvent) => void, frequencyHz = WEATHER_FREQUENCY_HZ): Promise<string> {
  const channel = new Channel<WeatherEvent>();
  channel.onmessage = (message) => { const event = parseWeatherEvent(message); if (event) onEvent(event); };
  return invoke("start_weather_radio", { request: { receiver, durationSeconds, frequencyHz }, channel });
}

export function stopWeatherRadio(): Promise<void> { return invoke("stop_weather_radio"); }

export function getWeatherRadioStatus(runId: string): Promise<WeatherStatus> {
  return invoke("get_weather_radio_status", { runId });
}

export function recoveredWeatherLiveState(outcome: string | null): "failed" | "completed" {
  return outcome === "failed" ? "failed" : "completed";
}
