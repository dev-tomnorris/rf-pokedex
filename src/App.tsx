import { useEffect, useRef, useState } from "react";
import sampleJsonl from "./fixtures/sample-observations.jsonl?raw";
import emptyJsonl from "./fixtures/empty.jsonl?raw";
import { parseSyntheticJsonl } from "./fixtureParser";
import { formatObservationDate } from "./formatDate";
import {
  identityLabel,
  receiverErrorMessage,
  receiverSelectionKey,
  scanReceivers,
  type ReceiverDescriptor,
  type ReceiverScan,
} from "./receiverDiscovery";
import {
  startLiveExpedition,
  stopLiveExpedition,
  isCurrentLiveEvent,
  type LiveEvent,
  type LiveObservation,
  type LiveState,
  calculateLiveDurations,
  type ExplorationPlan,
  type ExplorationProfileId,
  type ExplorationProfileRequest,
} from "./liveExpedition";
import { createDiscovery, getDiscovery, getJournalSession, listDiscoveries, listJournalSessions, type Discovery, type DiscoveryDetail, type EvidenceLabel, type JournalObservation, type JournalSession, type JournalSessionDetail } from "./journal";
import { getWeatherRadioStatus, recoveredWeatherLiveState, startWeatherRadio, stopWeatherRadio, type WeatherEvent, type WeatherRadioPlan } from "./weatherRadio";
import type { NormalizedObservation, ParseResult } from "./types";

type View = "explore" | "collection" | "journal";
type ReceiverStatus = "idle" | "loading" | "ready" | "error";

function liveErrorMessage(error: unknown): string {
  if (typeof error === "object" && error !== null && "message" in error) {
    const message = (error as { message?: string }).message;
    if (message) return message;
  }
  return "The live expedition could not start. Rescan the receiver and try again.";
}

function journalErrorMessage(error: unknown): string {
  if (typeof error === "object" && error !== null && "message" in error) {
    const message = (error as { message?: string }).message;
    if (message) return message;
  }
  return "The local Journal could not be read. Confirm the desktop shell can access its application-local data directory.";
}

function journalOutcomeLabel(outcome: JournalSession["outcome"]): string {
  switch (outcome) {
    case "stopped": return "MANUALLY STOPPED";
    case "ended": return "NATURALLY COMPLETED";
    case "timeout": return "TIME LIMIT";
    case "failed": return "FAILED";
    case "cleanup_uncertain": return "CLEANUP UNCERTAIN";
    case "interrupted": return "INTERRUPTED / RECOVERY";
    default: return "IN PROGRESS";
  }
}

function configuredFrequencyLabel(frequency: number | null): string {
  return frequency === null ? "frequency unknown" : `${frequency / 1_000_000} MHz`;
}

function SourceBadge() {
  return (
    <span className="source-badge">
      <span className="source-dot" />
      SYNTHETIC DEMO
    </span>
  );
}

function RealDiscoveryBadge() {
  return (
    <span className="source-badge real-source-badge">
      <span className="source-dot" />
      Real decoder / rtl_433 · curated
    </span>
  );
}

