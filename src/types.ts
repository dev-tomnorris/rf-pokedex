export type SourceKind = "synthetic_fixture" | "rtl_433_live";

export interface NormalizedObservation {
  source_kind: SourceKind;
  line_number: number;
  raw: Record<string, unknown>;
  observed_at?: string;
  model?: string;
  channel?: number;
  temperature_c?: number;
  battery_ok?: boolean;
}

export interface ParseIssue {
  line_number: number;
  message: string;
  raw_line: string;
}

export interface ParseResult {
  observations: NormalizedObservation[];
  issues: ParseIssue[];
  line_count: number;
}
