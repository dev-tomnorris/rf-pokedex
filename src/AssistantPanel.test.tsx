import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, describe, expect, it, vi } from "vitest";
import { AssistantPanel } from "./AssistantPanel";
import type { AssistantConversation, AssistantConversationDetail } from "./assistant";

const config = { provider: "ollama" as const, ollamaEndpoint: "http://dgx.local:11434", ollamaModel: "qwen3-coder-next:latest", openaiModel: "gpt-4.1-mini", openaiKeyConfigured: false, contextMessageLimit: 24, contextCharLimit: 48000 };
const conversation: AssistantConversation = { conversationId: "conversation-1", title: "New research conversation", createdAtMs: 1, updatedAtMs: 1, messageCount: 0 };
const detail: AssistantConversationDetail = { conversation, messages: [] };
const mocks = vi.hoisted(() => ({
  getAssistantConfig: vi.fn(),
  listAssistantConversations: vi.fn(),
  getAssistantConversation: vi.fn(),
  createAssistantConversation: vi.fn(),
  renameAssistantConversation: vi.fn(),
  deleteAssistantConversation: vi.fn(),
  sendAssistantMessage: vi.fn(),
  cancelAssistantGeneration: vi.fn(),
}));

vi.mock("./assistant", () => mocks);

let root: Root | undefined;
let container: HTMLDivElement;
(globalThis as typeof globalThis & { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

function setText(element: HTMLTextAreaElement, value: string) {
  const setter = Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, "value")?.set;
  setter?.call(element, value);
  element.dispatchEvent(new Event("input", { bubbles: true }));
}
function setInput(element: HTMLInputElement, value: string) {
  const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set;
  setter?.call(element, value);
  element.dispatchEvent(new Event("input", { bubbles: true }));
}
function setSelect(element: HTMLSelectElement, value: string) {
  const setter = Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value")?.set;
  setter?.call(element, value);
  element.dispatchEvent(new Event("change", { bubbles: true }));
}
const flush = () => new Promise<void>((resolve) => setTimeout(resolve, 0));

afterEach(() => {
  if (root) act(() => root?.unmount());
  root = undefined;
  container?.remove();
  vi.clearAllMocks();
});

function renderPanel(open = true) {
  container = document.createElement("div");
  document.body.appendChild(container);
  root = createRoot(container);
  act(() => root?.render(<AssistantPanel open={open} width={380} onCollapse={vi.fn()} onWidthChange={vi.fn()} />));
}

describe("global assistant panel", () => {
  it("allows typing before a conversation exists and offers direct creation", () => {
    renderPanel();
    const input = container.querySelector<HTMLTextAreaElement>("textarea[aria-label='Message']")!;
    expect(input.disabled).toBe(false);
    act(() => setText(input, "Explain the difference between sample rate and bandwidth."));
    expect(input.value).toContain("sample rate");
    expect(container.textContent).toContain("Configure a provider and model in Settings");
    expect(container.textContent).toContain("Start a conversation");
  });

  it("creates a conversation, sends a message, and renders streamed chunks", async () => {
    mocks.getAssistantConfig.mockResolvedValue(config);
    mocks.listAssistantConversations.mockResolvedValue([conversation]);
    mocks.getAssistantConversation.mockResolvedValue(detail);
    mocks.createAssistantConversation.mockResolvedValue(conversation.conversationId);
    let sent = false;
    mocks.getAssistantConversation.mockImplementation(async () => sent ? { ...detail, messages: [{ messageId: "assistant-1", conversationId: conversation.conversationId, role: "assistant", content: "**A measured explanation.**", provider: "ollama", model: config.ollamaModel, status: "complete", sequenceNo: 1, createdAtMs: 2 }] } : detail);
    mocks.sendAssistantMessage.mockImplementation(async (_id: string, _content: string, onEvent: (event: unknown) => void) => {
      sent = true;
      onEvent({ event: "started", data: { messageId: "assistant-1", provider: "ollama", model: config.ollamaModel } });
      onEvent({ event: "chunk", data: { messageId: "assistant-1", text: "**A measured " } });
      onEvent({ event: "chunk", data: { messageId: "assistant-1", text: "explanation.**" } });
      onEvent({ event: "finished", data: { messageId: "assistant-1" } });
    });
    renderPanel();
    const startButton = [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Start a conversation"));
    await act(async () => { startButton?.click(); await flush(); await flush(); });
    const input = container.querySelector<HTMLTextAreaElement>("textarea[aria-label='Message']")!;
    act(() => setText(input, "What is a waterfall?"));
    const sendButton = [...container.querySelectorAll("button")].find((button) => button.textContent === "Send");
    await act(async () => { sendButton?.click(); await flush(); await flush(); });
    expect(mocks.sendAssistantMessage).toHaveBeenCalledWith(conversation.conversationId, "What is a waterfall?", expect.any(Function));
    expect(container.textContent).toContain("A measured explanation.");
    expect(container.querySelector(".assistant-message-content strong")?.textContent).toBe("A measured explanation.");
  });

  it("keeps draft state through collapse and reopen and exposes provider failures for retry", async () => {
    mocks.getAssistantConfig.mockResolvedValue(config);
    mocks.listAssistantConversations.mockResolvedValue([conversation]);
    mocks.getAssistantConversation.mockResolvedValue(detail);
    mocks.createAssistantConversation.mockResolvedValue(conversation.conversationId);
    mocks.sendAssistantMessage.mockRejectedValue(new Error("Could not reach Ollama"));
    renderPanel();
    const startButton = [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Start a conversation"));
    await act(async () => { startButton?.click(); await flush(); await flush(); });
    const input = container.querySelector<HTMLTextAreaElement>("textarea[aria-label='Message']")!;
    act(() => setText(input, "Retry me"));
    const rerender = root!;
    act(() => rerender.render(<AssistantPanel open={false} width={380} onCollapse={vi.fn()} onWidthChange={vi.fn()} />));
    act(() => rerender.render(<AssistantPanel open width={380} onCollapse={vi.fn()} onWidthChange={vi.fn()} />));
    expect(container.querySelector<HTMLTextAreaElement>("textarea[aria-label='Message']")?.value).toBe("Retry me");
    const sendButton = [...container.querySelectorAll("button")].find((button) => button.textContent === "Send");
    await act(async () => { sendButton?.click(); await flush(); await flush(); });
    expect(container.textContent).toContain("Could not reach Ollama");
  });

  it("renames the selected conversation, validates names, and preserves its messages", async () => {
    const existingMessage = { messageId: "message-1", conversationId: conversation.conversationId, role: "user" as const, content: "Keep this message", provider: null, model: null, status: "complete" as const, sequenceNo: 0, createdAtMs: 2 };
    mocks.getAssistantConfig.mockResolvedValue(config);
    mocks.listAssistantConversations.mockResolvedValue([{ ...conversation, messageCount: 1 }]);
    mocks.getAssistantConversation.mockResolvedValue({ ...detail, messages: [existingMessage] });
    mocks.createAssistantConversation.mockResolvedValue(conversation.conversationId);
    mocks.renameAssistantConversation.mockResolvedValue({ ...conversation, title: "Field notes", messageCount: 1 });
    renderPanel();
    const startButton = [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Start a conversation"));
    await act(async () => { startButton?.click(); await flush(); await flush(); });
    const renameButton = [...container.querySelectorAll("button")].find((button) => button.textContent === "Rename")!;
    act(() => renameButton.click());
    const nameInput = container.querySelector<HTMLInputElement>("#assistant-rename-input")!;
    expect(nameInput.value).toBe(conversation.title);
    act(() => setInput(nameInput, " "));
    const saveButton = [...container.querySelectorAll("button")].find((button) => button.textContent === "Save name")!;
    await act(async () => { saveButton.click(); await flush(); });
    expect(container.textContent).toContain("Conversation name cannot be empty.");
    act(() => setInput(nameInput, "x".repeat(81)));
    await act(async () => { saveButton.click(); await flush(); });
    expect(container.textContent).toContain("80 characters or fewer");
    act(() => setInput(nameInput, "Field notes"));
    await act(async () => { saveButton.click(); await flush(); });
    expect(mocks.renameAssistantConversation).toHaveBeenCalledWith(conversation.conversationId, "Field notes");
    expect(container.querySelector(`option[value="${conversation.conversationId}"]`)?.textContent).toBe("Field notes");
    expect(container.textContent).toContain("Keep this message");
    act(() => [...container.querySelectorAll("button")].find((button) => button.textContent === "Rename")?.click());
    act(() => container.querySelector<HTMLInputElement>("#assistant-rename-input")?.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true })));
    expect(container.querySelector("#assistant-rename-input")).toBeNull();
  });

  it("renders GFM Markdown safely during a streamed response", async () => {
    const markdown = "# Heading\n\n- **bold** item\n- _italic_ item\n\n| Band | Mode |\n| --- | --- |\n| 97.7 MHz | NFM |\n\n```text\nrtl_fm --freq 97700000\n```\n\n[safe](https://example.com/rf) [unsafe](javascript:alert(1))\n\n<img src=x onerror=alert(1)>";
    mocks.getAssistantConfig.mockResolvedValue(config);
    mocks.listAssistantConversations.mockResolvedValue([conversation]);
    mocks.getAssistantConversation.mockResolvedValue({ ...detail, messages: [{ messageId: "assistant-1", conversationId: conversation.conversationId, role: "assistant", content: markdown, provider: "ollama", model: config.ollamaModel, status: "complete", sequenceNo: 1, createdAtMs: 2 }] });
    mocks.createAssistantConversation.mockResolvedValue(conversation.conversationId);
    renderPanel();
    const startButton = [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Start a conversation"));
    await act(async () => { startButton?.click(); await flush(); await flush(); });
    expect(container.querySelector("h1")?.textContent).toBe("Heading");
    expect(container.querySelector(".assistant-markdown-table")?.getAttribute("role")).toBe("region");
    expect(container.querySelector(".assistant-markdown-table table")?.textContent).toContain("97.7 MHz");
    expect(container.querySelector("pre")?.textContent).toContain("rtl_fm");
    expect(container.querySelector(".assistant-markdown-table table")?.parentElement).toBe(container.querySelector(".assistant-markdown-table"));
    expect(container.querySelector("a[href='https://example.com/rf']")?.getAttribute("rel")).toBe("noreferrer");
    expect(container.querySelector("a[href^='javascript:']")).toBeNull();
    expect(container.querySelector("a[href^='data:']")).toBeNull();
    expect(container.querySelector("[onerror]")).toBeNull();
    expect(container.querySelector("script")).toBeNull();
  });

  it("keeps a switched conversation selected while an earlier generation finishes", async () => {
    const secondConversation = { ...conversation, conversationId: "conversation-2", title: "Second conversation" };
    let finishGeneration: (() => void) | undefined;
    mocks.getAssistantConfig.mockResolvedValue(config);
    mocks.listAssistantConversations.mockResolvedValue([conversation, secondConversation]);
    mocks.createAssistantConversation.mockResolvedValue(conversation.conversationId);
    mocks.getAssistantConversation.mockImplementation(async (id: string) => id === secondConversation.conversationId ? { conversation: secondConversation, messages: [{ messageId: "second-message", conversationId: id, role: "user", content: "Second conversation content", provider: null, model: null, status: "complete", sequenceNo: 0, createdAtMs: 2 }] } : detail);
    mocks.sendAssistantMessage.mockImplementation(async (_id: string, _content: string, onEvent: (event: unknown) => void) => {
      onEvent({ event: "started", data: { messageId: "assistant-1", generationId: "generation-1", provider: "ollama", model: config.ollamaModel } });
      await new Promise<void>((resolve) => { finishGeneration = () => { onEvent({ event: "finished", data: { messageId: "assistant-1", generationId: "generation-1" } }); resolve(); }; });
    });
    renderPanel();
    const startButton = [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Start a conversation"));
    await act(async () => { startButton?.click(); await flush(); await flush(); });
    const input = container.querySelector<HTMLTextAreaElement>("textarea[aria-label='Message']")!;
    act(() => setText(input, "Keep generation scoped."));
    await act(async () => { container.querySelector<HTMLButtonElement>("button.primary-button")?.click(); await flush(); });
    const selector = container.querySelector<HTMLSelectElement>(".assistant-conversation-bar select")!;
    await act(async () => { setSelect(selector, secondConversation.conversationId); await flush(); });
    expect(selector.value).toBe(secondConversation.conversationId);
    expect(container.textContent).toContain("Second conversation content");
    await act(async () => { finishGeneration?.(); await flush(); await flush(); });
    expect(container.querySelector<HTMLSelectElement>(".assistant-conversation-bar select")?.value).toBe(secondConversation.conversationId);
    expect(container.textContent).toContain("Second conversation content");
  });
});
