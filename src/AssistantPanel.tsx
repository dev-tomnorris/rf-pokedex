import { useEffect, useRef, useState, type CSSProperties, type PointerEvent as ReactPointerEvent } from "react";
import Markdown from "react-markdown";
import remarkGfm from "remark-gfm";
import { approveAgentCapture, cancelAssistantGeneration, createAssistantConversation, deleteAssistantConversation, getAssistantConversation, getAssistantConfig, getAssistantResearchContext, listAssistantConversations, renameAssistantConversation, sendAssistantMessage, type AgentCaptureProposal, type AssistantConversation, type AssistantEvent, type AssistantMessage, type CurrentResearchContext, type ResearchSource } from "./assistant";
import { startIqCapture } from "./iqCapture";

function assistantError(error: unknown): string { return typeof error === "object" && error !== null && "message" in error ? String((error as { message?: unknown }).message ?? "Assistant request failed") : String(error || "Assistant request failed"); }
const MAX_CONVERSATION_TITLE_CHARS = 80;
const CITATION_TOKEN = /\[(?:journal_session|observation|lab_capture|survey_candidate):[^\]\s]+\]/g;

function withoutCitationTokens(content: string): string { return content.replace(CITATION_TOKEN, "").replace(/\[unverified reference omitted\]/g, "").replace(/[ \t]{2,}/g, " ").trim(); }
function sourceNavigationLabel(source: ResearchSource): string { return source.navigationType === "journal_session" && source.sourceType !== "journal_session" ? `${source.title} · open parent Journal session` : source.title; }
function sourceMetadataLabel(source: ResearchSource): string { return `${sourceNavigationLabel(source)} · ${source.authority} · ${source.quality}${source.frequencyHz === null || source.frequencyHz === undefined ? "" : ` · ${source.frequencyHz / 1_000_000} MHz`}`; }

function openSource(source: ResearchSource) { window.dispatchEvent(new CustomEvent("rf-pokedex:open-research-source", { detail: source })); }

function SourceList({ sources, provisional = false }: { sources: ResearchSource[]; provisional?: boolean }) {
  if (sources.length === 0) return null;
  return <div className="assistant-message-sources"><strong>{provisional ? "Provisional sources" : "Sources"}</strong>{sources.map((source) => source.available && source.navigationId ? <button className="text-button" key={source.citationId} title={sourceMetadataLabel(source)} onClick={() => openSource(source)}>{sourceNavigationLabel(source)}</button> : <span key={source.citationId} title={sourceMetadataLabel(source)}>{source.title} <small>(reference only)</small></span>)}</div>;
}

function AssistantMarkdown({ content }: { content: string }) {
  return <Markdown remarkPlugins={[remarkGfm]} urlTransform={(url) => /^(?:https?:\/\/|mailto:)/i.test(url) ? url : ""} components={{ table: ({ children, ...props }) => <div className="assistant-markdown-table" role="region" aria-label="Markdown table" tabIndex={0}><table {...props}>{children}</table></div>, a: ({ children, href, ...props }) => <a {...props} href={href || undefined} target="_blank" rel="noreferrer">{children}</a> }}>{content}</Markdown>;
}

