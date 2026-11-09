import { describe, expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import {
  identityLabel,
  receiverErrorMessage,
  receiverSelectionKey,
  scanReceivers,
  type ReceiverDescriptor,
} from "./receiverDiscovery";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

const invokeMock = vi.mocked(invoke);

function receiver(
  overrides: Partial<ReceiverDescriptor> = {},
): ReceiverDescriptor {
  return {
    index: 0,
    name: "RTL2838UHIDIR",
    usb: {
      manufacturer: "Fixture manufacturer",
      product: "Fixture product",
      serial: "SERIAL-A",
      read_error: null,
    },
    identity: {
      quality: "unique_serial",
      selection_field: "usb_serial",
      selection_value: "SERIAL-A",
      warning: null,
    },
    ...overrides,
  };
}

describe("receiver discovery boundary", () => {
  it("mocks the typed Tauri command and returns zero devices", async () => {
    invokeMock.mockResolvedValueOnce({ receivers: [] });
    await expect(scanReceivers()).resolves.toEqual({ receivers: [] });
    expect(invokeMock).toHaveBeenCalledWith("list_rtl_sdr_receivers");
  });

  it("keeps distinct receiver selection keys separate", () => {
    expect(receiverSelectionKey(receiver())).toBe("usb_serial:SERIAL-A");
    expect(
      receiverSelectionKey(
        receiver({
          index: 1,
          identity: {
            quality: "unique_serial",
            selection_field: "usb_serial",
            selection_value: "SERIAL-B",
            warning: null,
          },
        }),
      ),
    ).toBe("usb_serial:SERIAL-B");
  });

  it("preserves reported tuner capabilities from the native payload", async () => {
    invokeMock.mockResolvedValueOnce({
      receivers: [receiver({
        gainCapabilities: {
          tuner: "E4000",
          supportedGainsDb: [-1, 1.5, 14],
          readError: null,
        },
      })],
    });
    const scan = await scanReceivers();
    expect(scan.receivers[0].gainCapabilities).toEqual({
      tuner: "E4000",
      supportedGainsDb: [-1, 1.5, 14],
      readError: null,
    });
  });

  it("labels ambiguous and descriptor-limited identities honestly", () => {
    const duplicate = receiver({
      identity: {
        quality: "duplicate_serial",
        selection_field: "enumeration_index",
        selection_value: "0",
        warning:
          "USB serial is duplicated in this scan; selection is snapshot-only.",
      },
    });
    expect(identityLabel(duplicate)).toContain("Duplicate USB serial");
    expect(receiverSelectionKey(duplicate)).toBe("enumeration_index:0");
    expect(
      receiverErrorMessage({
        kind: "library_unavailable",
        message: "missing librtlsdr",
      }),
    ).toBe("missing librtlsdr");
    expect(receiverErrorMessage({ kind: "enumeration_failed" })).toContain(
      "could not complete",
    );
  });
});
