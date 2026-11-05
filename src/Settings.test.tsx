import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, describe, expect, it, vi } from "vitest";
import { Settings } from "./Settings";

const mocks = vi.hoisted(() => ({ getAssistantConfig: vi.fn(), saveAssistantConfig: vi.fn() }));
vi.mock("./assistant", () => ({ ...mocks, listOllamaModels: vi.fn(), listOpenAiModels: vi.fn(), testAssistantConnection: vi.fn() }));

let root: Root | undefined;
let container: HTMLDivElement;
(globalThis as typeof globalThis & { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

function setInputValue(input: HTMLInputElement, value: string) {
  const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set;
  setter?.call(input, value);
  input.dispatchEvent(new Event("input", { bubbles: true }));
}

afterEach(() => { if (root) act(() => root?.unmount()); root = undefined; container?.remove(); vi.clearAllMocks(); });

describe("AI settings", () => {
  it("restores and saves a remote Ollama endpoint and selected model", async () => {
    const config = { provider: "ollama", ollamaEndpoint: "https://dgx.example.test:11434", ollamaModel: "qwen3-coder-next:latest", openaiModel: "gpt-4.1-mini", openaiKeyConfigured: false, contextMessageLimit: 24, contextCharLimit: 48000 };
    mocks.getAssistantConfig.mockResolvedValue(config);
    mocks.saveAssistantConfig.mockResolvedValue(config);
    container = document.createElement("div"); document.body.appendChild(container); root = createRoot(container);
    await act(async () => { root?.render(<Settings />); await Promise.resolve(); });
     const endpoint = [...container.querySelectorAll<HTMLInputElement>("input")].find((input) => input.value === config.ollamaEndpoint)!;
     expect(endpoint.value).toBe(config.ollamaEndpoint);
     const model = container.querySelector<HTMLSelectElement>("select[name='ollama-model']") ?? [...container.querySelectorAll<HTMLSelectElement>("select")].find((select) => select.value === config.ollamaModel);
     expect(model?.value).toBe(config.ollamaModel);
    act(() => setInputValue(endpoint, "https://remote.example.test:11434"));
    const saveButton = [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Save settings"));
    await act(async () => { saveButton?.click(); await Promise.resolve(); });
    expect(mocks.saveAssistantConfig).toHaveBeenCalledWith(expect.objectContaining({ ollamaEndpoint: "https://remote.example.test:11434", ollamaModel: config.ollamaModel }));
  });
});