export function AssistantPanel({ open, width, onCollapse, onWidthChange, currentContext }: { open: boolean; width: number; onCollapse: () => void; onWidthChange: (width: number) => void; currentContext?: CurrentResearchContext | null }) {
  const [conversations, setConversations] = useState<AssistantConversation[]>([]);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [messages, setMessages] = useState<AssistantMessage[]>([]);
  const [draft, setDraft] = useState("");
  const [providerLabel, setProviderLabel] = useState("Configuring provider");
  const [providerReady, setProviderReady] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [renaming, setRenaming] = useState(false);
  const [renameDraft, setRenameDraft] = useState("");
  const [renameError, setRenameError] = useState<string | null>(null);
  const [shareResearchContext, setShareResearchContext] = useState(false);
  const [includeCurrentContext, setIncludeCurrentContext] = useState(true);
  const [sourcePreview, setSourcePreview] = useState<ResearchSource[]>([]);
  const [sourcePreviewBusy, setSourcePreviewBusy] = useState(false);
  const [provisionalSources, setProvisionalSources] = useState<ResearchSource[]>([]);
  const [provisionalMessageId, setProvisionalMessageId] = useState<string | null>(null);
  const [proposal, setProposal] = useState<AgentCaptureProposal | null>(null);
  const [toolActivity, setToolActivity] = useState<string[]>([]);
  const [captureStatus, setCaptureStatus] = useState<string | null>(null);
  const scrollRef = useRef<HTMLDivElement>(null);
  const selectedIdRef = useRef<string | null>(null);
  const generationRef = useRef<string | null>(null);

  const refresh = async (conversationId?: string) => {
    try {
      const [config, items] = await Promise.all([getAssistantConfig(), listAssistantConversations()]);
      setProviderLabel(`${config.provider === "ollama" ? "Ollama" : "OpenAI"} · ${config.provider === "ollama" ? config.ollamaModel ?? "no model selected" : config.openaiModel}`);
      setProviderReady(config.provider === "ollama" ? Boolean(config.ollamaModel) : config.openaiKeyConfigured && Boolean(config.openaiModel));
      setShareResearchContext(config.provider === "ollama");
      const safeItems = Array.isArray(items) ? items : [];
      setConversations(safeItems);
      const nextId = conversationId ?? selectedId ?? safeItems[0]?.conversationId;
      if (nextId) {
        const detail = await getAssistantConversation(nextId);
        selectedIdRef.current = nextId;
        setSelectedId(nextId);
        setMessages(detail?.messages ?? []);
      } else if (import.meta.env.MODE !== "test") {
        const createdId = await createAssistantConversation();
        await refresh(createdId);
      }
    } catch (requestError) { setError(assistantError(requestError)); }
  };

  useEffect(() => { if (import.meta.env.MODE !== "test") void refresh(); }, []);
  useEffect(() => {
    const handleConfigChanged = () => void refresh(selectedId ?? undefined);
    window.addEventListener("rf-pokedex:assistant-config-changed", handleConfigChanged);
    return () => window.removeEventListener("rf-pokedex:assistant-config-changed", handleConfigChanged);
  }, [selectedId]);
  useEffect(() => { if (scrollRef.current) scrollRef.current.scrollTop = scrollRef.current.scrollHeight; }, [messages]);

  const selectConversation = async (conversationId: string) => { selectedIdRef.current = conversationId; setError(null); setSourcePreview([]); setProvisionalSources([]); setProvisionalMessageId(null); setProposal(null); setCaptureStatus(null); setToolActivity([]); try { const detail = await getAssistantConversation(conversationId); setSelectedId(conversationId); setMessages(detail?.messages ?? []); } catch (requestError) { setError(assistantError(requestError)); } };
  const newConversation = async () => { try { const id = await createAssistantConversation(); await refresh(id); } catch (requestError) { setError(assistantError(requestError)); } };
  const beginRename = () => { const current = conversations.find((conversation) => conversation.conversationId === selectedId); if (!current) return; setRenameDraft(current.title); setRenameError(null); setRenaming(true); };
  const cancelRename = () => { setRenaming(false); setRenameDraft(""); setRenameError(null); };
  const saveRename = async () => {
    if (!selectedId) return;
    const title = renameDraft.trim();
    if (!title) { setRenameError("Conversation name cannot be empty."); return; }
    if ([...title].length > MAX_CONVERSATION_TITLE_CHARS) { setRenameError(`Conversation name must be ${MAX_CONVERSATION_TITLE_CHARS} characters or fewer.`); return; }
    try {
      const renamed = await renameAssistantConversation(selectedId, title);
      setConversations((current) => current.map((conversation) => conversation.conversationId === renamed.conversationId ? renamed : conversation));
      setRenaming(false); setRenameDraft(""); setRenameError(null);
    } catch (requestError) { setRenameError(assistantError(requestError)); }
  };
  const removeConversation = async () => { if (!selectedId || !window.confirm("Delete this conversation and its messages?")) return; try { await deleteAssistantConversation(selectedId); setSelectedId(null); selectedIdRef.current = null; setMessages([]); setSourcePreview([]); setProvisionalSources([]); setProvisionalMessageId(null); setProposal(null); setCaptureStatus(null); setToolActivity([]); await refresh(); } catch (requestError) { setError(assistantError(requestError)); } };
  const send = async () => {
    if (!selectedId || !draft.trim() || busy) return;
    const content = draft.trim();
    setDraft(""); setSourcePreview([]); setProvisionalSources([]); setProvisionalMessageId(null); setProposal(null); setCaptureStatus(null); setToolActivity([]); setError(null); setBusy(true);
    const localUser: AssistantMessage = { messageId: `local-${Date.now()}`, conversationId: selectedId, role: "user", content, provider: null, model: null, status: "complete", sequenceNo: messages.length, createdAtMs: Date.now() };
    setMessages((current) => [...current, localUser]);
    let assistantId: string | null = null;
    const conversationId = selectedId;
    const onEvent = (event: AssistantEvent) => {
      const isCurrentConversation = selectedIdRef.current === conversationId;
      if (event.event === "started") {
        assistantId = event.data.messageId;
        generationRef.current = event.data.generationId ?? assistantId;
        if (isCurrentConversation) { setProvisionalMessageId(assistantId); setMessages((current) => [...current, { messageId: assistantId!, conversationId, role: "assistant", content: "", provider: event.data.provider, model: event.data.model, status: "pending", sequenceNo: current.length, createdAtMs: Date.now(), sources: [] }]); }
      }
      if (event.event === "chunk" && isCurrentConversation && !(shareResearchContext && currentContext !== undefined)) setMessages((current) => current.map((message) => message.messageId === event.data.messageId ? { ...message, content: message.content + event.data.text } : message));
       if (event.event === "failed" && isCurrentConversation) { setError(event.data.message); setProposal(null); setCaptureStatus(null); setProvisionalSources([]); setProvisionalMessageId(null); }
        if (event.event === "canceled" && isCurrentConversation) { setMessages((current) => current.map((message) => message.messageId === event.data.messageId ? { ...message, status: "canceled" } : message)); setProposal(null); setCaptureStatus(null); setProvisionalSources([]); setProvisionalMessageId(null); }
       if (event.event === "toolStarted" && isCurrentConversation) setToolActivity((current) => [...current, `Reading ${event.data.tool} (round ${event.data.round})`].slice(-8));
       if (event.event === "toolFinished" && isCurrentConversation) setToolActivity((current) => [...current, `${event.data.tool}: ${event.data.recordCount} record(s), ${event.data.sourceCount} source(s)`].slice(-8));
       if (event.event === "proposal" && isCurrentConversation) setProposal(event.data.proposal);
    };
    try {
      if (currentContext === undefined) await sendAssistantMessage(conversationId, content, onEvent);
      else {
        if (shareResearchContext) {
          const context = await getAssistantResearchContext({ query: content, current: includeCurrentContext ? currentContext : null, includeCurrent: includeCurrentContext, resultLimit: 8 });
          setProvisionalSources(context.sources);
          setSourcePreview(context.sources);
        }
        await sendAssistantMessage(conversationId, content, onEvent, { currentContext, shareResearchContext, includeCurrentContext });
      }
      if (selectedIdRef.current === conversationId) await refresh(conversationId);
    } catch (requestError) { if (selectedIdRef.current === conversationId) { setError(assistantError(requestError)); await refresh(conversationId); } }
    finally { generationRef.current = null; setBusy(false); setProvisionalSources([]); setProvisionalMessageId(null); }
  };
  const approveProposal = async () => {
    if (!proposal || busy) return;
    setCaptureStatus("Validating the exact plan and current receiver..."); setError(null);
    try {
      const approved = await approveAgentCapture(proposal);
      setProposal(null); setCaptureStatus("Approved. Starting the supervised native I/Q capture...");
      await startIqCapture(approved.request, (event) => {
        if (event.event === "stage") setCaptureStatus(event.data.message);
        if (event.event === "started") setCaptureStatus(`Acquisition started on ${event.data.receiver.usb.serial ?? "the selected receiver"}.`);
        if (event.event === "ended") {
          const capture = event.data.capture;
          const success = event.data.outcome === "ended" && event.data.journalPersisted && capture !== null;
          setCaptureStatus(success ? "Acquisition completed and the verified Laboratory output is available." : `Acquisition ${event.data.outcome}; no successful output was claimed.`);
          if (success) openSource({ citationId: `lab_capture:${capture.captureId}`, sourceType: "lab_capture", sourceId: capture.captureId, title: capture.title, available: true, authority: "instrument-derived-record", recordedAtMs: capture.importedAtMs, frequencyHz: capture.centerFrequencyHz, summary: "Verified native I/Q output", quality: capture.integrity, navigationType: "lab_capture", navigationId: capture.captureId });
        }
      }, (message) => setCaptureStatus(message));
     } catch (requestError) { const message = assistantError(requestError); setProposal(null); setCaptureStatus(`Approval rejected: ${message}`); setError(message); }
  };
  const cancel = async () => { if (!busy) return; try { await cancelAssistantGeneration(generationRef.current); } catch (requestError) { setError(assistantError(requestError)); } };
  const inspectSources = async () => {
    if (!draft.trim() || !shareResearchContext) return;
    setSourcePreviewBusy(true); setError(null);
    try { const context = await getAssistantResearchContext({ query: draft.trim(), current: includeCurrentContext ? currentContext : null, includeCurrent: includeCurrentContext, resultLimit: 8 }); setSourcePreview(context.sources); }
    catch (requestError) { setError(assistantError(requestError)); }
    finally { setSourcePreviewBusy(false); }
  };
  const beginResize = (event: ReactPointerEvent<HTMLDivElement>) => {
    event.preventDefault();
    const startX = event.clientX;
    const startWidth = width;
    const minWidth = 300;
    const maxWidth = Math.min(560, Math.max(minWidth, window.innerWidth - 430));
    const move = (moveEvent: globalThis.PointerEvent) => onWidthChange(Math.min(maxWidth, Math.max(minWidth, startWidth + startX - moveEvent.clientX)));
    const stop = () => { window.removeEventListener("pointermove", move); window.removeEventListener("pointerup", stop); };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", stop, { once: true });
  };

  if (!open) return null;
  return <aside className="assistant-panel" aria-label="AI research assistant" style={{ "--assistant-panel-width": `${width}px` } as CSSProperties}>
    <div className="assistant-resize-handle" onPointerDown={beginResize} role="separator" aria-label="Resize AI research assistant" aria-orientation="vertical" />
    <header className="assistant-header"><div><p className="eyebrow">GLOBAL ASSISTANT</p><h2>Field companion</h2><span>{providerLabel}</span></div><div className="assistant-header-actions"><button className="text-button" onClick={() => void newConversation()}>New</button><button className="assistant-collapse" onClick={onCollapse} aria-label="Collapse AI research assistant">→</button></div></header>
    <div className="assistant-conversation-bar">{renaming ? <div className="assistant-rename"><label htmlFor="assistant-rename-input">Conversation name</label><input id="assistant-rename-input" value={renameDraft} autoFocus onChange={(event) => { setRenameDraft(event.target.value); setRenameError(null); }} onKeyDown={(event) => { if (event.key === "Escape") cancelRename(); if (event.key === "Enter") { event.preventDefault(); void saveRename(); } }} aria-describedby={renameError ? "assistant-rename-error" : undefined}/><div><button className="primary-button" onClick={() => void saveRename()}>Save name</button><button className="text-button" onClick={cancelRename}>Cancel</button></div>{renameError && <small id="assistant-rename-error" className="assistant-rename-error" role="alert">{renameError}</small>}</div> : <><label>Conversation<select value={selectedId ?? ""} onChange={(event) => void selectConversation(event.target.value)}><option value="" disabled>Select a conversation</option>{conversations.map((conversation) => <option key={conversation.conversationId} value={conversation.conversationId}>{conversation.title}</option>)}</select></label><button className="assistant-rename-button" onClick={beginRename} disabled={!selectedId || busy}>Rename</button></>}<button className="assistant-delete" onClick={() => void removeConversation()} disabled={!selectedId || busy} aria-label="Delete conversation">×</button></div>
     <div className="assistant-messages" ref={scrollRef} aria-live="polite">{messages.length === 0 && <div className="assistant-empty"><strong>Ask about your workbench.</strong><p>Opt in to bounded, source-linked research records when you need an evidence-grounded answer. Raw I/Q arrays are never attached.</p>{!selectedId && <button className="secondary-button" onClick={() => void newConversation()}>Start a conversation</button>}</div>}{messages.map((message) => <article key={message.messageId} className={`assistant-message ${message.role} ${message.status}`}><span>{message.role === "user" ? "YOU" : message.provider === "ollama" ? "OLLAMA" : "OPENAI"}</span><div className="assistant-message-content">{message.content ? <AssistantMarkdown content={message.role === "assistant" ? withoutCitationTokens(message.content) : message.content}/> : <p>{message.status === "pending" ? shareResearchContext ? "Retrieving verified sources…" : "Thinking…" : message.status === "canceled" ? "Generation canceled." : "No response was saved."}</p>}</div>{message.role === "assistant" && message.status === "complete" && <SourceList sources={message.sources ?? []}/>} {message.role === "assistant" && message.status === "pending" && message.messageId === provisionalMessageId && <SourceList sources={provisionalSources} provisional/>}{message.status === "failed" && <small>Generation failed</small>}</article>)}{toolActivity.length > 0 && <div className="assistant-tool-activity" aria-label="Research tool activity"><strong>Research activity</strong>{toolActivity.map((item, index) => <span key={`${item}-${index}`}>{item}</span>)}</div>}{proposal && <section className="assistant-proposal" aria-label="Proposed native I/Q capture"><p className="eyebrow">REVIEW REQUIRED · PROPOSAL, NOT A MEASUREMENT</p><h3>Bounded native I/Q capture</h3><p>{proposal.purpose}</p><dl><div><dt>Center</dt><dd>{(proposal.centerFrequencyHz / 1_000_000).toFixed(6)} MHz</dd></div><div><dt>Sample rate</dt><dd>{(proposal.sampleRateHz ?? 1_024_000).toLocaleString()} samples/s</dd></div><div><dt>Duration</dt><dd>{proposal.durationSeconds} seconds</dd></div><div><dt>Receiver</dt><dd>{proposal.receiverSerial ?? "Required: choose a unique USB serial"}</dd></div></dl><small>No receiver is activated until approval. The backend revalidates this exact plan and receiver immediately before starting.</small><div><button className="primary-button" onClick={() => void approveProposal()} disabled={!proposal.receiverSerial}>Approve &amp; Start</button><button className="text-button" onClick={() => { setProposal(null); setCaptureStatus("Proposal rejected by the user."); }}>Reject</button></div></section>}{captureStatus && <div className="assistant-operation-status" role="status"><strong>Acquisition status</strong><span>{captureStatus}</span></div>}{error && <div className="assistant-error" role="alert">{error}</div>}</div>
    <div className="assistant-context" aria-label="Research context sharing"><div><strong>Context</strong><span>{currentContext?.label ?? currentContext?.screen ?? "No screen record selected"}</span></div><label><input type="checkbox" checked={includeCurrentContext} onChange={(event) => setIncludeCurrentContext(event.target.checked)} /> include current screen</label><label><input type="checkbox" checked={shareResearchContext} onChange={(event) => setShareResearchContext(event.target.checked)} /> share bounded records</label>{shareResearchContext && <button className="text-button" onClick={() => void inspectSources()} disabled={!draft.trim() || sourcePreviewBusy}>{sourcePreviewBusy ? "Reading…" : "Inspect sources"}</button>}{sourcePreview.length > 0 && <div className="assistant-source-preview"><strong>Sources for this request</strong>{sourcePreview.map((source) => source.navigationId ? <button className="text-button" key={source.citationId} onClick={() => openSource(source)}>[{source.citationId}] {sourceMetadataLabel(source)}</button> : <span key={source.citationId}>[{source.citationId}] {sourceMetadataLabel(source)} (reference only)</span>)}</div>}</div>
    <div className="assistant-composer"><textarea value={draft} onChange={(event) => { setDraft(event.target.value); setSourcePreview([]); }} onKeyDown={(event) => { if (event.key === "Enter" && !event.shiftKey) { event.preventDefault(); void send(); } }} placeholder="Ask a research question…" rows={3} disabled={busy} aria-label="Message"/><div><small>{!providerReady ? "Configure a provider and model in Settings" : shareResearchContext ? "Bounded records are attached only when you opt in" : "Conversation-only request"}</small>{!providerReady && !busy ? <button className="secondary-button assistant-settings-link" onClick={() => window.dispatchEvent(new Event("rf-pokedex:open-settings"))}>Open Settings</button> : busy ? <button className="stop-button" onClick={() => void cancel()}>Cancel</button> : <button className="primary-button" onClick={() => void send()} disabled={!selectedId || !draft.trim()}>Send</button>}</div></div>
  </aside>;
}