function App() {
  const [view, setView] = useState<View>("explore");
  const [result, setResult] = useState<ParseResult | null>(null);
  const [selected, setSelected] = useState<NormalizedObservation | null>(null);
  const [loading, setLoading] = useState(false);
  const [receiverStatus, setReceiverStatus] = useState<ReceiverStatus>("idle");
  const [receiverScan, setReceiverScan] = useState<ReceiverScan | null>(null);
  const [receiverError, setReceiverError] = useState<string | null>(null);
  const [selectedReceiverKey, setSelectedReceiverKey] = useState<string | null>(null);
  const [liveState, setLiveState] = useState<LiveState>("idle");
  const [liveRunId, setLiveRunId] = useState<string | null>(null);
  const [liveObservations, setLiveObservations] = useState<LiveObservation[]>([]);
  const [liveIssues, setLiveIssues] = useState<string[]>([]);
  const [liveDiagnostics, setLiveDiagnostics] = useState<string[]>([]);
  const [liveStartedAt, setLiveStartedAt] = useState<number | null>(null);
  const [liveStartupStartedAt, setLiveStartupStartedAt] = useState<number | null>(null);
  const [liveEndedAt, setLiveEndedAt] = useState<number | null>(null);
  const [liveDecoderVersion, setLiveDecoderVersion] = useState<string | null>(null);
  const [liveReceiverSnapshot, setLiveReceiverSnapshot] = useState<ReceiverDescriptor | null>(null);
  const [liveJournalPersisted, setLiveJournalPersisted] = useState<boolean | null>(null);
  const [liveJournalError, setLiveJournalError] = useState<string | null>(null);
  const [profile, setProfile] = useState<ExplorationProfileRequest>({ profileId: "wireless_433_fixed" });
  const [livePlan, setLivePlan] = useState<ExplorationPlan | null>(null);
  const [expeditionMode, setExpeditionMode] = useState<"wireless" | "weather">("wireless");
  const [weatherPlan, setWeatherPlan] = useState<WeatherRadioPlan | null>(null);
  const [weatherBackendVersion, setWeatherBackendVersion] = useState<string | null>(null);
  const [weatherAudioStatus, setWeatherAudioStatus] = useState<string | null>(null);
  const [journalSessions, setJournalSessions] = useState<JournalSession[]>([]);
  const [journalLoading, setJournalLoading] = useState(true);
  const [journalError, setJournalError] = useState<string | null>(null);
  const [journalDetail, setJournalDetail] = useState<JournalSessionDetail | null>(null);
  const [selectedRunId, setSelectedRunId] = useState<string | null>(null);
  const [discoveries, setDiscoveries] = useState<Discovery[]>([]);
  const [discoveriesLoaded, setDiscoveriesLoaded] = useState(false);
  const [discoveryDetail, setDiscoveryDetail] = useState<DiscoveryDetail | null>(null);
  const [discoveryComposer, setDiscoveryComposer] = useState<JournalObservation[] | null>(null);
  const [discoveryError, setDiscoveryError] = useState<string | null>(null);
  const liveRunRef = useRef<string | null>(null);
  const [, refreshElapsed] = useState(0);

  useEffect(() => {
    if (!liveStartupStartedAt || liveState === "completed" || liveState === "failed" || liveState === "cleanup_uncertain" || liveState === "idle") return;
    const timer = window.setInterval(() => refreshElapsed((value) => value + 1), 250);
    return () => window.clearInterval(timer);
  }, [liveStartupStartedAt, liveState]);

  useEffect(() => {
    const active = liveState === "preparing" || liveState === "starting_decoder" || liveState === "process_running" || liveState === "stopping";
    if (expeditionMode !== "weather" || !liveRunId || !active) return;
    let cancelled = false;
    const reconcile = async () => {
      try {
        const status = await getWeatherRadioStatus(liveRunId);
        if (cancelled || status.state !== "terminal" || liveRunRef.current !== status.runId) return;
        setLiveEndedAt(Date.now());
        setWeatherAudioStatus(status.audioStatus);
        setLiveDiagnostics((current) => [...current, ...status.diagnostics, "Recovered terminal Weather Radio status from the backend."].slice(-12));
        setLiveState(recoveredWeatherLiveState(status.outcome));
      } catch {
        // The lifecycle channel remains the primary path; transient status reads are best effort.
      }
    };
    void reconcile();
    const timer = window.setInterval(() => void reconcile(), 500);
    return () => { cancelled = true; window.clearInterval(timer); };
  }, [expeditionMode, liveRunId, liveState]);

  useEffect(() => {
    if (view !== "journal") return;
    let active = true;
    setJournalLoading(true);
    void Promise.resolve(listJournalSessions()).then((sessions) => {
      if (active) { setJournalSessions(sessions); setJournalError(null); }
    }).catch((error) => {
      if (active) setJournalError(journalErrorMessage(error));
    }).finally(() => { if (active) setJournalLoading(false); });
    return () => { active = false; };
  }, [view, liveState]);

  useEffect(() => {
    if (view !== "collection") return;
    let active = true;
    void listDiscoveries().then((items) => { if (active) { setDiscoveries(items); setDiscoveriesLoaded(true); setDiscoveryError(null); } }).catch((error) => { if (active) setDiscoveryError(journalErrorMessage(error)); });
    return () => { active = false; };
  }, [view, journalDetail]);

  const loadFixture = (fixture: string = sampleJsonl) => {
    setLoading(true);
    window.setTimeout(() => {
      setResult(parseSyntheticJsonl(fixture));
      setLoading(false);
      setView("explore");
    }, 220);
  };

  const observations = result?.observations ?? [];
  const issues = result?.issues ?? [];
  const refreshReceivers = async () => {
    setReceiverStatus("loading");
    setReceiverError(null);
    setSelectedReceiverKey(null);
    try {
      setReceiverScan(await scanReceivers());
      setReceiverStatus("ready");
    } catch (error) {
      setReceiverScan(null);
      setReceiverStatus("error");
      setReceiverError(receiverErrorMessage(error));
    }
  };

  const selectedReceiver = receiverScan?.receivers.find(
    (receiver) => receiverSelectionKey(receiver) === selectedReceiverKey,
  ) ?? null;

  const startLive = async () => {
    if (!selectedReceiver || liveState === "preparing" || liveState === "starting_decoder" || liveState === "process_running" || liveState === "stopping") return;
    setLiveState("preparing");
    setLiveObservations([]);
    setLiveIssues([]);
    setLiveDiagnostics([]);
    setLiveRunId(null);
    liveRunRef.current = null;
    setLiveStartedAt(null);
    setLiveStartupStartedAt(Date.now());
    setLiveEndedAt(null);
    setLiveDecoderVersion(null);
    setLiveReceiverSnapshot(null);
    setLiveJournalPersisted(null);
     setLiveJournalError(null);
     setLivePlan(null);
     setWeatherPlan(null);
     setWeatherBackendVersion(null);
     setWeatherAudioStatus(null);
     if (expeditionMode === "weather") {
       try {
         const runId = await startWeatherRadio(selectedReceiver, 60, (event: WeatherEvent) => {
           if (liveRunRef.current && liveRunRef.current !== event.data.runId) return;
           if (event.event === "stage") {
             liveRunRef.current = event.data.runId;
             if (event.data.stage === "stopping") setLiveState("stopping");
             setLiveDiagnostics((current) => [...current, `[${event.data.stage}] ${event.data.message} (${event.data.elapsedMs} ms)`].slice(-16));
           } else if (event.event === "started") {
             liveRunRef.current = event.data.runId;
             setLiveRunId(event.data.runId); setLiveStartedAt(Date.now()); setLiveState("process_running");
             setLiveReceiverSnapshot(event.data.receiver); setWeatherPlan(event.data.plan); setWeatherBackendVersion(event.data.backendVersion);
           } else if (event.event === "audioStatus") {
             setWeatherAudioStatus(event.data.status); setLiveDiagnostics((current) => [...current, event.data.message].slice(-12));
           } else if (event.event === "diagnostic") {
             setLiveDiagnostics((current) => [...current, `${event.data.stream}: ${event.data.message}`].slice(-12));
           } else {
             setLiveEndedAt(Date.now()); setLiveJournalPersisted(event.data.journalPersisted); setLiveJournalError(event.data.journalError);
             setWeatherAudioStatus(event.data.audioStatus); setLiveState(event.data.outcome === "failed" ? "failed" : "completed");
             setLiveDiagnostics((current) => [...current, ...event.data.diagnosticTail].slice(-12));
           }
         });
         liveRunRef.current = liveRunRef.current ?? runId;
         setLiveRunId((current) => current ?? runId);
       } catch (error) { setLiveState("failed"); setLiveDiagnostics([liveErrorMessage(error)]); }
       return;
     }
     try {
      const runId = await startLiveExpedition(selectedReceiver, profile, (event: LiveEvent) => {
        if (!isCurrentLiveEvent(event, liveRunRef.current)) return;
        if (event.event === "stage") {
          liveRunRef.current = liveRunRef.current ?? event.data.runId;
          if (event.data.stage === "preparing" || event.data.stage === "preflight" || event.data.stage === "receiver_revalidated" || event.data.stage === "decoder_version" || event.data.stage === "decoder_ready") setLiveState(event.data.stage === "decoder_ready" ? "starting_decoder" : "preparing");
          if (event.data.stage === "starting_decoder") setLiveState("starting_decoder");
          if (event.data.stage === "stopping") setLiveState("stopping");
          setLiveDiagnostics((current) => [...current, `[${event.data.stage}] ${event.data.message} (${event.data.elapsedMs} ms)`].slice(-16));
        } else if (event.event === "started") {
          if (liveRunRef.current && liveRunRef.current !== event.data.runId) return;
          liveRunRef.current = event.data.runId;
          setLiveRunId(event.data.runId);
          setLiveDecoderVersion(event.data.decoderVersion);
           setLiveReceiverSnapshot(event.data.receiver);
           setLivePlan(event.data.plan ?? null);
          setLiveStartedAt(Date.now());
          setLiveState("process_running");
        } else if (event.event === "observation") {
          if (liveRunRef.current && liveRunRef.current !== event.data.runId) return;
          liveRunRef.current = event.data.runId;
          setLiveRunId((current) => current ?? event.data.runId);
          setLiveObservations((current) => current.length < 512 ? [...current, event.data] : current);
        } else if (event.event === "issue") {
          if (liveRunRef.current && liveRunRef.current !== event.data.runId) return;
          setLiveIssues((current) => current.length < 128 ? [...current, `Line ${event.data.lineNumber}: ${event.data.message}`] : current);
        } else if (event.event === "diagnostic") {
          if (liveRunRef.current && liveRunRef.current !== event.data.runId) return;
          setLiveDiagnostics((current) => [...current, `${event.data.stream}: ${event.data.message}`].slice(-12));
        } else {
          if (liveRunRef.current && liveRunRef.current !== event.data.runId) return;
          setLiveRunId(event.data.runId);
           setLiveEndedAt(Date.now());
           setLiveJournalPersisted(event.data.journalPersisted ?? null);
           setLiveJournalError(event.data.journalError ?? null);
          setLiveState(event.data.outcome === "failed" ? "failed" : event.data.outcome === "cleanup_uncertain" ? "cleanup_uncertain" : "completed");
           setLiveDiagnostics((current) => [...current, ...event.data.diagnosticTail, ...(event.data.journalError ? [`journal: ${event.data.journalError}`] : [])].slice(-12));
        }
      });
      liveRunRef.current = liveRunRef.current ?? runId;
      setLiveRunId((current) => current ?? runId);
    } catch (error) {
      setLiveState("failed");
      setLiveDiagnostics([liveErrorMessage(error)]);
    }
  };

  const stopLive = async () => {
    if (liveState !== "preparing" && liveState !== "starting_decoder" && liveState !== "process_running") return;
    setLiveState("stopping");
     try { await (expeditionMode === "weather" ? stopWeatherRadio() : stopLiveExpedition()); } catch (error) { setLiveState("failed"); setLiveDiagnostics([liveErrorMessage(error)]); }
  };

  return (
    <div className="app-shell">
      <aside className="rail">
        <div className="brand">
          <div className="brand-mark" aria-hidden="true">
            ◒
          </div>
          <div>
            <strong>RF Pokédex</strong>
            <span>field notes / 001</span>
          </div>
        </div>

        <div className="rail-kicker">Workspace</div>
        <nav aria-label="Primary navigation" className="nav-list">
          <NavItem
            active={view === "explore"}
            onClick={() => setView("explore")}
            icon="⌁"
            label="Explore"
            count={result ? observations.length : undefined}
          />
          <NavItem
            active={view === "collection"}
            onClick={() => setView("collection")}
            icon="✦"
            label="Collection"
            count={discoveriesLoaded && discoveries.length > 0 ? discoveries.length : undefined}
          />
          <NavItem
            active={view === "journal"}
            onClick={() => setView("journal")}
            icon="▤"
            label="Journal"
          />
        </nav>

        <div className="rail-spacer" />
        <div className="rail-note">
          <span className="tiny-status" /> Offline workspace
          <br />
          <small>No telemetry · no accounts</small>
        </div>
        <div className="version">
          P1C JOURNAL <span>0.1.0</span>
        </div>
      </aside>

      <main className="main-content">
        <header className="topbar">
          <div className="breadcrumb">
            RF POKÉDEX <span>/</span> {view.toUpperCase()}
          </div>
          <div className="topbar-right">
            <span className="no-hardware">
              <span className="status-ring" />
              {liveState === "process_running"
                ? "Decoder process running · reception unestablished"
                : liveState === "preparing"
                  ? "Preparing receiver"
                  : liveState === "starting_decoder"
                    ? "Starting decoder"
                  : "No active reception"}
            </span>
          </div>
        </header>

        {view === "explore" && (
          <Explore
            result={result}
            observations={observations}
            issues={issues}
            loading={loading}
            onLoad={() => loadFixture()}
            onSelect={setSelected}
            receiverStatus={receiverStatus}
            receiverScan={receiverScan}
            receiverError={receiverError}
            selectedReceiverKey={selectedReceiverKey}
            onRefreshReceivers={refreshReceivers}
            onSelectReceiver={(receiver) => setSelectedReceiverKey(receiverSelectionKey(receiver))}
            selectedReceiver={selectedReceiver}
            liveState={liveState}
            liveRunId={liveRunId}
            liveObservations={liveObservations}
            liveIssues={liveIssues}
            liveDiagnostics={liveDiagnostics}
            liveStartupStartedAt={liveStartupStartedAt}
            liveStartedAt={liveStartedAt}
            liveEndedAt={liveEndedAt}
            liveDecoderVersion={liveDecoderVersion}
             liveReceiverSnapshot={liveReceiverSnapshot}
             liveJournalPersisted={liveJournalPersisted}
             liveJournalError={liveJournalError}
             profile={profile}
             plan={livePlan}
             expeditionMode={expeditionMode}
             weatherPlan={weatherPlan}
             weatherBackendVersion={weatherBackendVersion}
             weatherAudioStatus={weatherAudioStatus}
             onModeChange={(mode) => { setExpeditionMode(mode); setLivePlan(null); setWeatherPlan(null); setWeatherAudioStatus(null); }}
             onProfileChange={setProfile}
            onStartLive={startLive}
            onStopLive={stopLive}
          />
        )}
        {view === "collection" && (
          <Collection
            discoveries={discoveries}
            sampleObservations={observations}
            detail={discoveryDetail}
            error={discoveryError}
            onLoad={() => setView("journal")}
            onSelect={async (discoveryId) => { try { setDiscoveryDetail(await getDiscovery(discoveryId)); } catch (error) { setDiscoveryError(journalErrorMessage(error)); } }}
            onSelectSynthetic={setSelected}
          />
        )}
        {view === "journal" && (
          <Journal
            result={result}
            sessions={journalSessions}
            loading={journalLoading}
            error={journalError}
            detail={journalDetail}
            selectedRunId={selectedRunId}
            onOpenSession={async (runId) => {
              try { setSelectedRunId(runId); setJournalDetail(await getJournalSession(runId)); setJournalError(null); }
              catch (error) { setJournalError(journalErrorMessage(error)); }
            }}
            onCreateDiscovery={setDiscoveryComposer}
            onLoad={() => loadFixture()}
            onLoadEmpty={() => loadFixture(emptyJsonl)}
          />
        )}
      </main>

      {selected && (
        <ObservationDetail
          observation={selected}
          onClose={() => setSelected(null)}
        />
      )}
      {discoveryComposer && <DiscoveryComposer observations={discoveryComposer} onClose={() => setDiscoveryComposer(null)} onCreated={async () => { setDiscoveryComposer(null); setView("collection"); setDiscoveries(await listDiscoveries()); setDiscoveriesLoaded(true); }} />}
    </div>
  );
}

