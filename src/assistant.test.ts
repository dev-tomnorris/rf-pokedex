import { describe, expect, it } from "vitest";
import { getAssistantConfig, sendAssistantMessage } from "./assistant";

describe("assistant frontend boundary", () => {
  it("does not pretend a browser-only test environment has a native provider", async () => {
    const config = await getAssistantConfig();
    expect(config.provider).toBe("ollama");
    await expect(sendAssistantMessage("conversation", "hello", () => undefined)).rejects.toThrow("Tauri desktop shell");
  });

  it("does not expose a credential in the persisted configuration shape", async () => {
    const config = await getAssistantConfig();
    expect(config).not.toHaveProperty("openaiApiKey");
    expect(config).toHaveProperty("openaiKeyConfigured", false);
  });
});
