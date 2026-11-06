import { Channel, invoke } from "@tauri-apps/api/core";
import type { CaptureRequest } from "./iqCapture";

const inTauri = () => typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
const defaultConfig: AssistantConfig = { provider: "ollama", ollamaEndpoint: "http://127.0.0.1:11434", ollamaModel: null, openaiModel: "gpt-4.1-mini", openaiKeyConfigured: false, contextMessageLimit: 24, contextCharLimit: 48000 };

export type AssistantProvider = "ollama" | "openai";
export interface AssistantConfig { provider: AssistantProvider; ollamaEndpoint: string; ollamaModel: string | null; openaiModel: string; openaiKeyConfigured: boolean; contextMessageLimit: number; contextCharLimit: number }
export interface AssistantConversation { conversationId: string; title: string; createdAtMs: number; updatedAtMs: number; messageCount: number }
export interface AssistantMessage { messageId: string; conversationId: string; role: "user" | "assistant"; content: string; provider: AssistantProvider | null; model: string | null; status: "complete" | "pending" | "canceled" | "failed"; sequenceNo: number; createdAtMs: number; sources?: ResearchSource[] }
export interface AssistantConversationDetail { conversation: AssistantConversation; messages: AssistantMessage[] }
export interface ProviderModel { id: string; label: string; sizeBytes: number | null; modifiedAt: string | null }
export interface ConnectionStatus { provider: AssistantProvider; model: string | null; ok: boolean; message: string }
export interface CurrentResearchContext { screen: string; recordType?: string | null; recordId?: string | null; label?: string | null }
export interface ResearchSource { citationId: string; sourceType: string; sourceId: string; title: string; available: boolean; authority: string; recordedAtMs?: number | null; frequencyHz?: number | null; summary: string; quality: string; navigationType?: string | null; navigationId?: string | null }
export interface ResearchContext { version: string; query: string; current: CurrentResearchContext | null; records: unknown[]; sources: ResearchSource[]; warnings: string[]; truncated: boolean }
export interface ResearchToolDefinition { name: string; description: string; inputSchema: unknown; readOnly: boolean }
export interface AgentCaptureProposal { investigationId: string; experimentId?: string | null; purpose: string; centerFrequencyHz: number; durationSeconds: 1 | 5 | 10; sampleRateHz?: number | null; receiverSerial?: string | null }
export interface ApprovedCapture { approvalToken: string; proposal: AgentCaptureProposal; request: CaptureRequest; expectedBytes: number }
export type AssistantEvent =
  | { event: "started"; data: { generationId: string; messageId: string; conversationId: string; provider: AssistantProvider; model: string } }
  | { event: "chunk"; data: { generationId: string; messageId: string; conversationId: string; text: string } }
  | { event: "finished"; data: { generationId: string; messageId: string; conversationId: string } }
  | { event: "failed"; data: { generationId: string; messageId: string; conversationId: string; message: string } }
  | { event: "canceled"; data: { generationId: string; messageId: string; conversationId: string } }
  | { event: "toolStarted"; data: { generationId: string; messageId: string; conversationId: string; tool: string; round: number } }
  | { event: "toolFinished"; data: { generationId: string; messageId: string; conversationId: string; tool: string; recordCount: number; sourceCount: number } }
  | { event: "proposal"; data: { generationId: string; messageId: string; conversationId: string; proposal: AgentCaptureProposal } };

export const getAssistantConfig = () => inTauri() ? invoke<AssistantConfig>("get_assistant_config") : Promise.resolve(defaultConfig);
export const saveAssistantConfig = (request: { provider: AssistantProvider; ollamaEndpoint: string; ollamaModel: string | null; openaiModel: string; openaiApiKey?: string; contextMessageLimit?: number; contextCharLimit?: number }) => inTauri() ? invoke<AssistantConfig>("save_assistant_config", { request }) : Promise.resolve({ ...defaultConfig, provider: request.provider, ollamaEndpoint: request.ollamaEndpoint, ollamaModel: request.ollamaModel, openaiModel: request.openaiModel });
export const listAssistantConversations = () => inTauri() ? invoke<AssistantConversation[]>("list_assistant_conversations") : Promise.resolve([]);
export const getAssistantConversation = (conversationId: string) => inTauri() ? invoke<AssistantConversationDetail | null>("get_assistant_conversation", { conversationId }) : Promise.resolve(null);
export const createAssistantConversation = (title?: string) => inTauri() ? invoke<string>("create_assistant_conversation", { title }) : Promise.resolve(`test-conversation-${Date.now()}`);
export const renameAssistantConversation = (conversationId: string, title: string) => inTauri() ? invoke<AssistantConversation>("rename_assistant_conversation", { conversationId, title }) : Promise.resolve({ conversationId, title, createdAtMs: 0, updatedAtMs: 0, messageCount: 0 });
export const deleteAssistantConversation = (conversationId: string) => inTauri() ? invoke<void>("delete_assistant_conversation", { conversationId }) : Promise.resolve();
export const listOllamaModels = (endpoint: string) => inTauri() ? invoke<ProviderModel[]>("list_ollama_models", { endpoint }) : Promise.resolve([]);
export const listOpenAiModels = () => inTauri() ? invoke<ProviderModel[]>("list_openai_models") : Promise.resolve([]);
export const testAssistantConnection = () => inTauri() ? invoke<ConnectionStatus>("test_assistant_connection") : Promise.resolve({ provider: "ollama" as const, model: null, ok: false, message: "Native desktop provider checks are unavailable in a browser test." });
export const cancelAssistantGeneration = (generationId?: string | null) => inTauri() ? invoke<void>("cancel_assistant_generation", { generationId: generationId ?? null }) : Promise.resolve();
export const listAssistantResearchTools = () => inTauri() ? invoke<ResearchToolDefinition[]>("list_assistant_research_tools") : Promise.resolve([]);
export const getAssistantResearchContext = (request: { query: string; current?: CurrentResearchContext | null; includeCurrent: boolean; resultLimit?: number }) => inTauri() ? invoke<ResearchContext>("get_assistant_research_context", { request }) : Promise.resolve({ version: "research-context-1", query: request.query, current: request.current ?? null, records: [], sources: [], warnings: ["Native research context is unavailable in a browser test."], truncated: false });
export const approveAgentCapture = (proposal: AgentCaptureProposal) => inTauri() ? invoke<ApprovedCapture>("approve_agent_capture", { proposal }) : Promise.reject(new Error("Capture approval requires the Tauri desktop shell."));

export function sendAssistantMessage(conversationId: string, content: string, onEvent: (event: AssistantEvent) => void, options: { currentContext?: CurrentResearchContext | null; shareResearchContext?: boolean; includeCurrentContext?: boolean } = {}) {
  if (!inTauri()) return Promise.reject(new Error("The assistant requires the Tauri desktop shell."));
  const channel = new Channel<AssistantEvent>();
  channel.onmessage = onEvent;
  return invoke<void>("send_assistant_message", { request: { conversationId, content, currentContext: options.currentContext ?? null, shareResearchContext: options.shareResearchContext ?? false, includeCurrentContext: options.includeCurrentContext ?? true }, channel });
}