function NavItem({
  active,
  onClick,
  icon,
  label,
  count,
}: {
  active: boolean;
  onClick: () => void;
  icon: string;
  label: string;
  count?: number;
}) {
  return (
    <button
      className={`nav-item ${active ? "active" : ""}`}
      onClick={onClick}
      aria-current={active ? "page" : undefined}
    >
      <span className="nav-icon">{icon}</span>
      <span>{label}</span>
      {count !== undefined && <span className="nav-count">{count}</span>}
    </button>
  );
}

function Explore({
  result,
  observations,
  issues,
  loading,
  onLoad,
  onSelect,
  receiverStatus,
  receiverScan,
  receiverError,
  selectedReceiverKey,
  onRefreshReceivers,
  onSelectReceiver,
  selectedReceiver,
  liveState,
  liveRunId,
  liveObservations,
  liveIssues,
  liveDiagnostics,
  liveStartedAt,
  liveEndedAt,
  liveStartupStartedAt,
  liveDecoderVersion,
  liveReceiverSnapshot,
  liveJournalPersisted,
  liveJournalError,
  profile,
  plan,
  expeditionMode,
  weatherPlan,
  weatherBackendVersion,
  weatherAudioStatus,
  onModeChange,
  onProfileChange,
  onStartLive,
  onStopLive,
}: {
  result: ParseResult | null;
  observations: NormalizedObservation[];
  issues: ParseResult["issues"];
  loading: boolean;
  onLoad: () => void;
  onSelect: (item: NormalizedObservation) => void;
  receiverStatus: ReceiverStatus;
  receiverScan: ReceiverScan | null;
  receiverError: string | null;
  selectedReceiverKey: string | null;
  onRefreshReceivers: () => void;
  onSelectReceiver: (receiver: ReceiverDescriptor) => void;
  selectedReceiver: ReceiverDescriptor | null;
  liveState: LiveState;
  liveRunId: string | null;
  liveObservations: LiveObservation[];
  liveIssues: string[];
  liveDiagnostics: string[];
  liveStartedAt: number | null;
  liveEndedAt: number | null;
  liveStartupStartedAt: number | null;
  liveDecoderVersion: string | null;
  liveReceiverSnapshot: ReceiverDescriptor | null;
  liveJournalPersisted: boolean | null;
  liveJournalError: string | null;
  profile: ExplorationProfileRequest;
  plan: ExplorationPlan | null;
  expeditionMode: "wireless" | "weather";
  weatherPlan: WeatherRadioPlan | null;
  weatherBackendVersion: string | null;
  weatherAudioStatus: string | null;
  onModeChange: (mode: "wireless" | "weather") => void;
  onProfileChange: (profile: ExplorationProfileRequest) => void;
  onStartLive: () => void;
  onStopLive: () => void;
}) {
  return (
    <div className="page explore-page">
      <div className="page-heading">
        <div>
          <p className="eyebrow">OFFLINE EXPEDITION / 01</p>
          <h1>Explore the unknown.</h1>
          <p className="lede">
            Tune into a small, honest workspace for noticing patterns and
            keeping the evidence close.
          </p>
        </div>
        <div className="heading-mark" aria-hidden="true">
          <span>FIELD SCANNER</span>
          <b>◌</b>
        </div>
      </div>

      <div className="notice">
        <div className="notice-icon">i</div>
        <div>
          <strong>Live listening is bounded and evidence-first.</strong>
          <p>
            Scan local RTL-SDR descriptors without opening a device. Then
            Select a freshly observed receiver to run the supervised 60-second
            decoder experiment. Synthetic replay remains separate.
          </p>
        </div>
      </div>

      <div className="explore-workspace">
      <ReceiversPanel
        status={receiverStatus}
        scan={receiverScan}
        error={receiverError}
        selectedKey={selectedReceiverKey}
        onRefresh={onRefreshReceivers}
        onSelect={onSelectReceiver}
      />

      <LivePanel
        receiver={selectedReceiver}
        state={liveState}
        runId={liveRunId}
        observations={liveObservations}
        issues={liveIssues}
        diagnostics={liveDiagnostics}
        startedAt={liveStartedAt}
        endedAt={liveEndedAt}
        startupStartedAt={liveStartupStartedAt}
        decoderVersion={liveDecoderVersion}
        receiverSnapshot={liveReceiverSnapshot}
         liveJournalPersisted={liveJournalPersisted}
         liveJournalError={liveJournalError}
         profile={profile}
         plan={plan}
          expeditionMode={expeditionMode}
          weatherPlan={weatherPlan}
          weatherBackendVersion={weatherBackendVersion}
          weatherAudioStatus={weatherAudioStatus}
          onModeChange={onModeChange}
          onProfileChange={onProfileChange}
         onStart={onStartLive}
        onStop={onStopLive}
      />
      </div>

      <section className="source-grid" aria-label="Expedition sources">
        <article className="source-card sample-card">
          <div className="card-top">
            <span className="source-symbol">✦</span>
            <span className="available">AVAILABLE</span>
          </div>
          <h2>Sample expedition</h2>
          <p>
            Walk through a deterministic set of fictional observations and their
            validation trail.
          </p>
          <button
            className="primary-button"
            onClick={onLoad}
            disabled={loading}
          >
            {loading
              ? "Reading fixture…"
              : result
                ? "Replay sample expedition"
                : "Open sample expedition"}
            <span>→</span>
          </button>
          <div className="card-foot">
            <SourceBadge />
            <span>read-only · local JSONL</span>
          </div>
        </article>

        <article className="source-card disabled-card">
          <div className="card-top">
            <span className="source-symbol muted">⌁</span>
            <span className="available">LIVE EXPERIMENT</span>
          </div>
           <h2>{expeditionMode === "weather" ? "Live Weather Radio session" : "Live decoder evidence"}</h2>
           <p>
             {expeditionMode === "weather"
               ? "The supervised rtl_fm and PipeWire session appears above. Audible reception still requires user confirmation."
               : "Actual decoder observations appear above only while a supervised rtl_433 process is running. No spectrum or signal animation is shown."}
           </p>
          <button className="secondary-button" disabled>
            See the live expedition panel above <span>↗</span>
          </button>
          <div className="card-foot">
            <span className="muted-text">live delivery · durable copy in Journal</span>
          </div>
        </article>
      </section>

      {result ? (
        <section className="results-section">
          <div className="section-heading">
            <div>
              <p className="eyebrow">REPLAY OUTPUT</p>
              <h2>
                Observations{" "}
                <span className="heading-count">{observations.length}</span>
              </h2>
            </div>
            <SourceBadge />
          </div>
          <div className="result-layout">
            <div className="observation-list">
              {observations.length ? (
                observations.map((item) => (
                  <ObservationCard
                    key={item.line_number}
                    observation={item}
                    onClick={() => onSelect(item)}
                  />
                ))
              ) : (
                <EmptyState
                  title="No observations in this fixture"
                  text="The file was read successfully, but it contained no valid observation objects."
                />
              )}
            </div>
            <ValidationTrail issues={issues} />
          </div>
        </section>
      ) : (
        <EmptyState
          title="Your expedition log is quiet"
          text="Choose the synthetic sample above to start a guided, offline walkthrough. Nothing here implies a live signal."
          compact
        />
      )}
    </div>
  );
}

