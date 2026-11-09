import { invoke } from "@tauri-apps/api/core";

export type IdentityQuality =
  | "unique_serial"
  | "duplicate_serial"
  | "missing_serial"
  | "descriptor_unavailable";

export type SelectionField = "usb_serial" | "enumeration_index" | "none";

export interface ReceiverIdentity {
  quality: IdentityQuality;
  selection_field: SelectionField;
  selection_value: string | null;
  warning: string | null;
}

export interface UsbDescriptor {
  manufacturer: string | null;
  product: string | null;
  serial: string | null;
  read_error: number | null;
}

export interface ReceiverDescriptor {
  index: number;
  name: string | null;
  usb: UsbDescriptor;
  identity: ReceiverIdentity;
  gainCapabilities?: {
    tuner: string | null;
    supportedGainsDb: number[] | null;
    readError: string | null;
  } | null;
}

export interface ReceiverScan {
  receivers: ReceiverDescriptor[];
}

export interface ReceiverCommandError {
  kind?: string;
  message?: string;
  symbol?: string;
}

export function scanReceivers(): Promise<ReceiverScan> {
  return invoke<ReceiverScan>("list_rtl_sdr_receivers");
}

export function receiverSelectionKey(receiver: ReceiverDescriptor): string {
  const value = receiver.identity.selection_value ?? receiver.index.toString();
  return `${receiver.identity.selection_field}:${value}`;
}

export function identityLabel(receiver: ReceiverDescriptor): string {
  switch (receiver.identity.quality) {
    case "unique_serial":
      return "USB serial · current scan candidate";
    case "duplicate_serial":
      return "Duplicate USB serial · snapshot only";
    case "missing_serial":
      return "No serial · temporary scan index";
    case "descriptor_unavailable":
      return "USB descriptors unavailable · temporary scan index";
  }
}

export function receiverErrorMessage(error: unknown): string {
  if (typeof error === "object" && error !== null && "message" in error) {
    const message = (error as ReceiverCommandError).message;
    if (message) return message;
  }
  return "The RTL-SDR library could not complete a read-only device scan.";
}