function LivePanel({
  receiver,
  state,
  runId,
  observations,
  issues,
  diagnostics,
  startedAt,
  endedAt,
  startupStartedAt,
  decoderVersion,
  receiverSnapshot,
  liveJournalPersisted,
  liveJournalError,
  profile,
  plan,
  expeditionMode,
  weatherPlan,
  weatherBackendVersion,
  weatherAudioStatus,
  onModeChange,
  onProfileChange,
  onStart,
  onStop,
}: {
  receiver: ReceiverDescriptor | null;
  state: LiveState;
  runId: string | null;
  observations: LiveObservation[];
  issues: string[];
  diagnostics: string[];
  startedAt: number | null;
  endedAt: number | null;
  startupStartedAt: number | null;
  decoderVersion: string | null;
  receiverSnapshot: ReceiverDescriptor | null;
  liveJournalPersisted: boolean | null;
  liveJournalError: string | null;
  profile: ExplorationProfileRequest;
  plan: ExplorationPlan | null;
  expeditionMode: "wireless" | "weather";
  weatherPlan: WeatherRadioPlan | null;
  weatherBackendVersion: string | null;
  weatherAudioStatus: string | null;
  onModeChange: (mode: "wireless" | "weather") => void;
  onProfileChange: (profile: ExplorationProfileRequest) => void;
  onStart: () => void;
  onStop: () => void;
}) {
  const active = state === "preparing" || state === "starting_decoder" || state === "process_running" || state === "stopping";
  const now = Date.now();
  const { startupSeconds: startupDuration, listeningSeconds: duration } = calculateLiveDurations(startupStartedAt, startedAt, endedAt, now);
  return (
    <section className="live-panel" aria-labelledby="live-panel-title">
      <div className="live-heading">
        <div>
          <p className="eyebrow">P1B / LIVE RECEIVER EXPERIMENT</p>
          <h2 id="live-panel-title">{expeditionMode === "weather" ? "NOAA Weather Radio" : "Live RTL-433 expedition"}</h2>
          <p>{expeditionMode === "weather" ? "162.450 MHz NFM voice through the verified rtl_fm + PipeWire path. Process liveness does not confirm audible reception." : "Temporary, real decoder output only. A quiet run is a valid result, not a failed decode."}</p>
        </div>
        <span className={`live-state live-state-${state}`}>{state.replaceAll("_", " ")}</span>
      </div>
      <div className="live-controls">
         <label className="live-field"><span>Exploration mode</span><select value={expeditionMode} onChange={(event) => onModeChange(event.target.value as "wireless" | "weather")} disabled={active}><option value="wireless">Wireless Sensors · rtl_433 JSON</option><option value="weather">Weather Radio · live NFM audio</option></select><small className="field-help">These modes use different backends and evidence contracts.</small></label>
         {expeditionMode === "weather" ? <>
           <div className="live-fact"><span>Frequency</span><strong>162.450 MHz</strong></div>
           <div className="live-fact"><span>Mode</span><strong>NFM voice</strong></div>
           <div className="live-fact"><span>Audio path</span><strong>rtl_fm → pw-play</strong></div>
         </> : <>
         <label className="live-field"><span>Listening plan</span><select value={profile.profileId} onChange={(event) => onProfileChange({ ...profile, profileId: event.target.value as ExplorationProfileId })} disabled={active}><option value="wireless_433_fixed">433.92 MHz · fixed</option><option value="wireless_315_fixed">315 MHz · fixed</option><option value="wireless_315_433_hop">315 + 433.92 MHz · sequential hop</option></select><small className="field-help">Fixed listens on one configured frequency. Sequential hop visits one at a time.</small></label>
        <label className="live-field"><span>Duration (1–60 s)</span><input type="number" min="1" max="60" value={profile.durationSeconds ?? 60} onChange={(event) => onProfileChange({ ...profile, durationSeconds: Number(event.target.value) })} disabled={active} /></label>
         {profile.profileId === "wireless_315_433_hop" && <label className="live-field"><span>Dwell (1–600 s)</span><input type="number" min="1" max="600" value={profile.dwellSeconds ?? 10} onChange={(event) => onProfileChange({ ...profile, dwellSeconds: Number(event.target.value) })} disabled={active} /><small className="field-help">Listens to one frequency for approximately this long before moving. It cannot monitor both at once.</small></label>}
         <label className="live-field"><span>Sample rate</span><select value={profile.sampleRateHz ?? "default"} onChange={(event) => onProfileChange({ ...profile, sampleRateHz: event.target.value === "default" ? undefined : Number(event.target.value) })} disabled={active}><option value="default">250 kHz · standard</option><option value="250000">250 kHz · explicit</option><option value="1024000">1.024 MHz · wide</option></select><small className="field-help">I/Q samples per second; approximately sets RF bandwidth. 250 kS/s is standard. 1.024 MS/s is wider, not inherently better. <code>-s 250000</code> is passed explicitly.</small></label>
         </>}
         {expeditionMode === "weather" && <div className="live-fact"><span>Audio status</span><strong>{weatherAudioStatus ?? "Not started"}</strong></div>}
         <div className="live-fact"><span>Effective center</span><strong>{expeditionMode === "weather" ? "162.450 MHz" : plan ? plan.frequenciesHz.map((frequency) => `${frequency / 1_000_000} MHz`).join(" → ") : "Validated at start"}</strong></div>
        <div className="live-fact"><span>Effective duration</span><strong>{plan ? `${plan.durationSeconds} seconds` : `${profile.durationSeconds ?? 60} seconds requested`}</strong></div>
         <div className="live-fact"><span>Effective sample rate</span><strong>{expeditionMode === "weather" ? "RF input not reported · 24 kHz audio" : plan ? (plan.sampleRateHz === null ? "Not reported" : `${plan.sampleRateHz / 1000} kHz · explicit`) : "Validated at start"}</strong></div>
        <div className="live-fact"><span>Decoded observations</span><strong>{observations.length}</strong></div>
        <div className="live-fact"><span>Startup elapsed</span><strong>{startupDuration.toFixed(1)} s</strong></div>
        <div className="live-fact"><span>Listening elapsed</span><strong>{duration.toFixed(1)} s</strong></div>
        {active ? <button className="stop-button" onClick={onStop}>Stop listening</button> : <button className="primary-button" onClick={onStart} disabled={!receiver}>{receiver ? "Start listening" : "Select a receiver first"}<span>→</span></button>}
      </div>
      {!receiver && <p className="live-guidance">Choose an observed receiver above. Start is blocked until a current scan selection exists.</p>}
      {receiver && <p className="live-guidance">Selected: {receiver.usb.serial} · {receiver.usb.product ?? receiver.name ?? "descriptor not reported"}. Revalidation happens immediately before each start.</p>}
       <p className="live-guidance">{plan?.coverageNote ?? (profile.profileId === "wireless_315_433_hop" ? `Sequential hop: the other frequency is not watched during each dwell. With a ${profile.durationSeconds ?? 60}-second maximum and ${profile.dwellSeconds ?? 10}-second dwell, the second frequency may not be reached. Exact tune intervals are not measured by rtl_433 JSON.` : "Fixed listening: one configured frequency for this bounded run. Rust validates the effective plan before spawning rtl_433.")}</p>
       {runId && <div className="live-provenance">
         <p className="live-run">Run {runId} · source_kind <code>{expeditionMode === "weather" ? "weather_radio_live" : "rtl_433_live"}</code> · Rust-owned SQLite journal</p>
         <div><span>Backend</span><strong>{expeditionMode === "weather" ? (weatherBackendVersion ?? "Not reported") : (decoderVersion ?? "Not reported")}</strong></div>
        <div><span>Receiver snapshot</span><strong>{receiverSnapshot ? `${receiverSnapshot.usb.product ?? receiverSnapshot.name ?? "Descriptor not reported"} · serial ${receiverSnapshot.usb.serial ?? "not reported"}` : "Not available"}</strong></div>
        <div><span>{expeditionMode === "weather" ? "Audible reception" : "Process state"}</span><strong>{expeditionMode === "weather" ? "User confirmation required" : "Alive does not establish tuner reception"}</strong></div>
       {liveJournalPersisted !== null && <div><span>Journal write</span><strong>{liveJournalPersisted ? "Committed" : `Not confirmed${liveJournalError ? ` · ${liveJournalError}` : ""}`}</strong></div>}
      </div>}
       {state === "completed" && expeditionMode === "weather" && <div className="live-empty"><strong>Weather Radio session ended.</strong><span>Audio delivery and process cleanup were recorded. RF Pokédex cannot confirm that speech was audible; review the Journal and your listening result.</span></div>}
       {state === "completed" && expeditionMode === "wireless" && observations.length === 0 && <div className="live-empty"><strong>Expedition ended with zero decoded observations.</strong><span>No decoder JSON objects were received during this bounded run. Review diagnostics below without inferring that a signal was present or absent.</span></div>}
      {state === "failed" && <div className="live-error" role="alert"><strong>Live expedition failed.</strong><span>Review the decoder diagnostics and receiver ownership state, then rescan before retrying.</span></div>}
      {state === "cleanup_uncertain" && <div className="live-error" role="alert"><strong>Cleanup is uncertain; this receiver remains reserved.</strong><span>No new expedition can start in this app instance until the managed worker confirms cleanup. Do not assume the receiver is free.</span></div>}
      {(observations.length > 0 || issues.length > 0) && <div className="live-observation-list">
        {observations.map((observation) => <details className="live-observation" key={`${observation.runId}-${observation.lineNumber}`}>
          <summary><strong>{observation.model ?? "Unlabeled decoder object"}</strong><span>line {observation.lineNumber} · live RTL-433</span></summary>
           <div className="live-observation-meta">Receipt {new Date(Number(observation.receiptTimestampMs)).toLocaleTimeString()} · configured {observation.configuredFrequencyHz === null ? "schedule (per-event tune unknown)" : `${observation.configuredFrequencyHz / 1_000_000} MHz`}{observation.reportedFrequency !== undefined && ` · reported frequency ${String(observation.reportedFrequency)}`}</div>
          <pre>{observation.rawJson}</pre>
        </details>)}
        {issues.map((issue) => <div className="live-issue" key={issue}>{issue}</div>)}
      </div>}
      {(diagnostics.length > 0 || state === "completed" || state === "failed" || state === "cleanup_uncertain") && <details className="live-diagnostics"><summary>Decoder diagnostics and lifecycle evidence</summary>{diagnostics.length ? diagnostics.map((item, index) => <code key={`${item}-${index}`}>{item}</code>) : <span>No stderr diagnostics were retained.</span>}</details>}
    </section>
  );
}

export function ReceiversPanel({
  status,
  scan,
  error,
  selectedKey,
  onRefresh,
  onSelect,
}: {
  status: ReceiverStatus;
  scan: ReceiverScan | null;
  error: string | null;
  selectedKey: string | null;
  onRefresh: () => void;
  onSelect: (receiver: ReceiverDescriptor) => void;
}) {
  const count = scan?.receivers.length ?? 0;

  return (
    <section className="receiver-panel" aria-labelledby="receiver-panel-title">
      <div className="receiver-panel-heading">
        <div>
          <p className="eyebrow">OBSERVED HARDWARE / READ-ONLY</p>
          <h2 id="receiver-panel-title">
            Receivers <span>{status === "ready" ? count : "—"}</span>
          </h2>
          <p>
            Discover locally reported RTL-SDR descriptors without opening or
            tuning a device.
          </p>
        </div>
        <button
          className="scan-button"
          onClick={onRefresh}
          disabled={status === "loading"}
        >
          <span className="scan-glyph">⌁</span>
          {status === "loading"
            ? "Scanning…"
            : status === "idle"
              ? "Scan receivers"
              : "Refresh scan"}
        </button>
      </div>

      {status === "idle" && (
        <div className="receiver-empty receiver-idle">
          <span className="receiver-empty-mark">⌁</span>
          <div>
            <strong>No scan performed</strong>
            <p>
              Run a read-only scan to see what the installed RTL-SDR library
              reports.
            </p>
          </div>
        </div>
      )}
      {status === "loading" && (
        <div className="receiver-empty receiver-loading" role="status">
          <span className="scan-pulse">◌</span>
          <div>
            <strong>Reading local descriptors…</strong>
            <p>No receiver is opened, tuned, or claimed by this scan.</p>
          </div>
        </div>
      )}
      {status === "error" && (
        <div className="receiver-empty receiver-error" role="alert">
          <span className="receiver-empty-mark">!</span>
          <div>
            <strong>Read-only scan failed</strong>
            <p>{error}</p>
            <small>
              Check that the librtlsdr runtime is installed. This does not
              indicate a receiver or acquisition state.
            </small>
          </div>
        </div>
      )}
      {status === "ready" && count === 0 && (
        <div className="receiver-empty">
          <span className="receiver-empty-mark">∅</span>
          <div>
            <strong>No RTL-SDR receivers reported</strong>
            <p>
              This is an observed zero-device result. It does not claim that
              other SDR families are absent.
            </p>
          </div>
        </div>
      )}
      {status === "ready" && count > 0 && (
        <div className="receiver-list">
          {scan?.receivers.map((receiver) => (
            <ReceiverCard
              key={`${receiver.index}-${receiver.usb.serial ?? "no-serial"}`}
              receiver={receiver}
        selected={selectedKey === receiverSelectionKey(receiver)}
        onSelect={() => onSelect(receiver)}
            />
          ))}
        </div>
      )}
      {selectedKey && status === "ready" && (
        <p className="receiver-selection-note">
          <span>✓</span> Selected for a future expedition. This is session-only
          UI state, not a connection, lock, or acquisition claim.
        </p>
      )}
    </section>
  );
}

function ReceiverCard({
  receiver,
  selected,
  onSelect,
}: {
  receiver: ReceiverDescriptor;
  selected: boolean;
  onSelect: () => void;
}) {
  const identityWarning = receiver.identity.warning;
  return (
    <article className={`receiver-card ${selected ? "selected" : ""}`}>
      <div className="receiver-card-top">
        <span className="receiver-index">
          SCAN INDEX {String(receiver.index).padStart(2, "0")}
        </span>
        <span className="observed-tag">OBSERVED</span>
      </div>
      <h3>{receiver.name ?? "Library name not reported"}</h3>
      <div className="receiver-facts">
        <Fact label="Manufacturer" value={receiver.usb.manufacturer} />
        <Fact label="Product" value={receiver.usb.product} />
        <Fact label="USB serial" value={receiver.usb.serial} />
      </div>
      <div
        className={`identity-note ${receiver.identity.quality === "unique_serial" ? "identity-good" : "identity-warning"}`}
      >
        <span>◆</span>
        <div>
          <strong>{identityLabel(receiver)}</strong>
          {identityWarning && <p>{identityWarning}</p>}
        </div>
      </div>
      <div className="receiver-card-footer">
        <span className="not-available">Acquisition state: unknown</span>
        <button
          className={selected ? "selected-button" : "select-button"}
          onClick={onSelect}
        >
          {selected ? "Selected" : "Select for expedition"}
        </button>
      </div>
    </article>
  );
}

function Fact({ label, value }: { label: string; value: string | null }) {
  return (
    <div>
      <span>{label}</span>
      <strong>{value ?? "Not reported"}</strong>
    </div>
  );
}

function ValidationTrail({ issues }: { issues: ParseResult["issues"] }) {
  return (
    <div className="quality-panel">
      <p className="eyebrow">VALIDATION TRAIL</p>
      <div className="quality-number">
        {issues.length.toString().padStart(2, "0")}
      </div>
      <strong>rejected input line{issues.length === 1 ? "" : "s"}</strong>
      <p>
        Malformed lines remain reviewable issues and are never promoted to
        observations.
      </p>
      {issues.length ? (
        issues.map((issue) => (
          <div className="issue" key={issue.line_number}>
            <span>Line {issue.line_number} · rejected</span>
            <p>{issue.message}</p>
            <code>{issue.raw_line}</code>
          </div>
        ))
      ) : (
        <div className="issue issue-empty">
          No validation issues in this fixture.
        </div>
      )}
    </div>
  );
}

function ObservationCard({
  observation,
  onClick,
}: {
  observation: NormalizedObservation;
  onClick: () => void;
}) {
  const fieldCount = Object.keys(observation.raw).length;

  return (
    <button className="observation-card" onClick={onClick}>
      <div className="obs-index">
        {String(observation.line_number).padStart(2, "0")}
      </div>
      <div className="obs-main">
        <div className="obs-title">
          <strong>{observation.model ?? "Unlabeled observation"}</strong>
          <span>{formatObservationDate(observation.observed_at)}</span>
        </div>
        <div className="obs-fields">
          <span>
            {observation.channel !== undefined
              ? `Channel ${observation.channel}`
              : "Channel unknown"}
          </span>
          <span>
            {observation.temperature_c !== undefined
              ? `${observation.temperature_c} °C`
              : "Temperature unknown"}
          </span>
          <span>{fieldCount} raw fields</span>
        </div>
      </div>
      <span className="obs-arrow">↗</span>
    </button>
  );
}

function Collection({
  discoveries,
  sampleObservations,
  detail,
  error,
  onLoad,
  onSelect,
  onSelectSynthetic,
}: {
  discoveries: Discovery[];
  sampleObservations: NormalizedObservation[];
  detail: DiscoveryDetail | null;
  error: string | null;
  onLoad: () => void;
  onSelect: (discoveryId: string) => void;
  onSelectSynthetic: (observation: NormalizedObservation) => void;
}) {
  return (
    <div className="page collection-page">
      <div className="page-heading">
        <div>
          <p className="eyebrow">CURATED FIELD NOTES</p>
          <h1>Collection.</h1>
          <p className="lede">
            A specimen shelf for discoveries to earn their context. Every card
            below was named by you and is backed by saved real decoder evidence.
          </p>
        </div>
      </div>
      {error && <div className="live-error" role="alert"><strong>Collection read failed.</strong><span>{error}</span></div>}
      {discoveries.length ? (
        <div className="collection-grid">
          {discoveries.map((item) => (
            <button
              className="discovery-card"
              key={item.discoveryId}
              onClick={() => onSelect(item.discoveryId)}
            >
              <div className="discovery-orbit">
                <span>CURATED REAL RECORD</span>
                <b>✦</b>
              </div>
              <RealDiscoveryBadge />
              <div className="specimen-number">
                {item.discoveryId}
              </div>
              <h2>{item.title}</h2>
              <p>{item.evidenceLabel.replaceAll("_", " ")} · user-curated evidence label</p>
              <div className="discovery-meta">
                <span>{item.observationCount} linked real observation{item.observationCount === 1 ? "" : "s"}</span>
                <span>›</span>
              </div>
            </button>
          ))}
        </div>
      ) : (
        <EmptyState
          title="The collection is waiting"
          text="No real discoveries have been curated yet. Open a saved Journal observation and name it yourself. Synthetic sample material is intentionally ineligible."
          action="Open Journal"
          onAction={() => onLoad()}
        />
      )}
      {sampleObservations.length > 0 && <section className="sample-gallery" aria-label="Synthetic sample gallery"><div className="section-heading"><div><p className="eyebrow">SYNTHETIC PREVIEW / IN MEMORY</p><h2>Sample Gallery <span className="heading-count">{sampleObservations.length}</span></h2></div><SourceBadge /></div><p className="sample-gallery-note">A read-only specimen preview from the loaded fixture. These records never enter the real Collection and cannot be promoted to saved discoveries.</p><div className="collection-grid">{sampleObservations.map((item) => <button className="discovery-card synthetic-card" key={item.line_number} onClick={() => onSelectSynthetic(item)}><div className="discovery-orbit"><span>FIXTURE LINE {String(item.line_number).padStart(2, "0")}</span><b>◌</b></div><SourceBadge /><div className="specimen-number">SYN-{String(item.line_number).padStart(3, "0")}</div><h2>{item.model ?? "Unlabeled fixture"}</h2><p>Sample-only specimen · no physical identity claim</p><div className="discovery-meta"><span>{Object.keys(item.raw).length} fixture fields</span><span>↗</span></div></button>)}</div></section>}
      {detail && <section className="journal-sheet discovery-detail" aria-label="Discovery details"><div className="journal-header"><div className="journal-symbol">✦</div><div><RealDiscoveryBadge /><h2>{detail.discovery.title}</h2><p>Stable discovery ID · <code>{detail.discovery.discoveryId}</code> · {detail.discovery.evidenceLabel.replaceAll("_", " ")}</p></div></div>{detail.discovery.note && <div className="journal-note"><span>✎</span><p>{detail.discovery.note}</p></div>}<div className="stats-row"><Stat label="Linked evidence" value={detail.observations.length} /><Stat label="Source" value="rtl_433 / real" /><Stat label="Identity" value="Not inferred" /><Stat label="Stored" value="SQLite" /></div><div className="live-observation-list">{detail.observations.map((observation) => <details className="live-observation" key={observation.observationId}><summary><strong>{observation.model ?? "Unlabeled decoder object"}</strong><span>saved raw evidence · {observation.sessionId}</span></summary><div className="live-observation-meta">Source: {observation.sourceKind} · receipt {new Date(observation.receiptTimestampMs).toLocaleString()} · configured {configuredFrequencyLabel(observation.configuredFrequencyHz)}</div><pre>{observation.rawJson}</pre></details>)}</div></section>}
    </div>
  );
}

function JournalDetail({
  detail,
  isWeather,
  selectedObservationIds,
  selectedObservations,
  onSelectObservation,
  onCreateDiscovery,
}: {
  detail: JournalSessionDetail;
  isWeather: boolean;
  selectedObservationIds: string[];
  selectedObservations: JournalObservation[];
  onSelectObservation: (observationId: string, selected: boolean) => void;
  onCreateDiscovery: (observations: JournalObservation[]) => void;
}) {
  const session = detail.session;
  return (
    <section className="journal-sheet" aria-label="Saved expedition details">
      <div className="journal-header">
        <div>
          <span className="source-badge">
            <span className="source-dot" />
            {isWeather ? "NOAA Weather Radio / rtl_fm" : "Real decoder / rtl_433"}
          </span>
          <h2>{isWeather ? "Weather Radio session" : "Expedition"} {session.runId}</h2>
          <p>{journalOutcomeLabel(session.outcome)} · {isWeather ? "audio session" : `${detail.observations.length} saved observations`}</p>
        </div>
      </div>
      <div className="stats-row">
        <Stat label="Date" value={new Date(session.createdAtMs).toLocaleDateString()} />
        <Stat label="Duration" value={session.listeningDurationMs === null ? "Unknown" : `${(session.listeningDurationMs / 1000).toFixed(1)} s`} />
        <Stat label={isWeather ? "Backend" : "Decoder"} value={`${session.decoderName} ${session.decoderVersion ?? "version unknown"}`} />
        <Stat label="Frequency" value={configuredFrequencyLabel(session.configuredFrequencyHz)} />
        <Stat label="Sample rate" value={isWeather ? "RF input not reported · 24 kHz audio" : session.sampleRateHz === null ? "Not reported" : `${session.sampleRateHz / 1000} kHz`} />
      </div>
      {isWeather ? (
        <div className="live-empty">
          <strong>Audio session status: user confirmation required</strong>
          <span>Process and PipeWire lifecycle are persisted below; they do not establish that NOAA speech was heard.</span>
        </div>
      ) : detail.observations.length > 0 ? (
        <>
          <div className="journal-selection-toolbar">
            <span>{selectedObservations.length} selected for one curated discovery</span>
            <button className="secondary-button" disabled={!selectedObservations.length} onClick={() => onCreateDiscovery(selectedObservations)}>Curate selected evidence</button>
          </div>
          <div className="live-observation-list">
            {detail.observations.map((observation) => (
              <details className="live-observation" key={observation.observationId}>
                <summary>
                  <label className="observation-select">
                    <input type="checkbox" checked={selectedObservationIds.includes(observation.observationId)} onChange={(event) => onSelectObservation(observation.observationId, event.target.checked)} onClick={(event) => event.stopPropagation()} />
                    Select
                  </label>
                  <strong>{observation.model ?? "Unlabeled decoder object"}</strong>
                  <span>line {observation.lineNumber} · saved real evidence</span>
                </summary>
                <div className="live-observation-meta">Receipt {new Date(observation.receiptTimestampMs).toLocaleString()} · configured {configuredFrequencyLabel(observation.configuredFrequencyHz)} · source {observation.sourceKind}</div>
                <pre>{observation.rawJson}</pre>
              </details>
            ))}
          </div>
        </>
      ) : (
        <div className="live-empty">
          <strong>Zero decoded observations</strong>
          <span>This is a durable rtl_433 session outcome, not a discovery or a claim that a signal was present or absent.</span>
        </div>
      )}
      {session.diagnostics.length > 0 && <details className="live-diagnostics" open><summary>Bounded diagnostics</summary>{session.diagnostics.map((diagnostic, index) => <code key={`${diagnostic.recordedAtMs}-${index}`}>{diagnostic.source}: {diagnostic.message}</code>)}</details>}
    </section>
  );
}

function Journal({
  result,
  sessions,
  loading,
  error,
  detail,
  selectedRunId,
  onOpenSession,
  onCreateDiscovery,
  onLoad,
  onLoadEmpty,
}: {
  result: ParseResult | null;
  sessions: JournalSession[];
  loading: boolean;
  error: string | null;
  detail: JournalSessionDetail | null;
  selectedRunId: string | null;
  onOpenSession: (runId: string) => void;
  onCreateDiscovery: (observations: JournalObservation[]) => void;
  onLoad: () => void;
  onLoadEmpty: () => void;
}) {
  const [selectedObservationIds, setSelectedObservationIds] = useState<string[]>([]);
  const selectedObservations = detail?.observations.filter((observation) => selectedObservationIds.includes(observation.observationId)) ?? [];
  return (
    <div className="page journal-page">
      <div className="page-heading">
        <div>
          <p className="eyebrow">EXPEDITION LOG</p>
          <h1>Journal.</h1>
          <p className="lede">
            Sessions stay understandable when the quiet attempts count too.
          </p>
        </div>
      </div>
      {error && <div className="live-error" role="alert"><strong>Journal read failed.</strong><span>{error} Live session outcomes remain separate from this read failure.</span></div>}
      {loading ? <div className="journal-sheet"><p>Reading the local journal…</p></div> : sessions.length > 0 ? <section className="journal-list" aria-label="Saved real expeditions">
         <div className="section-heading"><div><p className="eyebrow">REAL RECEIVER SESSIONS</p><h2>Saved expeditions <span className="heading-count">{sessions.length}</span></h2></div></div>
         {sessions.map((session) => <button className={`journal-session-card ${selectedRunId === session.runId ? "selected" : ""}`} key={session.runId} onClick={() => onOpenSession(session.runId)}>
           <div><strong>{journalOutcomeLabel(session.outcome)}</strong><span>{new Date(session.createdAtMs).toLocaleString()}</span></div>
              <div><span>{session.sourceKind === "weather_radio_live" ? "NOAA Weather Radio" : (session.receiverSnapshot.usb.product ?? session.receiverSnapshot.name ?? "Receiver descriptor not reported")}</span><span>{session.sourceKind === "weather_radio_live" ? "voice audio session" : `${session.observationCount} decoded observation${session.observationCount === 1 ? "" : "s"}`}</span><span>{session.effectivePlan?.frequenciesHz?.map((frequency) => `${frequency / 1_000_000} MHz`).join(" → ") ?? configuredFrequencyLabel(session.configuredFrequencyHz)}</span><span>{session.sourceKind === "weather_radio_live" ? "NFM / PipeWire" : (session.effectivePlan?.coverageKind?.replace("_", " ") ?? "fixed")}</span></div><code>EXPEDITION ID · {session.runId}</code>
         </button>)}
      </section> : <div className="journal-sheet"><div className="journal-note"><span>↳</span><p>No saved real expeditions yet. A real session is recorded even when the decoder produces zero valid JSON objects.</p></div></div>}
       {detail && <JournalDetail detail={detail} isWeather={detail.session.sourceKind === "weather_radio_live"} selectedObservationIds={selectedObservationIds} selectedObservations={selectedObservations} onSelectObservation={(observationId, selected) => setSelectedObservationIds((current) => selected ? [...current, observationId] : current.filter((id) => id !== observationId))} onCreateDiscovery={onCreateDiscovery} />}
      <section className="journal-sheet">
        <div className="journal-header">
          <div className="journal-symbol">◒</div>
          <div>
            {result && <SourceBadge />}
            <h2>
              {result ? "Synthetic sample / replayed" : sessions.length ? "Real expeditions are saved above" : "No synthetic expedition loaded"}
            </h2>
            <p>
              {result
                ? "Read-only in-memory session summary"
                : "Synthetic fixtures never enter the durable real journal."}
            </p>
          </div>
          <span className={`session-state ${result ? "complete" : "idle"}`}>
            {result ? "SYNTHETIC" : "IDLE"}
          </span>
        </div>
        <div className="stats-row">
          <Stat
            label="Valid observations"
            value={result ? result.observations.length : "—"}
          />
          <Stat
            label="Validation issues"
            value={result ? result.issues.length : "—"}
            warning={Boolean(result?.issues.length)}
          />
          <Stat label="Source" value={result ? "Synthetic" : "—"} />
             <Stat label="Persistence" value="Synthetic · memory" />
        </div>
        <div className="journal-note">
          <span>↳</span>
          <p>
            {result
              ? "This session did not contact a receiver, execute a decoder, or create a capture. It parsed local JSONL fixture content only."
              : "No active reception is running. The sample path is deliberately offline and does not claim radio activity."}
          </p>
        </div>
      </section>
      <div className="journal-actions">
        <button className="primary-button" onClick={onLoad}>
          {result ? "Replay session" : "Open sample expedition"} <span>→</span>
        </button>
        <button className="text-button" onClick={onLoadEmpty}>
          Preview empty fixture
        </button>
      </div>
    </div>
  );
}

function Stat({
  label,
  value,
  warning = false,
}: {
  label: string;
  value: string | number;
  warning?: boolean;
}) {
  return (
    <div className="stat">
      <span>{label}</span>
      <strong className={warning ? "warning-text" : ""}>{value}</strong>
    </div>
  );
}

function DiscoveryComposer({
  observations,
  onClose,
  onCreated,
}: {
  observations: JournalObservation[];
  onClose: () => void;
  onCreated: () => Promise<void>;
}) {
  const closeButtonRef = useRef<HTMLButtonElement>(null);
  const previousFocusRef = useRef<HTMLElement | null>(null);
  const [title, setTitle] = useState(observations[0]?.model ?? "Unlabeled observation");
  const [note, setNote] = useState("");
  const [label, setLabel] = useState<EvidenceLabel>("unidentified");
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  useEffect(() => {
    previousFocusRef.current = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    closeButtonRef.current?.focus();
    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        onClose();
        return;
      }
      if (event.key !== "Tab") return;
      const dialog = closeButtonRef.current?.closest('[role="dialog"]');
      if (!dialog) return;
      const focusable = dialog.querySelectorAll<HTMLElement>('button, input, textarea, select, [tabindex]:not([tabindex="-1"])');
      if (!focusable.length) return;
      const first = focusable[0];
      const last = focusable[focusable.length - 1];
      if (event.shiftKey && document.activeElement === first) {
        event.preventDefault();
        last.focus();
      } else if (!event.shiftKey && document.activeElement === last) {
        event.preventDefault();
        first.focus();
      }
    };
    document.addEventListener("keydown", handleKeyDown);
    return () => {
      document.removeEventListener("keydown", handleKeyDown);
      previousFocusRef.current?.focus();
    };
  }, []);
  const submit = async () => {
    setSaving(true);
    setError(null);
    try {
      await createDiscovery({ title, note, evidenceLabel: label, observationIds: observations.map((observation) => observation.observationId) });
      await onCreated();
    } catch (caught) {
      setError(journalErrorMessage(caught));
    } finally {
      setSaving(false);
    }
  };
  return <div className="detail-backdrop" role="presentation" onClick={onClose}><aside className="detail-sheet composer-sheet" role="dialog" aria-modal="true" aria-labelledby="composer-title" onClick={(event) => event.stopPropagation()}><button ref={closeButtonRef} className="close-button" onClick={onClose} aria-label="Close discovery form">×</button><p className="eyebrow">CURATE REAL EVIDENCE</p><h2 id="composer-title">Add a discovery</h2><p className="detail-lede">This creates a user-curated record. It does not identify a physical device from the decoder fields.</p><label className="form-label">Discovery name<input value={title} onChange={(event) => setTitle(event.target.value)} maxLength={120} /></label><label className="form-label">Field notes<textarea value={note} onChange={(event) => setNote(event.target.value)} maxLength={4000} rows={5} /></label><label className="form-label">Evidence label<select value={label} onChange={(event) => setLabel(event.target.value as EvidenceLabel)}><option value="unidentified">Unidentified</option><option value="candidate">Candidate</option><option value="user_labeled">User labeled</option></select></label><div className="composer-evidence"><RealDiscoveryBadge /><code>{observations.length} saved observation{observations.length === 1 ? "" : "s"} explicitly selected</code></div>{error && <div className="live-error" role="alert">{error}</div>}<button className="primary-button" onClick={() => void submit()} disabled={saving || !title.trim()}>{saving ? "Saving…" : "Save to Collection"}<span>→</span></button></aside></div>;
}

function EmptyState({
  title,
  text,
  action,
  onAction,
  compact = false,
}: {
  title: string;
  text: string;
  action?: string;
  onAction?: () => void;
  compact?: boolean;
}) {
  return (
    <div className={`empty-state ${compact ? "compact" : ""}`}>
      <div className="empty-glyph">⌁</div>
      <h2>{title}</h2>
      <p>{text}</p>
      {action && onAction && (
        <button className="secondary-button" onClick={onAction}>
          {action} <span>→</span>
        </button>
      )}
    </div>
  );
}

function ObservationDetail({
  observation,
  onClose,
}: {
  observation: NormalizedObservation;
  onClose: () => void;
}) {
  const closeButtonRef = useRef<HTMLButtonElement>(null);
  const previousFocusRef = useRef<HTMLElement | null>(null);

  useEffect(() => {
    previousFocusRef.current =
      document.activeElement instanceof HTMLElement
        ? document.activeElement
        : null;
    closeButtonRef.current?.focus();

    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        onClose();
        return;
      }

      if (event.key !== "Tab") return;
      const dialog = closeButtonRef.current?.closest('[role="dialog"]');
      if (!dialog) return;
      const focusable = dialog.querySelectorAll<HTMLElement>(
        'button, [href], input, select, textarea, [tabindex]:not([tabindex="-1"])',
      );
      if (!focusable.length) return;
      const first = focusable[0];
      const last = focusable[focusable.length - 1];
      if (event.shiftKey && document.activeElement === first) {
        event.preventDefault();
        last.focus();
      } else if (!event.shiftKey && document.activeElement === last) {
        event.preventDefault();
        first.focus();
      }
    };

    document.addEventListener("keydown", handleKeyDown);
    return () => {
      document.removeEventListener("keydown", handleKeyDown);
      previousFocusRef.current?.focus();
    };
  }, [onClose]);

  return (
    <div className="detail-backdrop" role="presentation" onClick={onClose}>
      <aside
        className="detail-sheet"
        role="dialog"
        aria-modal="true"
        aria-labelledby="detail-title"
        aria-describedby="detail-description"
        onClick={(event) => event.stopPropagation()}
      >
        <button
          ref={closeButtonRef}
          className="close-button"
          onClick={onClose}
          aria-label="Close observation detail"
        >
          ×
        </button>
        <p className="eyebrow">
          OBSERVATION {String(observation.line_number).padStart(2, "0")}
        </p>
        <SourceBadge />
        <h2 id="detail-title">
          {observation.model ?? "Unlabeled observation"}
        </h2>
        <p id="detail-description" className="detail-lede">
          This record is an explicitly synthetic example. Its raw fields are
          shown without claiming a physical source.
        </p>
        <div className="detail-facts">
          <div>
            <span>Observed at</span>
            <strong>{formatObservationDate(observation.observed_at)}</strong>
          </div>
          <div>
            <span>Source kind</span>
            <strong>synthetic_fixture</strong>
          </div>
          <div>
            <span>Evidence status</span>
            <strong>fixture observation</strong>
          </div>
        </div>
        <div className="raw-heading">
          <p className="eyebrow">RAW FIELDS / PRESERVED</p>
          <span>{Object.keys(observation.raw).length} keys</span>
        </div>
        <pre>{JSON.stringify(observation.raw, null, 2)}</pre>
      </aside>
    </div>
  );
}

export default App;
