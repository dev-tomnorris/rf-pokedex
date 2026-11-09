import { Component, useEffect, useRef, useState, type CSSProperties, type ErrorInfo, type ReactNode } from "react";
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
import { getWeatherRadioStatus, recoveredWeatherLiveState, startWeatherRadio, stopWeatherRadio, WEATHER_CHANNELS_HZ, weatherChannelLabel, type WeatherEvent, type WeatherRadioPlan } from "./weatherRadio";
import type { NormalizedObservation, ParseResult } from "./types";
import { analyzeLabCapture, compareLabFeatures, correctLabCaptureParameters, extractLabFeatures, importLabFiles as importLabPaths, importSatDumpDirectory, listLabCaptures, listLabFeatureAnalyses, listSatDumpImports, openSyntheticLabDemo, saveLabCaptureNotes, type CaptureQuality, type FeatureAnalysis, type FeatureComparison, type LabAnalysis, type LabCapture, type SatDumpImport } from "./spectrumLab";
import { open as openFileDialog } from "@tauri-apps/plugin-dialog";
import { IQ_SAMPLE_RATE_HZ, NOAA_TUNING_FREQUENCY_HZ, startIqCapture, stopIqCapture, type CaptureEvent, type CaptureGain, type CaptureState } from "./iqCapture";
import { proposeCaptureCenter, startDiscoverySurvey, stopDiscoverySurvey, type SurveyCandidate, type SurveyEvent, type SurveyWindow } from "./discovery";
import { addResearchEntry, archiveInvestigation, attachExperimentEvidence, createCollectionSpecimen, createExperiment, createExperimentComparison, createInvestigation, getInvestigation, linkInvestigationEvidence, listCollectionSpecimens, listInvestigationEvidence, listInvestigations, recordExperimentOutcome, saveExperimentLearning, updateInvestigation, type CollectionSpecimen, type EvidenceInput, type EvidenceReference, type Investigation, type InvestigationDetail, type EntryType, type IdentityStatus, type HypothesisStatus, type ResearchSummary, type ResearchSummaryCitation, type ResearchSummaryItem, type ResearchExperiment, type ExperimentStatus, type ExperimentComparison, type ExperimentLearning, type ComparisonValue } from "./research";
import { AssistantPanel } from "./AssistantPanel";
import type { ResearchSource } from "./assistant";
import { Settings } from "./Settings";

type View = "explore" | "laboratory" | "collection" | "journal" | "investigations" | "settings";
type ReceiverStatus = "idle" | "loading" | "ready" | "error";
type SurveyProfile = "fm_broadcast" | "noaa_weather" | "manual";
type ResearchReturnContext = { investigationId: string; experimentId?: string };

const NOAA_CHANNELS_HZ = [162_400_000, 162_425_000, 162_450_000, 162_475_000, 162_500_000, 162_525_000, 162_550_000];
const GUIDED_CAPTURE_TARGETS = [{ id: "fm-977", label: "FM broadcast example · 97.7 MHz", frequencyHz: 97_700_000 }, { id: "noaa-162450", label: "NOAA weather example · 162.450 MHz", frequencyHz: 162_450_000 }, { id: "custom", label: "Custom frequency", frequencyHz: null }];
const SURVEY_PROFILES: Record<SurveyProfile, { label: string; start: string; end: string; dwell: string; note: string }> = {
  fm_broadcast: { label: "FM Broadcast", start: "96000000", end: "99000000", dwell: "1", note: "A bounded 96–99 MHz walk across a small FM broadcast slice. It measures relative activity; it does not identify stations." },
  noaa_weather: { label: "NOAA Weather Radio", start: "162400000", end: "162550000", dwell: "1", note: "A bounded walk across the seven standard NOAA weather-channel frequencies. It does not establish local availability or reception." },
  manual: { label: "Manual Frequency Range", start: "96000000", end: "99000000", dwell: "1", note: "Choose a range within the backend limits. Windows are sampled sequentially, not continuously." },
};

class AppErrorBoundary extends Component<{ children: ReactNode }, { error: Error | null }> {
  state = { error: null as Error | null };

  static getDerivedStateFromError(error: Error) {
    return { error };
  }

  componentDidCatch(error: Error, info: ErrorInfo) {
    console.error("[RF Pokédex] React render failure", error, info.componentStack);
  }

  render() {
    if (this.state.error) {
      return <main className="app-error-boundary" role="alert"><h1>RF Pokédex needs to recover</h1><p>The last UI update failed. Saved Journal and Laboratory evidence were not changed.</p><button className="primary-button" onClick={() => this.setState({ error: null })}>Try the workspace again</button><details><summary>Developer error</summary><pre>{this.state.error.message}</pre></details></main>;
    }
    return this.props.children;
  }
}

function liveErrorMessage(error: unknown): string {
  if (typeof error === "string" && error.trim()) {
    return error;
  }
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

function laboratoryErrorMessage(error: unknown): string {
  if (typeof error === "string" && error.trim()) return error;
  if (typeof error === "object" && error !== null && "message" in error) {
    const message = (error as { message?: string }).message;
    if (message) return message;
  }
  return "Laboratory analysis failed. No capture bytes or notes were changed.";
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
  const [assistantOpen, setAssistantOpen] = useState(true);
  const [assistantWidth, setAssistantWidth] = useState(380);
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
  const [expeditionMode, setExpeditionMode] = useState<"wireless" | "weather" | "iq" | "survey">("wireless");
  const [surveyRange, setSurveyRange] = useState({ start: "96000000", end: "99000000", dwell: "1", passes: "1" });
  const [surveyProfile, setSurveyProfile] = useState<SurveyProfile>("fm_broadcast");
  const [surveyState, setSurveyState] = useState<"idle" | "preparing" | "measuring" | "completed" | "empty" | "stopped" | "failed">("idle");
  const [surveyWindows, setSurveyWindows] = useState<SurveyWindow[]>([]);
  const [surveyCandidates, setSurveyCandidates] = useState<SurveyCandidate[]>([]);
  const [selectedSurveyCandidate, setSelectedSurveyCandidate] = useState<SurveyCandidate | null>(null);
  const [surveyProgress, setSurveyProgress] = useState({ completed: 0, total: 0 });
  const [surveyDiagnostics, setSurveyDiagnostics] = useState<string[]>([]);

  const handoffSurveyCandidate = (candidate: SurveyCandidate) => {
    const handoff = proposeCaptureCenter(candidate.centerFrequencyHz, IQ_SAMPLE_RATE_HZ);
    setSelectedSurveyCandidate(candidate);
    setCaptureFrequency(String(handoff.centerFrequencyHz));
    setCaptureTargetFrequency(candidate.centerFrequencyHz);
    setCaptureTargetCandidateId(candidate.candidateId);
    setCaptureHandoffOffset(handoff.offsetHz);
    setExpeditionMode("iq");
  };
  const [captureState, setCaptureState] = useState<CaptureState>("idle");
  const [captureFrequency, setCaptureFrequency] = useState("");
  const [captureTargetFrequency, setCaptureTargetFrequency] = useState<number | null>(null);
  const [captureTargetCandidateId, setCaptureTargetCandidateId] = useState<string | null>(null);
  const [captureHandoffOffset, setCaptureHandoffOffset] = useState<number | null>(null);
  const [captureDuration, setCaptureDuration] = useState<1 | 5 | 10>(5);
  const [captureGain, setCaptureGain] = useState<CaptureGain>({ mode: "automatic" });
  const [captureEvents, setCaptureEvents] = useState<string[]>([]);
  const [captureBytes, setCaptureBytes] = useState({ actual: 0, expected: 0 });
  const [captureResult, setCaptureResult] = useState<Extract<CaptureEvent, { event: "ended" }>["data"] | null>(null);
  const [weatherPlan, setWeatherPlan] = useState<WeatherRadioPlan | null>(null);
  const [weatherBackendVersion, setWeatherBackendVersion] = useState<string | null>(null);
  const [weatherAudioStatus, setWeatherAudioStatus] = useState<string | null>(null);
  const [weatherFrequency, setWeatherFrequency] = useState<number>(WEATHER_CHANNELS_HZ[2]);
  const [journalSessions, setJournalSessions] = useState<JournalSession[]>([]);
  const [journalLoading, setJournalLoading] = useState(true);
  const [journalError, setJournalError] = useState<string | null>(null);
  const [journalDetail, setJournalDetail] = useState<JournalSessionDetail | null>(null);
  const [selectedRunId, setSelectedRunId] = useState<string | null>(null);
  const [labCaptures, setLabCaptures] = useState<LabCapture[]>([]);
  const [labAnalysis, setLabAnalysis] = useState<LabAnalysis | null>(null);
  const [labError, setLabError] = useState<string | null>(null);
  const [labLoading, setLabLoading] = useState(false);
  const [labFeatureAnalyses, setLabFeatureAnalyses] = useState<FeatureAnalysis[]>([]);
  const [labFeatureComparison, setLabFeatureComparison] = useState<FeatureComparison | null>(null);
  const [satDumpImports, setSatDumpImports] = useState<SatDumpImport[]>([]);
  const labRequestId = useRef(0);
  const [discoveries, setDiscoveries] = useState<Discovery[]>([]);
  const [discoveriesLoaded, setDiscoveriesLoaded] = useState(false);
  const [discoveryDetail, setDiscoveryDetail] = useState<DiscoveryDetail | null>(null);
  const [discoveryComposer, setDiscoveryComposer] = useState<JournalObservation[] | null>(null);
  const [discoveryError, setDiscoveryError] = useState<string | null>(null);
  const [investigations, setInvestigations] = useState<Investigation[]>([]);
  const [investigationsLoaded, setInvestigationsLoaded] = useState(false);
  const [investigationDetail, setInvestigationDetail] = useState<InvestigationDetail | null>(null);
  const [investigationEvidence, setInvestigationEvidence] = useState<EvidenceReference[]>([]);
  const [investigationError, setInvestigationError] = useState<string | null>(null);
  const [collectionSpecimens, setCollectionSpecimens] = useState<CollectionSpecimen[]>([]);
  const [researchReturnContext, setResearchReturnContext] = useState<ResearchReturnContext | null>(null);
  const liveRunRef = useRef<string | null>(null);
  const captureRunRef = useRef<string | null>(null);
  const captureTerminalRunRef = useRef<string | null>(null);
  const surveyRunRef = useRef<string | null>(null);
  const surveyTerminalRunRef = useRef<string | null>(null);
  const [, refreshElapsed] = useState(0);

  useEffect(() => {
    const onError = (event: ErrorEvent) => console.error("[RF Pokédex] WebView error", event.error ?? event.message);
    const onRejection = (event: PromiseRejectionEvent) => console.error("[RF Pokédex] WebView unhandled rejection", event.reason);
    window.addEventListener("error", onError);
    window.addEventListener("unhandledrejection", onRejection);
    return () => { window.removeEventListener("error", onError); window.removeEventListener("unhandledrejection", onRejection); };
  }, []);

  useEffect(() => {
    const openSettings = () => setView("settings");
    window.addEventListener("rf-pokedex:open-settings", openSettings);
    return () => window.removeEventListener("rf-pokedex:open-settings", openSettings);
  }, []);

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

  useEffect(() => {
    if (view !== "investigations" && view !== "collection") return;
    let active = true;
    void Promise.all([listInvestigations(), listCollectionSpecimens()]).then(([items, specimens]) => {
      if (active) { setInvestigations(items ?? []); setCollectionSpecimens(specimens ?? []); setInvestigationsLoaded(true); setInvestigationError(null); }
    }).catch((error) => { if (active) setInvestigationError(journalErrorMessage(error)); });
    return () => { active = false; };
  }, [view]);

  useEffect(() => {
    if (view !== "investigations") return;
    void listInvestigationEvidence().then((items) => setInvestigationEvidence(items ?? [])).catch((error) => setInvestigationError(journalErrorMessage(error)));
  }, [view]);

  useEffect(() => {
    if (view !== "laboratory") return;
    void Promise.all([listLabCaptures(), listSatDumpImports()]).then(([captures, imports]) => { setLabCaptures(captures ?? []); setSatDumpImports(imports ?? []); }).catch((error) => setLabError(`Laboratory catalog error: ${laboratoryErrorMessage(error)}`));
  }, [view]);
  useEffect(() => {
    if (!labAnalysis?.capture.captureId) return;
    void listLabFeatureAnalyses(labAnalysis.capture.captureId).then((items) => setLabFeatureAnalyses((current) => [...(items ?? []), ...current.filter((item) => item.capture.captureId !== labAnalysis.capture.captureId)] )).catch(() => undefined);
    setLabFeatureComparison(null);
  }, [labAnalysis?.capture.captureId]);

  const openLabDemo = async () => {
    const requestId = ++labRequestId.current;
    setLabLoading(true); setLabError(null);
    try { const result = await openSyntheticLabDemo(); if (requestId === labRequestId.current) setLabAnalysis(result); } catch (error) { if (requestId === labRequestId.current) setLabError(laboratoryErrorMessage(error)); } finally { if (requestId === labRequestId.current) setLabLoading(false); }
  };
  const analyzeLab = async (capture: LabCapture, fft: number, window: string, start: number, hop?: number) => {
    const requestId = ++labRequestId.current;
    setLabLoading(true); setLabError(null);
    try { const result = await analyzeLabCapture(capture.captureId, fft, window, start, hop); if (requestId === labRequestId.current) setLabAnalysis(result); } catch (error) { if (requestId === labRequestId.current) setLabError(laboratoryErrorMessage(error)); } finally { if (requestId === labRequestId.current) setLabLoading(false); }
  };
  const openCapturedLab = async (captureId: string) => {
    try {
      const captures = await listLabCaptures();
      setLabCaptures(captures);
      const capture = captures.find((item) => item.captureId === captureId);
      if (!capture) throw new Error("The completed I/Q capture is not present in the Laboratory catalog.");
      setView("laboratory");
      await analyzeLab(capture, 1024, "hann", 0);
    } catch (error) {
      setLabError(laboratoryErrorMessage(error));
    }
  };
  const openResearchCapture = async (captureId: string, context: ResearchReturnContext) => {
    setResearchReturnContext(context);
    await openCapturedLab(captureId);
  };
  const openResearchJournal = async (runId: string, context: ResearchReturnContext) => {
    setResearchReturnContext(context);
    try { setSelectedRunId(runId); setJournalDetail(await getJournalSession(runId)); setJournalError(null); setView("journal"); }
    catch (error) { setJournalError(journalErrorMessage(error)); }
  };
  const returnToResearch = async () => {
    if (!researchReturnContext) return;
    try { setInvestigationDetail(await getInvestigation(researchReturnContext.investigationId)); setInvestigationError(null); setView("investigations"); }
    catch (error) { setInvestigationError(journalErrorMessage(error)); }
  };
  const beginExperimentHandoff = (experiment: ResearchExperiment) => {
    const settings = experiment.plannedSettings;
    setResearchReturnContext({ investigationId: experiment.investigationId, experimentId: experiment.experimentId });
    if (experiment.templateId === "focused-iq-capture" && typeof settings.centerFrequencyHz === "number") {
      setExpeditionMode("iq"); setCaptureFrequency(String(settings.centerFrequencyHz));
      if (settings.durationSeconds === 1 || settings.durationSeconds === 5 || settings.durationSeconds === 10) setCaptureDuration(settings.durationSeconds);
      setView("explore");
    } else if ((experiment.templateId === "repeat-bounded-survey" || experiment.templateId === "overlapping-window-survey") && typeof settings.startFrequencyHz === "number" && typeof settings.endFrequencyHz === "number") {
      setExpeditionMode("survey"); setSurveyRange({ start: String(settings.startFrequencyHz), end: String(settings.endFrequencyHz), dwell: String(settings.dwellSeconds ?? 1), passes: String(settings.passes ?? 1) }); setView("explore");
    } else {
      setView("laboratory");
    }
  };
  const importLabFiles = async (metadataPath?: string, dataPath?: string, rawFormat?: string, rawRate?: number, center?: number) => {
    if (!dataPath) return;
    setLabLoading(true); setLabError(null);
    try { const capture = await importLabPaths({ metadataPath, dataPath, rawFormat, sampleRateHz: rawRate, centerFrequencyHz: center }); setLabCaptures((current) => [capture, ...current.filter((item) => item.captureId !== capture.captureId)]); await analyzeLab(capture, 1024, "hann", 0); } catch (error) { setLabError(laboratoryErrorMessage(error)); setLabLoading(false); }
  };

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
    const anyAcquisitionActive = surveyState === "preparing" || surveyState === "measuring"
      || captureState === "preparing" || captureState === "recording" || captureState === "stopping"
      || liveState === "preparing" || liveState === "starting_decoder" || liveState === "process_running" || liveState === "stopping";
    if (!selectedReceiver || anyAcquisitionActive) return;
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
       if (expeditionMode === "survey") {
          setSurveyState("preparing"); setSurveyWindows([]); setSurveyCandidates([]); setSelectedSurveyCandidate(null); setSurveyDiagnostics([]); setSurveyProgress({ completed: 0, total: 0 }); surveyRunRef.current = null; surveyTerminalRunRef.current = null;
          try {
             await startDiscoverySurvey({ receiver: selectedReceiver, startFrequencyHz: Number(surveyRange.start), endFrequencyHz: Number(surveyRange.end), dwellSeconds: Number(surveyRange.dwell), passes: Number(surveyRange.passes) }, (event: SurveyEvent) => {
              if (surveyRunRef.current && event.data.runId !== surveyRunRef.current) return;
              surveyRunRef.current = surveyRunRef.current ?? event.data.runId;
             if (event.event === "started") { setSurveyState("measuring"); setSurveyProgress({ completed: 0, total: event.data.totalWindows }); setLiveRunId(event.data.runId); setLiveState("process_running"); }
              if (event.event === "window") { setSurveyWindows((current) => [...current, event.data.window]); setSurveyProgress({ completed: event.data.completedWindows, total: event.data.totalWindows }); }
              if (event.event === "candidate") setSurveyCandidates((current) => current.some((item) => item.candidateId === event.data.candidate.candidateId) ? current : [...current, event.data.candidate]);
              if (event.event === "stage") setSurveyDiagnostics((current) => [...current, `${event.data.stage}: ${event.data.message}`].slice(-10));
              if (event.event === "ended") { if (surveyTerminalRunRef.current === event.data.runId) return; surveyTerminalRunRef.current = event.data.runId; setSurveyWindows(event.data.windows); setSurveyCandidates(event.data.candidates); setSurveyProgress((current) => ({ completed: event.data.windows.length, total: current.total })); setSurveyDiagnostics(event.data.diagnosticTail); setSurveyState(event.data.outcome === "empty" ? "empty" : event.data.outcome === "stopped" ? "stopped" : event.data.outcome === "ended" && event.data.journalPersisted ? "completed" : "failed"); setLiveState(event.data.outcome === "ended" && event.data.journalPersisted ? "completed" : event.data.outcome === "stopped" || event.data.outcome === "empty" ? "completed" : "failed"); }
           }, (message) => { setSurveyState("failed"); setSurveyDiagnostics((current) => [...current, message]); });
         } catch (error) { setSurveyState("failed"); setSurveyDiagnostics([liveErrorMessage(error)]); }
         return;
        }
        if (expeditionMode === "iq") {
         const centerFrequencyHz = Number(captureFrequency);
         if (!Number.isSafeInteger(centerFrequencyHz) || centerFrequencyHz < 1 || centerFrequencyHz > 6_000_000_000) {
           setCaptureState("failed");
           setCaptureEvents(["Center frequency must be an integer between 1 Hz and 6 GHz."]);
           return;
         }
          setCaptureState("preparing"); setCaptureEvents([]); setCaptureResult(null); setCaptureBytes({ actual: 0, expected: 0 }); captureRunRef.current = null; captureTerminalRunRef.current = null;
          try {
             const runId = await startIqCapture({ receiver: selectedReceiver, centerFrequencyHz, durationSeconds: captureDuration, sampleRateHz: IQ_SAMPLE_RATE_HZ, gain: captureGain }, (event) => {
             if (captureRunRef.current && event.data.runId !== captureRunRef.current) return;
             captureRunRef.current = event.data.runId;
             if (event.event === "started") { setCaptureState("recording"); setLiveState("process_running"); setCaptureBytes({ actual: 0, expected: event.data.expectedBytes }); }
             if (event.event === "progress") setCaptureBytes({ actual: event.data.bytes, expected: event.data.expectedBytes });
             if (event.event === "stage" || event.event === "diagnostic") setCaptureEvents((current) => [...current, event.event === "stage" ? `[${event.data.stage}] ${event.data.message}` : `${event.data.stream}: ${event.data.message}`].slice(-12));
             if (event.event === "ended") {
               if (captureTerminalRunRef.current === event.data.runId) return;
               captureTerminalRunRef.current = event.data.runId;
               const successful = event.data.outcome === "ended" && event.data.journalPersisted && event.data.capture !== null;
               const stopped = event.data.outcome === "stopped";
               setCaptureResult(event.data);
               setLiveEndedAt(Date.now());
               setLiveState(stopped || successful ? "completed" : "failed");
               if (event.data.capture) setLabCaptures((current) => [event.data.capture!, ...current.filter((item) => item.captureId !== event.data.capture!.captureId)]);
               setCaptureState(successful ? "completed" : stopped ? "stopped" : "failed");
               setCaptureBytes({ actual: event.data.actualBytes, expected: event.data.expectedBytes });
               setCaptureEvents((current) => [...current, ...(successful || stopped ? [] : [event.data.journalError ?? "The capture did not produce a verified Laboratory reference."]), ...event.data.diagnosticTail].slice(-12));
             }
           }, (message) => { console.error("[RF Pokédex] I/Q capture event rejected", message); setCaptureState("failed"); setLiveState("failed"); setCaptureEvents((current) => [...current, message].slice(-12)); });
         } catch (error) { setCaptureState("failed"); setLiveState("failed"); setCaptureEvents([liveErrorMessage(error)]); }
        return;
      }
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
          }, weatherFrequency);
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
    if (expeditionMode === "survey") { if (surveyState === "preparing" || surveyState === "measuring") { setSurveyState("stopped"); try { await stopDiscoverySurvey(); } catch (error) { setSurveyState("failed"); setSurveyDiagnostics([liveErrorMessage(error)]); } } return; }
    if (expeditionMode === "iq") { if (captureState === "preparing" || captureState === "recording") { setCaptureState("stopping"); try { await stopIqCapture(); } catch (error) { setCaptureState("failed"); setCaptureEvents([liveErrorMessage(error)]); } } return; }
    if (liveState !== "preparing" && liveState !== "starting_decoder" && liveState !== "process_running") return;
    setLiveState("stopping");
     try { await (expeditionMode === "weather" ? stopWeatherRadio() : stopLiveExpedition()); } catch (error) { setLiveState("failed"); setLiveDiagnostics([liveErrorMessage(error)]); }
  };

  const assistantContext = view === "investigations"
    ? { screen: "investigations", recordType: investigationDetail ? "investigation" : null, recordId: investigationDetail?.investigation.investigationId ?? null, label: investigationDetail?.investigation.title ?? "Investigation index" }
    : view === "laboratory"
      ? { screen: "laboratory", recordType: labAnalysis?.capture ? "lab_capture" : null, recordId: labAnalysis?.capture.captureId ?? null, label: labAnalysis?.capture.title ?? "Laboratory catalog" }
      : view === "journal"
        ? { screen: "journal", recordType: selectedRunId ? "journal_session" : null, recordId: selectedRunId, label: journalDetail?.session.runId ?? "Journal index" }
        : view === "collection"
          ? { screen: "collection", recordType: null, recordId: null, label: "Collection" }
          : view === "explore"
            ? { screen: "explore", recordType: selectedSurveyCandidate ? "survey_candidate" : null, recordId: selectedSurveyCandidate?.candidateId ?? null, label: selectedSurveyCandidate ? `Measured candidate ${selectedSurveyCandidate.centerFrequencyHz / 1_000_000} MHz` : "Explore workbench" }
            : { screen: "settings", recordType: null, recordId: null, label: "Settings" };

  useEffect(() => {
    const openSource = (event: Event) => {
      const source = (event as CustomEvent<ResearchSource>).detail;
      if (!source?.navigationId) return;
      const context = { investigationId: investigationDetail?.investigation.investigationId ?? "" };
      if (source.navigationType === "lab_capture") void openResearchCapture(source.navigationId, context);
      else if (source.navigationType === "journal_session") void openResearchJournal(source.navigationId, context);
    };
    window.addEventListener("rf-pokedex:open-research-source", openSource);
    return () => window.removeEventListener("rf-pokedex:open-research-source", openSource);
  }, [investigationDetail?.investigation.investigationId]);

  return (
    <div className={`app-shell ${assistantOpen ? "assistant-visible" : "assistant-hidden"}`} style={{ "--assistant-width": `${assistantWidth}px` } as CSSProperties}>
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
             active={view === "laboratory"}
             onClick={() => setView("laboratory")}
             icon="⌬"
             label="Laboratory"
             count={labCaptures.length || undefined}
           />
           <NavItem
             active={view === "investigations"}
             onClick={() => setView("investigations")}
             icon="✎"
             label="Investigations"
             count={investigationsLoaded && investigations.length > 0 ? investigations.length : undefined}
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
           <NavItem
             active={view === "settings"}
             onClick={() => setView("settings")}
             icon="⚙"
             label="Settings"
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
            {!assistantOpen && <button className="assistant-reopen" onClick={() => setAssistantOpen(true)} aria-label="Open AI research assistant">AI assistant <span>←</span></button>}
            <span className="no-hardware">
              <span className="status-ring" />
              {liveState === "process_running"
                ? expeditionMode === "iq" ? "I/Q capture running · reception unestablished" : "Decoder process running · reception unestablished"
                : liveState === "preparing"
                  ? "Preparing receiver"
                  : liveState === "starting_decoder"
                    ? "Starting decoder"
                  : "No active reception"}
            </span>
          </div>
        </header>

        {view === "explore" && (
          <>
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
                weatherFrequency={weatherFrequency}
               onWeatherFrequency={setWeatherFrequency}
               onModeChange={(mode) => { setExpeditionMode(mode); if (mode !== "iq") { setCaptureTargetFrequency(null); setCaptureTargetCandidateId(null); setCaptureHandoffOffset(null); } setLivePlan(null); setWeatherPlan(null); setWeatherAudioStatus(null); }}
             onProfileChange={setProfile}
             onStartLive={startLive}
              onStopLive={stopLive}
               captureState={captureState}
               captureFrequency={captureFrequency}
               captureTargetFrequency={captureTargetFrequency}
               captureTargetCandidateId={captureTargetCandidateId}
               captureHandoffOffset={captureHandoffOffset}
             captureDuration={captureDuration}
             captureGain={captureGain}
              onCaptureGain={setCaptureGain}
              captureEvents={captureEvents}
              captureBytes={captureBytes}
              captureResult={captureResult}
              onCaptureFrequency={setCaptureFrequency}
              onCaptureDuration={setCaptureDuration}
              onCaptureStart={startLive}
              onCaptureStop={stopLive}
              onCaptureLaboratory={(captureId) => { void openCapturedLab(captureId); }}
               onCaptureJournal={() => setView("journal")}
               surveyState={surveyState}
               surveyRange={surveyRange}
               surveyWindows={surveyWindows}
               surveyCandidates={surveyCandidates}
               selectedSurveyCandidate={selectedSurveyCandidate}
               surveyProgress={surveyProgress}
              surveyDiagnostics={surveyDiagnostics}
              surveyProfile={surveyProfile}
  onSurveyProfile={(value) => { setSurveyProfile(value); const preset = SURVEY_PROFILES[value]; setSurveyRange((current) => ({ ...current, start: preset.start, end: preset.end, dwell: preset.dwell })); }}
                onSurveyRange={setSurveyRange}
                onSelectSurveyCandidate={handoffSurveyCandidate}
             />
          </>
         )}
           {view === "laboratory" && <Laboratory captures={labCaptures} analysis={labAnalysis} loading={labLoading} error={labError} featureAnalyses={labFeatureAnalyses} comparison={labFeatureComparison} onExtract={async (capture, fft, window, hop) => { const features = await extractLabFeatures(capture.captureId, fft, window, hop); setLabFeatureAnalyses((current) => [features, ...current.filter((item) => item.analysisId !== features.analysisId)]); return features; }} onCompare={async (baseline, followUp) => { const comparison = await compareLabFeatures(baseline.analysisId, followUp.analysisId); setLabFeatureComparison(comparison); }} satDumpImports={satDumpImports} onSatDumpImport={async (path, sourceKind) => { setLabError(null); try { const imported = await importSatDumpDirectory(path, sourceKind); setSatDumpImports((current) => [imported, ...current.filter((item) => item.importId !== imported.importId)]); } catch (error) { setLabError(laboratoryErrorMessage(error)); } }} returnContext={researchReturnContext} onReturn={returnToResearch} onDemo={() => void openLabDemo()} onImport={importLabFiles} onAnalyze={(capture, fft, window, start, hop) => void analyzeLab(capture, fft, window, start, hop)} onSave={async (capture, title, notes) => { const saved = await saveLabCaptureNotes(capture.captureId, title, notes); setLabAnalysis((current) => current ? { ...current, capture: saved } : current); setLabCaptures((current) => current.map((item) => item.captureId === saved.captureId ? saved : item)); }} onCorrect={async (capture, rate, center, reason) => { const corrected = await correctLabCaptureParameters(capture.captureId, rate, center, reason); setLabCaptures((current) => current.map((item) => item.captureId === corrected.captureId ? corrected : item)); return corrected; }} />}
         {view === "collection" && (
          <Collection
            discoveries={discoveries}
            sampleObservations={observations}
            detail={discoveryDetail}
            error={discoveryError}
            onLoad={() => setView("journal")}
            onSelect={async (discoveryId) => { try { setDiscoveryDetail(await getDiscovery(discoveryId)); } catch (error) { setDiscoveryError(journalErrorMessage(error)); } }}
             onSelectSynthetic={setSelected}
             specimens={collectionSpecimens}
             investigations={investigations}
             onOpenInvestigation={async (investigationId) => { try { setInvestigationDetail(await getInvestigation(investigationId)); setInvestigationError(null); setView("investigations"); } catch (error) { setInvestigationError(journalErrorMessage(error)); } }}
             onRefresh={() => { void Promise.all([listDiscoveries(), listCollectionSpecimens()]).then(([items, specimens]) => { setDiscoveries(items); setCollectionSpecimens(specimens); }); }}
           />
         )}
          {view === "investigations" && <Investigations investigations={investigations} specimens={collectionSpecimens} detail={investigationDetail} evidence={investigationEvidence} error={investigationError} onSelect={async (id) => { try { setInvestigationDetail(await getInvestigation(id)); setInvestigationError(null); } catch (error) { setInvestigationError(journalErrorMessage(error)); } }} onCreated={async () => { setInvestigations(await listInvestigations()); setInvestigationsLoaded(true); }} onRefresh={async () => { setInvestigations(await listInvestigations()); setInvestigationEvidence(await listInvestigationEvidence()); }} onCollection={async (request) => { await createCollectionSpecimen(request); setCollectionSpecimens(await listCollectionSpecimens()); }} onOpenCollection={() => setView("collection")} onOpenJournal={(runId, context) => void openResearchJournal(runId, context ?? { investigationId: investigationDetail?.investigation.investigationId ?? "" })} onOpenSurvey={(runId, context) => void openResearchJournal(runId, context ?? { investigationId: investigationDetail?.investigation.investigationId ?? "" })} onOpenCapture={(captureId, context) => void openResearchCapture(captureId, context ?? { investigationId: investigationDetail?.investigation.investigationId ?? "" })} onHandoff={beginExperimentHandoff} />}
         {view === "journal" && (
          <Journal
            result={result}
            sessions={journalSessions}
            loading={journalLoading}
            error={journalError}
             detail={journalDetail}
             selectedRunId={selectedRunId}
             returnContext={researchReturnContext}
             onReturn={returnToResearch}
             onOpenSession={async (runId) => {
              try { setSelectedRunId(runId); setJournalDetail(await getJournalSession(runId)); setJournalError(null); }
              catch (error) { setJournalError(journalErrorMessage(error)); }
             }}
             onOpenCapture={async (captureId) => { try { const captures = await listLabCaptures(); setLabCaptures(captures); const capture = captures.find((item) => item.captureId === captureId); if (!capture) throw new Error("The linked Laboratory capture is missing."); setView("laboratory"); await analyzeLab(capture, 1024, "hann", 0); } catch (error) { setJournalError(laboratoryErrorMessage(error)); } }}
            onCreateDiscovery={setDiscoveryComposer}
            onLoad={() => loadFixture()}
            onLoadEmpty={() => loadFixture(emptyJsonl)}
          />
         )}
         {view === "settings" && <Settings />}
       </main>

       <AssistantPanel open={assistantOpen} width={assistantWidth} currentContext={assistantContext} onCollapse={() => setAssistantOpen(false)} onWidthChange={setAssistantWidth} />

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

function Laboratory({
  captures, analysis, loading, error, featureAnalyses, comparison, onExtract, onCompare, satDumpImports, onSatDumpImport, returnContext, onReturn, onDemo, onImport, onAnalyze, onSave, onCorrect,
}: {
  captures: LabCapture[]; analysis: LabAnalysis | null; loading: boolean; error: string | null; onDemo: () => void;
  featureAnalyses: FeatureAnalysis[]; comparison: FeatureComparison | null;
  onExtract: (capture: LabCapture, fft: number, window: string, hop: number) => Promise<FeatureAnalysis>;
  onCompare: (baseline: FeatureAnalysis, followUp: FeatureAnalysis) => Promise<void>;
  satDumpImports: SatDumpImport[]; onSatDumpImport: (path: string, sourceKind: SatDumpImport["sourceKind"]) => Promise<void>;
  returnContext: ResearchReturnContext | null; onReturn: () => void;
  onImport: (metadataPath?: string, dataPath?: string, rawFormat?: string, rawRate?: number, center?: number) => void;
  onAnalyze: (capture: LabCapture, fft: number, window: string, start: number, hop?: number) => void;
  onSave: (capture: LabCapture, title: string, notes: string) => Promise<void>;
  onCorrect: (capture: LabCapture, rate: number, center: number | null, reason: string) => Promise<LabCapture>;
}) {
  const [rawFormat, setRawFormat] = useState("cu8");
  const [rawRate, setRawRate] = useState("1024000");
  const [center, setCenter] = useState("");
  const [fft, setFft] = useState(1024);
  const [windowName, setWindowName] = useState("hann");
  const [start, setStart] = useState(0);
  const [notes, setNotes] = useState(analysis?.capture.notes ?? "");
  const [title, setTitle] = useState(analysis?.capture.title ?? "");
  const [saveFeedback, setSaveFeedback] = useState<string | null>(null);
  const [correctionReason, setCorrectionReason] = useState("");
  const [correctionRate, setCorrectionRate] = useState("");
  const [correctionCenter, setCorrectionCenter] = useState("");
  const [satDumpSourceKind, setSatDumpSourceKind] = useState<SatDumpImport["sourceKind"]>("user_captured_satdump");
  const [baselineFeatureId, setBaselineFeatureId] = useState("");
  const [followUpFeatureId, setFollowUpFeatureId] = useState("");
  useEffect(() => { setNotes(analysis?.capture.notes ?? ""); setTitle(analysis?.capture.title ?? ""); setCorrectionRate(analysis ? String(analysis.capture.sampleRateHz) : ""); setCorrectionCenter(analysis?.capture.centerFrequencyHz === null || !analysis ? "" : String(analysis.capture.centerFrequencyHz)); }, [analysis?.capture.captureId]);
  const capture = analysis?.capture ?? captures[0] ?? null;
  const sourceLabel = analysis?.capture.sourceKind === "generated_synthetic_fixture" ? "SYNTHETIC DEMO" : analysis?.capture.sourceName.startsWith("rtl_sdr live capture ") ? "LIVE RTL-SDR CAPTURE" : "IMPORTED REAL / USER-DECLARED";
  const chooseSigmf = async () => {
    const metadata = await openFileDialog({ multiple: false, directory: false, filters: [{ name: "SigMF metadata", extensions: ["sigmf-meta", "json"] }] });
    if (typeof metadata !== "string") return;
    const data = await openFileDialog({ multiple: false, directory: false, filters: [{ name: "SigMF data", extensions: ["sigmf-data"] }] });
    if (typeof data === "string") onImport(metadata, data);
  };
  const chooseRaw = async () => {
    const data = await openFileDialog({ multiple: false, directory: false, filters: [{ name: "Raw IQ recordings", extensions: ["iq", "bin", "raw", "dat", "cu8", "cf32", "cf32_le"] }] });
    if (typeof data === "string") onImport(undefined, data, rawFormat, Number(rawRate), center ? Number(center) : undefined);
  };
  const chooseSatDump = async () => { const directory = await openFileDialog({ multiple: false, directory: true }); if (typeof directory === "string") await onSatDumpImport(directory, satDumpSourceKind); };
  return <div className="page laboratory-page">
     <div className="page-heading"><div><p className="eyebrow">OFFLINE DSP / TASK 007</p><h1>Laboratory.</h1><p className="lede">Inspect actual complex samples with repeatable transforms. This workspace never acquires live RF.</p></div><div>{returnContext && <button className="secondary-button" onClick={onReturn}>Return to experiment</button>}<div className="heading-mark" aria-hidden="true"><span>MEASURE / REPLAY</span><b>⌬</b></div></div></div>
    <div className="notice lab-notice"><div className="notice-icon">i</div><div><strong>Measured data stays separate from interpretation.</strong><p>I/Q is a pair of sampled components. The FFT turns a selected time window into frequency bins; the waterfall repeats that calculation over actual sample times. Levels are relative dB, not calibrated dBm or SNR.</p></div></div>
     <section className="lab-import-grid" aria-label="Laboratory import controls">
      <article className="lab-card"><p className="eyebrow">OPEN EVIDENCE</p><h2>Import a recording</h2><p>Choose <strong>SigMF</strong> when you have a <code>.sigmf-meta</code> JSON file and its matching <code>.sigmf-data</code> file. The metadata supplies the datatype, sample rate and optional center frequency; the paired-data picker does not accept standalone <code>.iq</code> files.</p><p>Choose <strong>raw IQ</strong> for a standalone recording such as <code>noaa_test.iq</code>. Raw bytes are never interpreted from the extension: select the true format and enter the true sample rate and optional center frequency first.</p><div className="lab-actions"><button className="primary-button" onClick={() => void chooseSigmf()} disabled={loading}>Choose SigMF metadata <span>→</span></button><button className="secondary-button" onClick={() => void chooseRaw()} disabled={loading}>Choose raw IQ (.iq supported)</button></div><p className="raw-example"><strong>Expected raw example:</strong> <code>cu8</code> · <code>1,024,000 Hz</code> · center <code>162,350,000 Hz</code> when that is the known tuned center.</p><div className="raw-import-fields"><label>Raw format<select value={rawFormat} onChange={(event) => setRawFormat(event.target.value)}><option value="cu8">cu8 · unsigned 8-bit IQ</option><option value="cf32_le">cf32_le · float32 IQ</option></select></label><label>Rate (Hz)<input type="number" min="1" value={rawRate} onChange={(event) => setRawRate(event.target.value)} /></label><label>Center (Hz, optional)<input type="number" value={center} onChange={(event) => setCenter(event.target.value)} placeholder="unknown" /></label></div></article>
       <article className="lab-card demo-card"><p className="eyebrow">SATDUMP EVIDENCE / TASK 008</p><h2>Import an output directory</h2><p>Reads known metadata and records file provenance without starting SatDump or changing the selected files. Empty frames and metadata-only attempts remain unsuccessful or unknown.</p><label>Evidence source<select value={satDumpSourceKind} onChange={(event) => setSatDumpSourceKind(event.target.value as SatDumpImport["sourceKind"])}><option value="user_captured_satdump">User-captured SatDump output</option><option value="external_reference">External reference output</option><option value="synthetic_test_fixture">Synthetic test fixture</option></select></label><button className="secondary-button" onClick={() => void chooseSatDump()} disabled={loading}>Choose SatDump directory <span>→</span></button><span className="source-badge"><span className="source-dot" /> NO PROCESS EXECUTION</span></article>
       <article className="lab-card demo-card"><p className="eyebrow">LEARNING FIXTURE</p><h2>Deterministic two-tone burst</h2><p>Generated by Rust from known samples. It is useful for learning and tests, never a field recording or Collection evidence.</p><button className="secondary-button" onClick={onDemo} disabled={loading}>{loading ? "Computing…" : "Open labeled demo"} <span>⌬</span></button><span className="source-badge"><span className="source-dot" /> SYNTHETIC DEMO</span></article>
      </section>
      {satDumpImports.length > 0 && <section className="lab-card saved-captures" aria-labelledby="satdump-imports-title"><div className="section-heading"><div><p className="eyebrow">PERSISTENT SATELLITE EVIDENCE</p><h2 id="satdump-imports-title">SatDump imports <span className="heading-count">{satDumpImports.length}</span></h2></div><span className="muted-text">original paths and file hashes retained</span></div><div className="saved-capture-list">{satDumpImports.map((item) => <article className="saved-capture satdump-import" key={item.importId}><span className="saved-capture-kind real-kind">{item.sourceKind.replaceAll("_", " ")}</span><strong>{item.sourcePath}</strong><span>{item.totalFiles} files · {item.supportedFiles} recognized · {item.decodedProductCount} decoded product metadata · {item.imageProductCount} image product metadata</span><span>{item.unknowns.length ? item.unknowns.join(" ") : "No additional unknowns recorded."}</span>{item.files.map((file) => <small key={file.fileId}>{file.relativePath} · {file.status}{file.error ? ` · ${file.error}` : ""}</small>)}</article>)}</div></section>}
    {error && <div className="live-error" role="alert"><strong>Laboratory operation failed.</strong><span>{error}</span></div>}
     <section className="lab-card saved-captures" aria-labelledby="saved-captures-title"><div className="section-heading"><div><p className="eyebrow">PERSISTENT CATALOG</p><h2 id="saved-captures-title">Saved recordings <span className="heading-count">{captures.length}</span></h2></div><span className="muted-text">references survive restart</span></div>{captures.length ? <div className="saved-capture-list">{captures.map((item) => <button className={`saved-capture ${analysis?.capture.captureId === item.captureId ? "selected" : ""}`} key={item.captureId} onClick={() => { setStart(0); onAnalyze(item, 1024, "hann", 0); }}><span className={`saved-capture-kind ${item.sourceKind === "generated_synthetic_fixture" ? "synthetic-kind" : "real-kind"}`}>{item.sourceKind === "generated_synthetic_fixture" ? "SYNTHETIC DEMO" : item.sourceName.startsWith("rtl_sdr live capture ") ? "LIVE RTL-SDR CAPTURE" : "IMPORTED REAL / USER-DECLARED"}</span><strong>{item.title}</strong><span>{new Date(item.importedAtMs).toLocaleString()} · {item.datatype} · {item.sampleRateHz.toLocaleString()} Hz · {item.centerFrequencyHz === null ? "center unknown" : `${item.centerFrequencyHz.toLocaleString()} Hz`}</span><span>integrity: {item.integrity} · {item.dataBytes.toLocaleString()} bytes</span></button>)}</div> : <p className="saved-capture-empty">No saved recordings yet. Imported bytes and the synthetic demo appear here only after successful catalog insertion.</p>}</section>
    {!analysis ? <div className="lab-empty"><div className="empty-glyph">⌬</div><h2>Import an I/Q recording</h2><p>Choose documented sample bytes or open the clearly labeled synthetic demonstration. No blank chart represents missing evidence.</p></div> : <>
      <section className="lab-card capture-summary"><div><span className="source-badge"><span className="source-dot" /> {sourceLabel}</span><h2>{analysis.capture.title}</h2><p>{analysis.capture.sourceName} · integrity {analysis.capture.integrity} · SHA-256 <code>{analysis.capture.dataSha256.slice(0, 20)}…</code></p></div><div className="capture-facts"><Fact label="Datatype" value={analysis.capture.datatype} /><Fact label="Samples" value={analysis.capture.sampleCount.toLocaleString()} /><Fact label="Rate" value={`${analysis.capture.sampleRateHz.toLocaleString()} Hz`} /><Fact label="Center" value={analysis.capture.centerFrequencyHz === null ? "Unknown · baseband" : `${analysis.capture.centerFrequencyHz.toLocaleString()} Hz`} /></div></section>
       <section className="lab-card lab-controls"><label>FFT size<select value={fft} onChange={(event) => { const next = Number(event.target.value); setFft(next); onAnalyze(analysis.capture, next, windowName, start); }}><option value="1024">1024</option><option value="2048">2048</option><option value="4096">4096</option></select><small>{analysis.binResolutionHz.toFixed(2)} Hz bins · {analysis.selectedDurationSeconds.toFixed(4)} s window</small></label><label>Window<select value={windowName} onChange={(event) => { setWindowName(event.target.value); onAnalyze(analysis.capture, fft, event.target.value, start); }}><option value="hann">Hann · lower leakage</option><option value="rectangular">Rectangular · narrow response</option></select><small>Hann reduces leakage; Rectangular preserves a narrower response but leaks more off-bin.</small></label><label>Position in recording (sample)<input type="number" min="0" max={Math.max(0, analysis.capture.sampleCount - fft)} value={start} onChange={(event) => setStart(Number(event.target.value))} onBlur={() => onAnalyze(analysis.capture, fft, windowName, start)} /><input aria-label="Position in recording time scrubber" type="range" min="0" max={Math.max(0, analysis.capture.sampleCount - fft)} value={Math.min(start, Math.max(0, analysis.capture.sampleCount - fft))} onChange={(event) => setStart(Number(event.target.value))} onBlur={() => onAnalyze(analysis.capture, fft, windowName, start)} /><small>{(start / analysis.capture.sampleRateHz).toFixed(4)} s start · use the scrubber to inspect another region</small></label><label>Hop / overlap<select value={analysis.hopSize} onChange={(event) => onAnalyze(analysis.capture, fft, windowName, start, Number(event.target.value))}><option value={Math.floor(fft / 2)}>{Math.floor(fft / 2)} · 50% overlap</option><option value={fft}>{fft} · no overlap</option></select><small>Temporal spacing between FFT frames; waterfall coverage is bounded to the displayed rows.</small></label><div className="lab-window-readout"><span>Selected waterfall interval</span><strong>{(analysis.waterfallStartSeconds ?? analysis.waterfallTimesSeconds[0] ?? 0).toFixed(4)}–{(analysis.waterfallEndSeconds ?? ((analysis.waterfallTimesSeconds.at(-1) ?? 0) + analysis.selectedDurationSeconds)).toFixed(4)} s</strong><small>bounded to {analysis.waterfall.length} frames; recording duration {analysis.capture.durationSeconds.toFixed(4)} s</small></div></section>
       <section className="lab-card feature-panel" aria-labelledby="feature-analysis-title"><div className="section-heading"><div><p className="eyebrow">TASK 011A / NUMERICAL FEATURES</p><h2 id="feature-analysis-title">Measure and compare</h2></div><span className="muted-text">bounded representative windows</span></div><p>Features are deterministic relative measurements, not dBm, SNR, modulation labels, or transmitter identity. Extraction samples up to eight evenly spaced windows and records the source hash, settings, coverage, and warnings.</p><div className="lab-actions"><button className="secondary-button" onClick={() => void onExtract(analysis.capture, fft, windowName, analysis.hopSize)} disabled={loading}>{loading ? "Extracting…" : "Extract numerical features"}</button></div>{featureAnalyses.length > 0 && <><div className="feature-list">{featureAnalyses.map((item) => <div className="feature-record" key={item.analysisId}><strong>{item.capture.title}</strong><span>{item.featureSchemaVersion} · {item.windowStarts.length} windows · {item.spectralFlatness.toFixed(3)} flatness · {item.occupiedBandwidthHz.toFixed(0)} Hz occupied bandwidth</span><span className={item.trustworthyForComparison ? "quality-good" : "quality-warning"}>{item.trustworthyForComparison ? "eligible for quality-gated comparison" : "inspectable, score restricted by quality"}</span></div>)}</div><div className="feature-compare-controls"><label>Baseline analysis<select value={baselineFeatureId} onChange={(event) => setBaselineFeatureId(event.target.value)}><option value="">Choose analysis</option>{featureAnalyses.map((item) => <option key={item.analysisId} value={item.analysisId}>{item.capture.title} · {item.analysisId.slice(-8)}</option>)}</select></label><label>Follow-up analysis<select value={followUpFeatureId} onChange={(event) => setFollowUpFeatureId(event.target.value)}><option value="">Choose analysis</option>{featureAnalyses.map((item) => <option key={item.analysisId} value={item.analysisId}>{item.capture.title} · {item.analysisId.slice(-8)}</option>)}</select></label><button className="secondary-button" disabled={!baselineFeatureId || !followUpFeatureId || baselineFeatureId === followUpFeatureId} onClick={() => { const baseline = featureAnalyses.find((item) => item.analysisId === baselineFeatureId); const followUp = featureAnalyses.find((item) => item.analysisId === followUpFeatureId); if (baseline && followUp) void onCompare(baseline, followUp); }}>Compare selected analyses</button></div></>}{comparison && <div className="feature-comparison" role="status"><strong>{comparison.assessment.replaceAll("_", " ")}{comparison.score === null ? " · no quantitative score" : ` · score ${(comparison.score * 100).toFixed(1)}%`}</strong>{comparison.limitations.map((item) => <span key={item} className="quality-warning">Limitation: {item}</span>)}<div className="feature-metrics">{comparison.values.map((item) => <span key={item.label}><b>{item.label}</b> {item.difference >= 0 ? "+" : ""}{item.difference.toFixed(3)} {item.unit}</span>)}</div><small>Similarity is a feature-space comparison under the recorded eligibility rules. It is not evidence of a common transmitter.</small></div>}</section>
       <section className="plot-grid"><Plot title="Spectrum" subtitle={analysis.capture.centerFrequencyHz === null ? "baseband frequency offset (Hz) · relative dB" : "absolute RF frequency (Hz) · relative dB"} values={analysis.spectrumDb} xValues={analysis.spectrumFrequenciesHz ?? analysis.spectrumOffsetsHz} /><Waterfall analysis={analysis} /></section>
       <section className="lab-bottom-grid"><article className="lab-card measurement-panel"><p className="eyebrow">COMPUTED MEASUREMENT</p><h2>Selected window</h2><div className="measurement-grid"><Stat label="Peak offset" value={`${analysis.peakOffsetHz.toFixed(2)} Hz`} /><Stat label="Relative level" value={`${analysis.peakLevelDb.toFixed(1)} dB`} /><Stat label="Bin resolution" value={`${analysis.binResolutionHz.toFixed(2)} Hz`} /><Stat label="FFT window" value={`${analysis.selectedDurationSeconds.toFixed(4)} s`} /></div><p className="lab-footnote">FFT {analysis.fftSize} gives {analysis.binResolutionHz.toFixed(2)} Hz bins. <strong>Hann</strong> reduces leakage with a wider main lobe; <strong>Rectangular</strong> preserves a narrow bin response but leaks more when tones do not land exactly on a bin. Hop {analysis.hopSize} samples controls temporal sampling of waterfall frames.</p><div className="sample-quality"><span>Sample validation</span><strong>{analysis.invalidSampleCount} invalid · {analysis.saturatedSampleCount} saturated complex samples</strong></div>{analysis.saturatedSampleCount > 0 && <p className="lab-footnote" role="status"><strong>Data-quality warning:</strong> at least one I or Q byte reached the unsigned cu8 endpoint (0 or 255). Saturation can distort amplitude and spectrum interpretation; this count is not calibrated RF power.</p>}</article><article className="lab-card notes-panel"><p className="eyebrow">USER INTERPRETATION</p><h2>Bookmark and notes</h2><label>Title<input value={title} onChange={(event) => setTitle(event.target.value)} /></label><label>Field note<textarea rows={4} value={notes} onChange={(event) => setNotes(event.target.value)} /></label><button className="secondary-button" onClick={() => void onSave(analysis.capture, title, notes).then(() => setSaveFeedback("Saved to the Laboratory catalog; I/Q bytes unchanged.")).catch((reason) => setSaveFeedback(`Could not save note: ${laboratoryErrorMessage(reason)}`))}>Save local note</button>{saveFeedback && <p className="save-feedback" role="status">{saveFeedback}</p>}</article></section>
      <section className="lab-card correction-panel"><p className="eyebrow">AUDITED PARAMETER CORRECTION</p><h2>Correct declared capture parameters</h2><p>This changes only catalog interpretation fields and appends an audit record. It never rewrites I/Q bytes, digest, notes, or Journal/Collection history.</p><div className="raw-import-fields"><label>Sample rate (Hz)<input type="number" min="1" value={correctionRate} onChange={(event) => setCorrectionRate(event.target.value)} /></label><label>Center frequency (Hz)<input type="number" value={correctionCenter} onChange={(event) => setCorrectionCenter(event.target.value)} placeholder="unknown" /></label><label>Reason<input value={correctionReason} onChange={(event) => setCorrectionReason(event.target.value)} placeholder="why this declaration is corrected" /></label></div><button className="secondary-button" disabled={!correctionReason.trim() || !(Number(correctionRate) > 0)} onClick={() => void onCorrect(analysis.capture, Number(correctionRate), correctionCenter.trim() ? Number(correctionCenter) : null, correctionReason).then((corrected) => { setSaveFeedback("Parameter correction audited in the Laboratory catalog; I/Q bytes unchanged."); onAnalyze(corrected, fft, windowName, start); }).catch((reason) => setSaveFeedback(`Could not correct parameters: ${laboratoryErrorMessage(reason)}`))}>Record correction</button>{(analysis.capture.parameterCorrections ?? []).length > 0 && <p className="lab-footnote">{(analysis.capture.parameterCorrections ?? []).length} audited correction{(analysis.capture.parameterCorrections ?? []).length === 1 ? "" : "s"} recorded.</p>}</section>
      <section className="lab-card explainer"><p className="eyebrow">FIELD GUIDE</p><h2>What the plot means</h2><div className="explain-grid"><p><strong>I/Q</strong><br />Each complex sample stores in-phase and quadrature components, retaining amplitude and phase for offline analysis.</p><p><strong>FFT and bin resolution</strong><br />The FFT separates a window into frequencies. Resolution is sample rate ÷ FFT size: {analysis.binResolutionHz.toFixed(2)} Hz here.</p><p><strong>Waterfall and time</strong><br />Each row is a successive FFT frame from the recording. Its time comes from the sample rate and hop, not an assumed live dwell.</p></div></section>
    </>}
  </div>;
}

function Plot({ title, subtitle, values, xValues }: { title: string; subtitle: string; values: number[]; xValues: number[] }) {
  const width = 900, height = 240, min = -120, max = Math.max(-20, ...values); const points = values.map((value, index) => `${(index / Math.max(1, values.length - 1)) * width},${height - ((value - min) / (max - min)) * height}`).join(" ");
  return <article className="lab-card plot-card"><div className="plot-heading"><div><p className="eyebrow">MEASURED SPECTRUM</p><h2>{title}</h2><p>{subtitle}</p></div><span>{xValues[0].toFixed(0)} … {xValues.at(-1)?.toFixed(0)} Hz</span></div><svg viewBox={`0 0 ${width} ${height}`} role="img" aria-label={`${title} computed from imported samples`} preserveAspectRatio="none"><polyline points={points} fill="none" stroke="#c2f06b" strokeWidth="2" /></svg><div className="axis-label"><span>{xValues[0].toFixed(0)} Hz</span><span>frequency bins</span><span>{xValues.at(-1)?.toFixed(0)} Hz</span></div></article>;
}
function Waterfall({ analysis }: { analysis: LabAnalysis }) {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const rows = analysis.waterfall;
  const columns = rows[0]?.length ?? 0;
  const min = -120;
  const max = Math.max(-20, ...rows.flat());
  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas || !columns || !rows.length) return;
    if (typeof navigator !== "undefined" && navigator.userAgent.includes("jsdom")) return;
    canvas.width = columns;
    canvas.height = rows.length;
    const context = canvas.getContext("2d");
    if (!context) return;
    const image = context.createImageData(columns, rows.length);
    rows.forEach((row, y) => row.forEach((value, x) => {
      const intensity = Math.max(0, Math.min(1, (value - min) / (max - min)));
      const offset = (y * columns + x) * 4;
      image.data[offset] = Math.round(24 + intensity * 170);
      image.data[offset + 1] = Math.round(45 + intensity * 210);
      image.data[offset + 2] = Math.round(45 + intensity * 80);
      image.data[offset + 3] = 255;
    }));
    context.putImageData(image, 0, 0);
  }, [columns, max, rows, min]);
  const frequencies = analysis.spectrumFrequenciesHz ?? analysis.spectrumOffsetsHz;
  const times = analysis.waterfallTimesSeconds;
  const startSeconds = analysis.waterfallStartSeconds ?? times[0] ?? 0;
  const endSeconds = analysis.waterfallEndSeconds ?? ((times.at(-1) ?? 0) + analysis.selectedDurationSeconds);
  return <article className="lab-card plot-card"><div className="plot-heading"><div><p className="eyebrow">MEASURED WATERFALL</p><h2>Frequency / time</h2><p>Horizontal axis: frequency bins. Vertical axis: successive STFT frames. No averaging; each source bin is encoded in the canvas.</p></div><span>{rows.length} STFT frames · {analysis.selectedDurationSeconds.toFixed(4)} s FFT window</span></div><div className="waterfall-shell"><div className="waterfall-y-axis"><span>{startSeconds.toFixed(3)} s</span><b>time</b><span>{endSeconds.toFixed(3)} s</span></div><canvas ref={canvasRef} className="waterfall-canvas" role="img" aria-label="Waterfall computed from imported samples" /></div><div className="axis-label"><span>{frequencies[0]?.toFixed(0)} Hz</span><span>frequency ({analysis.capture.centerFrequencyHz === null ? "baseband offset" : "absolute RF"})</span><span>{frequencies.at(-1)?.toFixed(0)} Hz</span></div><p className="lab-footnote">Displayed waterfall window: {startSeconds.toFixed(4)}–{endSeconds.toFixed(4)} s. The complete recording is {analysis.capture.durationSeconds.toFixed(4)} s; the waterfall shows successive FFT frames only for the selected region.</p></article>;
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
    weatherFrequency,
    onWeatherFrequency,
   surveyState,
   surveyRange,
   surveyWindows,
   surveyCandidates,
   selectedSurveyCandidate,
   surveyProgress,
    surveyDiagnostics,
    surveyProfile,
    onSurveyProfile,
   onSurveyRange,
   onSelectSurveyCandidate,
  onModeChange,
  onProfileChange,
  onStartLive,
  onStopLive,
  captureState,
  captureFrequency,
  captureTargetFrequency,
  captureHandoffOffset,
  captureTargetCandidateId,
  captureDuration,
  captureGain,
  captureEvents,
  captureBytes,
  captureResult,
  onCaptureFrequency,
  onCaptureDuration,
  onCaptureGain,
  onCaptureStart,
  onCaptureStop,
  onCaptureLaboratory,
  onCaptureJournal,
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
    expeditionMode: "wireless" | "weather" | "iq" | "survey";
  weatherPlan: WeatherRadioPlan | null;
  weatherBackendVersion: string | null;
  weatherAudioStatus: string | null;
  weatherFrequency: number;
  onWeatherFrequency: (frequency: number) => void;
    onModeChange: (mode: "wireless" | "weather" | "iq" | "survey") => void;
  onProfileChange: (profile: ExplorationProfileRequest) => void;
  onStartLive: () => void;
  onStopLive: () => void;
  captureState: CaptureState;
  captureFrequency: string;
  captureTargetFrequency: number | null;
  captureHandoffOffset: number | null;
  captureTargetCandidateId: string | null;
  captureDuration: 1 | 5 | 10;
  captureGain: CaptureGain;
  captureEvents: string[];
  captureBytes: { actual: number; expected: number };
  captureResult: Extract<CaptureEvent, { event: "ended" }>['data'] | null;
  onCaptureFrequency: (value: string) => void;
  onCaptureDuration: (value: 1 | 5 | 10) => void;
  onCaptureGain: (value: CaptureGain) => void;
  onCaptureStart: () => void;
  onCaptureStop: () => void;
  onCaptureLaboratory: (captureId: string) => void;
   onCaptureJournal: () => void;
   surveyState: "idle" | "preparing" | "measuring" | "completed" | "empty" | "stopped" | "failed";
    surveyRange: { start: string; end: string; dwell: string; passes: string };
   surveyWindows: SurveyWindow[];
   surveyCandidates: SurveyCandidate[];
   selectedSurveyCandidate: SurveyCandidate | null;
   surveyProgress: { completed: number; total: number };
    surveyDiagnostics: string[];
    surveyProfile: SurveyProfile;
    onSurveyProfile: (profile: SurveyProfile) => void;
    onSurveyRange: (value: { start: string; end: string; dwell: string; passes: string }) => void;
    onSelectSurveyCandidate: (candidate: SurveyCandidate) => void;
 }) {
  const acquisitionActive = surveyState === "preparing" || surveyState === "measuring"
    || captureState === "preparing" || captureState === "recording" || captureState === "stopping"
    || liveState === "preparing" || liveState === "starting_decoder" || liveState === "process_running" || liveState === "stopping";
  const setCaptureGain = onCaptureGain;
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
             {expeditionMode === "iq"
               ? "Scan local RTL-SDR descriptors, select a receiver, and record a bounded raw cu8 window. Synthetic replay remains separate."
                : expeditionMode === "survey"
                  ? "Scan a bounded range in sequential I/Q windows, review measured activity, and choose a deliberate next investigation. Untuned gaps remain unknown."
                   : "Scan local RTL-SDR descriptors and reported tuner controls. Then choose a validated decoder or listening workflow. Synthetic replay remains separate."}
          </p>
        </div>
      </div>

        <div className="discovery-workspace-shell">
        <label className="global-exploration-mode live-field"><span>Exploration mode</span><select aria-label="Exploration mode" value={expeditionMode} onChange={(event) => onModeChange(event.target.value as "wireless" | "weather" | "iq" | "survey")} disabled={acquisitionActive}><option value="survey">Explore Discovery</option><option value="wireless">Decode Wireless Devices · rtl_433 JSON</option><option value="weather">Weather Radio · live NFM audio</option><option value="iq">I/Q Capture · raw cu8 evidence</option></select><small className="field-help">Choose the workflow; no acquisition starts from navigation.</small></label>
       {expeditionMode === "survey" && <section className="live-panel survey-guide" aria-label="Guided survey profile"><div className="section-heading"><div><p className="eyebrow">GUIDED START</p><h2>Choose a band to survey</h2></div><span className="muted-text">bounded sequential windows</span></div><label className="live-field"><span>Survey profile</span><select value={surveyProfile} onChange={(event) => onSurveyProfile(event.target.value as SurveyProfile)}><option value="fm_broadcast">FM Broadcast</option><option value="noaa_weather">NOAA Weather Radio</option><option value="manual">Manual Frequency Range</option></select><small className="field-help">{SURVEY_PROFILES[surveyProfile].note}</small></label><div className="survey-guide-facts"><div><span>Planned coverage</span><strong>{Number(surveyRange.start).toLocaleString()}–{Number(surveyRange.end).toLocaleString()} Hz</strong></div><div><span>Estimated sampling time</span><strong>{Math.max(1, Math.ceil((Number(surveyRange.end) - Number(surveyRange.start)) / 819_200) * Number(surveyRange.dwell || 1) * Number(surveyRange.passes || 1))} s</strong></div></div></section>}
       <div className="explore-workspace">
       <ReceiversPanel
        status={receiverStatus}
        scan={receiverScan}
        error={receiverError}
        selectedKey={selectedReceiverKey}
        onRefresh={onRefreshReceivers}
         onSelect={onSelectReceiver}
       />

           {expeditionMode === "survey" ? <SurveyPanel state={surveyState} range={surveyRange} windows={surveyWindows} candidates={surveyCandidates} selected={selectedSurveyCandidate} progress={surveyProgress} diagnostics={surveyDiagnostics} receiver={selectedReceiver} onRange={onSurveyRange} onSelect={onSelectSurveyCandidate} onModeChange={onModeChange} onStart={onStartLive} onStop={onStopLive} /> : expeditionMode === "iq" ? <div className="iq-mode-workspace"><label className="live-field"><span>Exploration mode</span><select value={expeditionMode} onChange={(event) => onModeChange(event.target.value as "wireless" | "weather" | "iq" | "survey")} disabled={captureState === "preparing" || captureState === "recording" || captureState === "stopping"}><option value="wireless">Decode Wireless Devices · rtl_433 JSON</option><option value="weather">Weather Radio · live NFM audio</option><option value="iq">I/Q Capture · raw cu8 evidence</option><option value="survey">Explore Discovery · measured activity</option></select><small className="field-help">These modes use different backends and evidence contracts.</small></label>{captureState === "stopped" && <div className="live-empty" role="status"><strong>MANUALLY STOPPED / CANCELED</strong><span>Capture ended before the requested duration. {captureBytes.actual.toLocaleString()} of {captureBytes.expected.toLocaleString()} bytes were received. No verified Laboratory capture was created.</span></div>}<IqCapturePanel state={captureState} frequency={captureFrequency} targetFrequency={captureTargetFrequency} targetCandidateId={captureTargetCandidateId} handoffOffset={captureHandoffOffset} duration={captureDuration} captureGain={captureGain} events={captureEvents} bytes={captureBytes} result={captureResult} receiver={selectedReceiver} onFrequency={onCaptureFrequency} onDuration={onCaptureDuration} onCaptureGain={setCaptureGain} onStart={onCaptureStart} onStop={onCaptureStop} onLaboratory={onCaptureLaboratory} onJournal={onCaptureJournal} /></div> : <LivePanel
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
           weatherFrequency={weatherFrequency}
           onWeatherFrequency={onWeatherFrequency}
          onModeChange={onModeChange}
          onProfileChange={onProfileChange}
         onStart={onStartLive}
        onStop={onStopLive}
       />}
       </div>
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
            <h2>{expeditionMode === "weather" ? "Live Weather Radio session" : expeditionMode === "iq" ? "Native I/Q evidence" : "Live decoder evidence"}</h2>
            <p>
              {expeditionMode === "weather"
                ? "The supervised rtl_fm and PipeWire session appears above. Audible reception still requires user confirmation."
                : expeditionMode === "iq"
                  ? "The bounded raw cu8 acquisition panel appears beside the receiver selection. Verified captures can be analyzed in the Laboratory."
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

function IqCapturePanel({ state, frequency, targetFrequency, targetCandidateId, handoffOffset, duration, captureGain, events, bytes, result, receiver, onFrequency, onDuration, onCaptureGain, onStart, onStop, onLaboratory, onJournal }: { state: CaptureState; frequency: string; targetFrequency: number | null; targetCandidateId: string | null; handoffOffset: number | null; duration: 1 | 5 | 10; captureGain: CaptureGain; events: string[]; bytes: { actual: number; expected: number }; result: Extract<CaptureEvent, { event: "ended" }>["data"] | null; receiver: ReceiverDescriptor | null; onFrequency: (value: string) => void; onDuration: (value: 1 | 5 | 10) => void; onCaptureGain: (value: CaptureGain) => void; onStart: () => void; onStop: () => void; onLaboratory: (captureId: string) => void; onJournal: () => void }) {
  const active = state === "preparing" || state === "recording" || state === "stopping";
  const expected = 2 * IQ_SAMPLE_RATE_HZ * duration;
  const actualOffset = targetFrequency !== null && Number.isFinite(Number(frequency)) ? targetFrequency - Number(frequency) : handoffOffset;
  return <section className="live-panel iq-capture-panel" aria-labelledby="iq-capture-title">
    <div className="live-heading"><div><p className="eyebrow">P1B / NATIVE RAW EVIDENCE</p><h2 id="iq-capture-title">I/Q Capture</h2><p>Record interleaved unsigned 8-bit complex samples (`cu8`) from the selected RTL-SDR. This is raw evidence, not a decoder or identification.</p></div><span className={`live-state live-state-${state}`}>{state.replaceAll("_", " ")}</span></div>
    <div className="notice"><div className="notice-icon">i</div><div><strong>General-purpose raw recording</strong><p>Center frequency determines the receiver tuning center. The approximate sampled bandwidth is set by the verified sample rate; it does not identify activity within that bandwidth.</p></div></div>
     {targetFrequency !== null && <div className="handoff-summary"><strong>Candidate handoff {targetCandidateId ? `· ${targetCandidateId}` : ""}</strong><span>Frequency of interest: {targetFrequency.toLocaleString()} Hz</span><span>Receiver center: {Number(frequency).toLocaleString()} Hz{actualOffset ? ` · target offset ${actualOffset > 0 ? "+" : ""}${actualOffset.toLocaleString()} Hz` : " · target and center coincide"}</span><small>The center remains editable. The candidate frequency is preserved as measured evidence and is not silently treated as the tuned center.</small></div>}
     <div className="live-controls">
       <label className="live-field"><span>Example target</span><select value={GUIDED_CAPTURE_TARGETS.find((item) => item.frequencyHz !== null && item.frequencyHz === Number(frequency))?.id ?? "custom"} onChange={(event) => { const target = GUIDED_CAPTURE_TARGETS.find((item) => item.id === event.target.value); if (target?.frequencyHz) onFrequency(String(target.frequencyHz)); }} disabled={active}><option value="custom">Custom frequency</option>{GUIDED_CAPTURE_TARGETS.filter((item) => item.frequencyHz !== null).map((item) => <option key={item.id} value={item.id}>{item.label}</option>)}</select><small>Examples are starting points only; RF Pokédex does not claim local activity.</small></label>
      <label className="live-field"><span>Center frequency (Hz)</span><input type="number" min="1" max="6000000000" value={frequency} onChange={(event) => onFrequency(event.target.value)} disabled={active} placeholder="Enter frequency in Hz" /></label>
       <label className="live-field"><span>Duration</span><select value={duration} onChange={(event) => onDuration(Number(event.target.value) as 1 | 5 | 10)} disabled={active}><option value="1">1 second</option><option value="5">5 seconds</option><option value="10">10 seconds</option></select></label>
       <label className="live-field"><span>Tuner gain</span><select value={captureGain.mode} onChange={(event) => onCaptureGain(event.target.value === "automatic" ? { mode: "automatic" } : { mode: "manual", gainDb: receiver?.gainCapabilities?.supportedGainsDb?.[0] ?? 0 })} disabled={active}><option value="automatic">Automatic · rtl_sdr -g 0</option><option value="manual" disabled={!receiver?.gainCapabilities?.supportedGainsDb?.length}>Manual · reported values</option></select>{captureGain.mode === "manual" && receiver?.gainCapabilities?.supportedGainsDb && <select aria-label="Manual gain value" value={captureGain.gainDb} onChange={(event) => onCaptureGain({ mode: "manual", gainDb: Number(event.target.value) })} disabled={active}>{receiver.gainCapabilities.supportedGainsDb.map((gain) => <option key={gain} value={gain}>{gain.toFixed(1)} dB</option>)}</select>}<small>{receiver?.gainCapabilities?.supportedGainsDb?.length ? `${receiver.gainCapabilities.tuner ?? "Unknown tuner"} reported ${receiver.gainCapabilities.supportedGainsDb.length} supported values.` : "Manual gain is unavailable until this receiver reports supported tuner gains."}</small></label>
      <div className="live-fact"><span>Sample rate</span><strong>{IQ_SAMPLE_RATE_HZ.toLocaleString()} samples/s</strong></div>
      <div className="live-fact"><span>Approximate sampled bandwidth</span><strong>{(IQ_SAMPLE_RATE_HZ / 1_000_000).toFixed(3)} MHz</strong></div>
      <div className="live-fact"><span>Estimated output</span><strong>{expected.toLocaleString()} bytes · cu8</strong></div>
      {active ? <button className="stop-button" onClick={onStop}>Stop capture</button> : <button className="primary-button" onClick={onStart} disabled={!receiver}>Start I/Q capture <span>→</span></button>}
    </div>
    <p className="live-guidance">The recording stores the selected center frequency, sample rate, duration, receiver identity and verified byte/hash evidence. A successful start is not a signal identification.</p>
    {bytes.expected > 0 && <p className="live-guidance">Progress: {bytes.actual.toLocaleString()} / {bytes.expected.toLocaleString()} bytes ({Math.min(100, Math.round(bytes.actual / bytes.expected * 100))}%).</p>}
       {result?.capture && result.outcome === "ended" && <div className="live-empty"><strong>Capture complete and integrity-checked.</strong><span>{result.capture.sampleCount.toLocaleString()} samples · {result.capture.dataBytes.toLocaleString()} bytes · {result.capture.sampleRateHz.toLocaleString()} Hz · center {result.capture.centerFrequencyHz?.toLocaleString() ?? "unknown"} Hz · SHA-256 {result.capture.dataSha256.slice(0, 16)}…</span><span>Gain: {captureGain.mode === "manual" ? `manual ${captureGain.gainDb} dB requested` : "automatic (-g 0) requested"}. Applied tuner state was not independently verified.</span>{result.quality && <CaptureQualitySummary quality={result.quality} />}<div className="lab-actions"><button className="secondary-button" onClick={onJournal}>View in Journal</button><button className="primary-button" onClick={() => onLaboratory(result.capture!.captureId)}>Analyze in Laboratory · inspect spectrum and features</button></div></div>}
    {events.length > 0 && <details className="live-diagnostics" open><summary>Capture diagnostics</summary>{events.map((item, index) => <code key={`${item}-${index}`}>{item}</code>)}</details>}
  </section>;
}

function CaptureQualitySummary({ quality }: { quality: CaptureQuality }) {
  return <div className="quality-summary" role="status"><strong>{quality.saturationFraction > 0 ? "Sample-quality warning" : "Sample-quality check"}</strong><span>{quality.saturatedComplexCount.toLocaleString()} of {quality.complexSampleCount.toLocaleString()} complex samples contain an I or Q endpoint ({(quality.saturationFraction * 100).toFixed(2)}%). I endpoints: {quality.endpointICount.toLocaleString()} · Q endpoints: {quality.endpointQCount.toLocaleString()}.</span><span>Unsigned cu8 midpoint is 127.5. Measured DC offset: {quality.dcOffsetMagnitude.toFixed(2)} sample units · RMS magnitude: {quality.rmsMagnitude.toFixed(2)}.</span><small>This is a byte-level clipping symptom, not calibrated RF power. It does not prove gain, hardware failure, transmitter activity, modulation, or signal identity.</small></div>;
}

function LegacyIqCapturePanel({ state, frequency, duration, events, bytes, result, receiver, onFrequency, onDuration, onStart, onStop, onLaboratory, onJournal }: { state: CaptureState; frequency: string; duration: 1 | 5 | 10; events: string[]; bytes: { actual: number; expected: number }; result: Extract<CaptureEvent, { event: "ended" }>["data"] | null; receiver: ReceiverDescriptor | null; onFrequency: (value: string) => void; onDuration: (value: 1 | 5 | 10) => void; onStart: () => void; onStop: () => void; onLaboratory: (captureId: string) => void; onJournal: () => void }) {
  const active = state === "preparing" || state === "recording" || state === "stopping";
  const expected = 2 * IQ_SAMPLE_RATE_HZ * duration;
  return <section className="live-panel iq-capture-panel" aria-labelledby="iq-capture-title"><div className="live-heading"><div><p className="eyebrow">P1B / NATIVE RAW EVIDENCE</p><h2 id="iq-capture-title">I/Q Capture</h2><p>Record interleaved unsigned 8-bit complex samples (`cu8`) directly from the selected RTL-SDR. This is raw evidence, not a decoder or identification.</p></div><span className={`live-state live-state-${state}`}>{state.replaceAll("_", " ")}</span></div><div className="notice"><div className="notice-icon">i</div><div><strong>Center frequency is not the same as a channel frequency.</strong><p>The NOAA preset tunes the receiver at 162.350 MHz so a 162.450 MHz channel would appear as a +100 kHz offset within the sampled bandwidth. The app records what was sampled and does not claim a station was present.</p></div></div><div className="live-controls"><label className="live-field"><span>Center frequency (Hz)</span><input type="number" min="1" value={frequency} onChange={(event) => onFrequency(event.target.value)} disabled={active} /></label><button className="secondary-button" onClick={() => onFrequency(String(NOAA_TUNING_FREQUENCY_HZ))} disabled={active}>NOAA preset · tune 162.350 MHz</button><div className="live-fact"><span>Expected channel reference</span><strong>162.450 MHz · +100 kHz offset</strong></div><label className="live-field"><span>Duration</span><select value={duration} onChange={(event) => onDuration(Number(event.target.value) as 1 | 5 | 10)} disabled={active}><option value="1">1 second</option><option value="5">5 seconds</option><option value="10">10 seconds</option></select></label><div className="live-fact"><span>Format / sample rate</span><strong>cu8 · 1.024 MS/s</strong></div><div className="live-fact"><span>Estimated size</span><strong>{expected.toLocaleString()} bytes</strong></div>{active ? <button className="stop-button" onClick={onStop}>Stop capture</button> : <button className="primary-button" onClick={onStart} disabled={!receiver}>{receiver ? "Start I/Q capture" : "Select a receiver first"}<span>→</span></button>}</div><p className="live-guidance">I/Q preserves paired amplitude/phase samples for later Laboratory FFT analysis. Sample rate sets the observable bandwidth and directly determines file size. One receiver cannot be shared with audio or decoder modes at the same time.</p>{bytes.expected > 0 && <p className="live-guidance">Progress: {bytes.actual.toLocaleString()} / {bytes.expected.toLocaleString()} bytes ({Math.min(100, Math.round(bytes.actual / bytes.expected * 100))}%).</p>}{result?.capture && result.outcome === "ended" && <div className="live-empty"><strong>Capture complete and integrity-checked.</strong><span>{result.capture.sampleCount.toLocaleString()} samples · {result.capture.dataBytes.toLocaleString()} bytes · {result.capture.sampleRateHz.toLocaleString()} Hz · center {result.capture.centerFrequencyHz?.toLocaleString()} Hz · SHA-256 {result.capture.dataSha256.slice(0, 16)}…</span><div className="lab-actions"><button className="secondary-button" onClick={onJournal}>View in Journal</button><button className="primary-button" onClick={() => onLaboratory(result.capture!.captureId)}>Analyze in Laboratory</button></div></div>}{events.length > 0 && <details className="live-diagnostics" open><summary>Capture diagnostics</summary>{events.map((item, index) => <code key={`${item}-${index}`}>{item}</code>)}</details>}</section>;
}

function SurveyPanel({ state, range, windows, candidates, selected, progress, diagnostics, receiver, onRange, onSelect, onModeChange, onStart, onStop }: { state: "idle" | "preparing" | "measuring" | "completed" | "empty" | "stopped" | "failed"; range: { start: string; end: string; dwell: string; passes: string }; windows: SurveyWindow[]; candidates: SurveyCandidate[]; selected: SurveyCandidate | null; progress: { completed: number; total: number }; diagnostics: string[]; receiver: ReceiverDescriptor | null; onRange: (value: { start: string; end: string; dwell: string; passes: string }) => void; onSelect: (candidate: SurveyCandidate) => void; onModeChange: (mode: "wireless" | "weather" | "iq" | "survey") => void; onStart: () => void; onStop: () => void }) {
  const active = state === "preparing" || state === "measuring";
  const update = (key: "start" | "end" | "dwell" | "passes", value: string) => onRange({ ...range, [key]: value });
  const passCount = Math.max(1, Number(range.passes) || 1);
  const inRangeCandidates = candidates.filter((candidate) => candidate.withinRequestedRange);
  const outOfRangeCount = candidates.length - inRangeCandidates.length;
  const plannedWindows = Math.max(1, Math.ceil((Number(range.end) - Number(range.start)) / 819_200));
  const estimatedSeconds = plannedWindows * Math.max(1, Number(range.dwell) || 1) * passCount;
  return <section className="live-panel discovery-panel" aria-labelledby="survey-title">
    <div className="live-heading"><div><p className="eyebrow">P2 / MEASURED DISCOVERY</p><h2 id="survey-title">Explore Discovery</h2><p>Repeated sequential visits use genuine I/Q windows to group overlapping measured regions while preserving every original FFT measurement.</p></div><span className={`live-state live-state-${state}`}>{state.replaceAll("_", " ")}</span></div>
    <div className="live-controls"><label className="live-field"><span>Exploration mode</span><select value="survey" onChange={(event) => onModeChange(event.target.value as "wireless" | "weather" | "iq" | "survey")} disabled={active}><option value="survey">Manual bounded survey</option><option value="wireless">Wireless Sensors · rtl_433 JSON</option><option value="weather">Weather Radio · live NFM audio</option><option value="iq">I/Q Capture · raw cu8 evidence</option></select></label><label className="live-field"><span>Start frequency (Hz)</span><input type="number" min="1" value={range.start} onChange={(event) => update("start", event.target.value)} disabled={active} /></label><label className="live-field"><span>End frequency (Hz)</span><input type="number" min="1" value={range.end} onChange={(event) => update("end", event.target.value)} disabled={active} /></label><label className="live-field"><span>Dwell per window</span><select value={range.dwell} onChange={(event) => update("dwell", event.target.value)} disabled={active}><option value="1">1 second</option><option value="2">2 seconds</option><option value="4">4 seconds</option></select></label><label className="live-field"><span>Survey passes</span><select value={range.passes} onChange={(event) => update("passes", event.target.value)} disabled={active}><option value="1">1 pass</option><option value="2">2 passes</option><option value="3">3 passes</option><option value="4">4 passes</option></select></label>{active ? <button className="stop-button" onClick={onStop}>Stop survey</button> : <button className="primary-button" onClick={onStart} disabled={!receiver}>Start measured survey <span>→</span></button>}</div>
    <div className="survey-guide-facts"><div><span>Planned sampling time</span><strong>{estimatedSeconds} s</strong><small>Estimate only; measured runtime includes retune and process overhead.</small></div><div><span>Visit progress</span><strong>{progress.completed} / {progress.total || plannedWindows * passCount}</strong></div><div><span>Observed windows</span><strong>{windows.filter((window) => window.status === "activity_detected").length} with activity · {windows.filter((window) => window.status === "observed_no_activity").length} without candidate</strong><small>{Math.max(0, (progress.total || plannedWindows * passCount) - windows.length)} never sampled successfully</small></div></div>
    <div className="notice"><div className="notice-icon">i</div><div><strong>Relative detector, not an identification.</strong><p>Only overlapping frequency intervals are grouped. Unvisited windows, retune gaps, short dwell and receiver filter edges can hide activity. Relative levels are not calibrated power and do not identify a station, device, modulation, or protocol.</p></div></div>
    {inRangeCandidates.length === 0 && (state === "empty" || state === "completed" || state === "stopped") && <div className="live-empty" role="status"><strong>{state === "stopped" ? "PARTIAL SURVEY" : "NO IN-RANGE GROUPED ACTIVITY"}</strong><span>Successful visits without a detected region remain evidence. This result does not prove that transmissions were absent outside the observed windows.</span></div>}
    {outOfRangeCount > 0 && <div className="notice"><div className="notice-icon">!</div><div><strong>{outOfRangeCount} measured region{outOfRangeCount === 1 ? "" : "s"} outside the requested range</strong><p>The receiver sampled wider bandwidth around the tuning center. These regions remain in Journal evidence but are excluded from the primary in-range candidate list.</p></div></div>}
    {windows.length > 0 && <details className="survey-windows"><summary><strong>Actual sampled bandwidth</strong><span>{windows.length} visit{windows.length === 1 ? "" : "s"} · requested {Number(range.start).toLocaleString()}–{Number(range.end).toLocaleString()} Hz</span></summary>{windows.map((window) => <div key={`${window.passIndex}-${window.windowIndex}`}><span>Pass {window.passIndex + 1} · window {window.windowIndex + 1}</span><strong>{window.coverageStartHz.toLocaleString()}–{window.coverageEndHz.toLocaleString()} Hz</strong><span>{window.status} · {window.sampleCount.toLocaleString()} samples</span></div>)}</details>}
    <div className="candidate-list" aria-label="Grouped measured candidate regions">{inRangeCandidates.map((candidate) => <button key={candidate.candidateId} className={`candidate-card ${selected?.candidateId === candidate.candidateId ? "selected" : ""}`} onClick={() => onSelect(candidate)}><span className="candidate-card-title">Measured region · {candidate.candidateId}</span><strong>{(candidate.centerFrequencyHz / 1_000_000).toFixed(6)} MHz</strong><span>{(candidate.regionStartHz / 1_000_000).toFixed(6)}–{(candidate.regionEndHz / 1_000_000).toFixed(6)} MHz · {candidate.prominenceDb.toFixed(1)} dB prominence</span><span>{candidate.observedPasses.length} of {passCount} passes · {candidate.measurements.length} underlying measurements</span><small>{candidate.explanation}</small><em>Capture I/Q →</em></button>)}</div>
    {selected && <div className="handoff-summary"><strong>Selected grouped region · {selected.candidateId}</strong><span>Representative frequency: {selected.centerFrequencyHz.toLocaleString()} Hz</span><span>Measured range: {selected.regionStartHz.toLocaleString()}–{selected.regionEndHz.toLocaleString()} Hz</span><small>Capture I/Q preserves this region as the measured target; it does not turn the group into an identification.</small><details><summary>Inspect original measurements ({selected.measurements.length})</summary>{selected.measurements.map((measurement) => <span key={measurement.measurementId}>{measurement.measurementId} · pass {measurement.passIndex + 1} · {measurement.centerFrequencyHz.toLocaleString()} Hz · {measurement.prominenceDb.toFixed(1)} dB</span>)}</details></div>}
    {diagnostics.length > 0 && <details className="diagnostic-details"><summary>Coverage and process notes</summary><ul>{diagnostics.map((diagnostic, index) => <li key={`${index}-${diagnostic}`}>{diagnostic}</li>)}</ul></details>}
  </section>;
}

function LegacySurveyPanel({ state, range, windows, candidates, selected, progress, diagnostics, receiver, onRange, onSelect, onModeChange, onStart, onStop }: { state: "idle" | "preparing" | "measuring" | "completed" | "empty" | "stopped" | "failed"; range: { start: string; end: string; dwell: string }; windows: SurveyWindow[]; candidates: SurveyCandidate[]; selected: SurveyCandidate | null; progress: { completed: number; total: number }; diagnostics: string[]; receiver: ReceiverDescriptor | null; onRange: (value: { start: string; end: string; dwell: string }) => void; onSelect: (candidate: SurveyCandidate) => void; onModeChange: (mode: "wireless" | "weather" | "iq" | "survey") => void; onStart: () => void; onStop: () => void }) {
  const active = state === "preparing" || state === "measuring";
  const update = (key: "start" | "end" | "dwell", value: string) => onRange({ ...range, [key]: value });
  return <section className="live-panel discovery-panel" aria-labelledby="survey-title"><div className="live-heading"><div><p className="eyebrow">P2 / MEASURED DISCOVERY</p><h2 id="survey-title">Explore Discovery</h2><p>Survey a small band with genuine I/Q windows, then choose a measured candidate for deliberate capture. Frequencies between windows are not continuously monitored.</p></div><span className={`live-state live-state-${state}`}>{state.replaceAll("_", " ")}</span></div><div className="live-controls"><label className="live-field"><span>Exploration mode</span><select value="survey" onChange={(event) => onModeChange(event.target.value as "wireless" | "weather" | "iq" | "survey")} disabled={active}><option value="survey">Manual bounded survey</option><option value="wireless">Wireless Sensors · rtl_433 JSON</option><option value="weather">Weather Radio · live NFM audio</option><option value="iq">I/Q Capture · raw cu8 evidence</option></select></label><label className="live-field"><span>Start frequency (Hz)</span><input type="number" min="1" value={range.start} onChange={(event) => update("start", event.target.value)} disabled={active} /></label><label className="live-field"><span>End frequency (Hz)</span><input type="number" min="1" value={range.end} onChange={(event) => update("end", event.target.value)} disabled={active} /></label><label className="live-field"><span>Dwell per window</span><select value={range.dwell} onChange={(event) => update("dwell", event.target.value)} disabled={active}><option value="1">1 second</option><option value="2">2 seconds</option><option value="4">4 seconds</option></select></label>{active ? <button className="stop-button" onClick={onStop}>Stop survey</button> : <button className="primary-button" onClick={onStart} disabled={!receiver}>Start measured survey <span>→</span></button>}</div><div className="notice"><div className="notice-icon">i</div><div><strong>Relative detector, not an identification.</strong><p>1024-point Hann FFTs compare local spectral energy with the median background. Levels are relative and uncalibrated. DC artifacts, filter edges, gain changes, short dwell, missed intermittent signals, noise and local interference can create gaps or false positives.</p></div></div>{active && <div className="survey-progress" role="status"><strong>Measured windows {progress.completed} / {progress.total || "…"}</strong><span>{windows.length ? `${windows.at(-1)?.sampleCount.toLocaleString()} complex samples in the latest window` : "Preparing the first receiver window"}</span></div>}{state === "empty" && <div className="live-empty" role="status"><strong>No measured activity above the detector threshold</strong><span>Completed windows produced no candidate region. This is useful empty evidence, not proof that the band is silent.</span></div>}{state === "stopped" && <div className="live-empty" role="status"><strong>Survey stopped with partial coverage</strong><span>{windows.length} window(s) were measured. Remaining frequencies were not observed.</span></div>}{state === "failed" && <div className="live-error" role="alert"><strong>Survey failed</strong><span>{diagnostics.at(-1) ?? "The receiver or process did not complete a measured window."}</span></div>}<div className="survey-results"><div><div className="section-heading"><div><p className="eyebrow">MEASURED CANDIDATES</p><h3>{candidates.length ? `${candidates.length} candidate region${candidates.length === 1 ? "" : "s"}` : "No candidates yet"}</h3></div><span className="muted-text">source: live I/Q survey</span></div>{candidates.length ? <div className="candidate-list">{candidates.map((candidate) => <button className={`candidate-card ${selected?.candidateId === candidate.candidateId ? "selected" : ""}`} key={candidate.candidateId} onClick={() => onSelect(candidate)}><strong>{(candidate.centerFrequencyHz / 1_000_000).toFixed(6)} MHz</strong><span>{candidate.regionStartHz.toLocaleString()}–{candidate.regionEndHz.toLocaleString()} Hz · +{candidate.prominenceDb.toFixed(1)} dB relative prominence</span><small>{candidate.explanation}</small></button>)}</div> : <p className="muted-text">Candidates appear only after genuine sample windows complete. No placeholder spectrum is shown.</p>}</div>{selected && <article className="candidate-detail"><p className="eyebrow">NEXT INVESTIGATION</p><h3>Candidate at {(selected.centerFrequencyHz / 1_000_000).toFixed(6)} MHz</h3><p>{selected.explanation}</p><p><strong>Measured:</strong> {selected.regionStartHz.toLocaleString()}–{selected.regionEndHz.toLocaleString()} Hz in window {selected.windowIndices.join(", ")} at {selected.binResolutionHz.toFixed(1)} Hz/bin.</p><p><strong>Not inferred:</strong> this is not a station, physical device, modulation, protocol, calibrated dBm or SNR measurement.</p><p><strong>Next:</strong> use the existing I/Q Capture mode and enter this candidate frequency deliberately.</p></article>}</div>{windows.length > 0 && <details className="survey-windows"><summary><strong>Actual coverage windows</strong><span>{windows.length} recorded · gaps are explicit</span></summary>{windows.map((window) => <div key={window.windowIndex}><span>Window {window.windowIndex + 1}</span><strong>{(window.centerFrequencyHz / 1_000_000).toFixed(6)} MHz</strong><span>{window.coverageStartHz.toLocaleString()}–{window.coverageEndHz.toLocaleString()} Hz · {window.sampleCount.toLocaleString()} samples · {window.status}</span></div>)}</details>}</section>;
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
  weatherFrequency,
  onWeatherFrequency,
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
   expeditionMode: "wireless" | "weather" | "iq" | "survey";
  weatherPlan: WeatherRadioPlan | null;
  weatherBackendVersion: string | null;
  weatherAudioStatus: string | null;
  weatherFrequency: number;
  onWeatherFrequency: (frequency: number) => void;
   onModeChange: (mode: "wireless" | "weather" | "iq" | "survey") => void;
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
           <h2 id="live-panel-title">{expeditionMode === "weather" ? "NOAA Weather Radio" : expeditionMode === "iq" ? "I/Q Capture setup" : "Live RTL-433 expedition"}</h2>
            <p>{expeditionMode === "weather" ? `${weatherChannelLabel(weatherFrequency)} NFM voice through the verified rtl_fm + PipeWire path. Process liveness does not confirm audible reception.` : expeditionMode === "iq" ? "Raw cu8 acquisition is shown beside the receiver selection. The decoder and audio modes remain separate." : "Temporary, real decoder output only. A quiet run is a valid result, not a failed decode."}</p>
        </div>
        <span className={`live-state live-state-${state}`}>{state.replaceAll("_", " ")}</span>
      </div>
      <div className="live-controls">
           <label className="live-field"><span>Exploration mode</span><select value={expeditionMode} onChange={(event) => onModeChange(event.target.value as "wireless" | "weather" | "iq" | "survey")} disabled={active}><option value="wireless">Wireless Sensors · rtl_433 JSON</option><option value="weather">Weather Radio · live NFM audio</option><option value="iq">I/Q Capture · raw cu8 evidence</option><option value="survey">Explore Discovery · measured activity</option></select><small className="field-help">These modes use different backends and evidence contracts.</small></label>
          {expeditionMode === "iq" ? <div className="live-fact"><span>Acquisition</span><strong>rtl_sdr · raw cu8</strong></div> : expeditionMode === "weather" ? <>
            <label className="live-field"><span>NOAA channel</span><select value={weatherFrequency} onChange={(event) => onWeatherFrequency(Number(event.target.value))} disabled={active}>{WEATHER_CHANNELS_HZ.map((frequency) => <option key={frequency} value={frequency}>{weatherChannelLabel(frequency)}</option>)}</select><small className="field-help">Standard channel selection only; this does not establish local station availability.</small></label>
           <div className="live-fact"><span>Mode</span><strong>NFM voice</strong></div>
           <div className="live-fact"><span>Audio path</span><strong>rtl_fm → pw-play</strong></div>
          </> : <>
         <label className="live-field"><span>Listening plan</span><select value={profile.profileId} onChange={(event) => onProfileChange({ ...profile, profileId: event.target.value as ExplorationProfileId })} disabled={active}><option value="wireless_433_fixed">433.92 MHz · fixed</option><option value="wireless_315_fixed">315 MHz · fixed</option><option value="wireless_315_433_hop">315 + 433.92 MHz · sequential hop</option></select><small className="field-help">Fixed listens on one configured frequency. Sequential hop visits one at a time.</small></label>
        <label className="live-field"><span>Duration (1–60 s)</span><input type="number" min="1" max="60" value={profile.durationSeconds ?? 60} onChange={(event) => onProfileChange({ ...profile, durationSeconds: Number(event.target.value) })} disabled={active} /></label>
         {profile.profileId === "wireless_315_433_hop" && <label className="live-field"><span>Dwell (1–600 s)</span><input type="number" min="1" max="600" value={profile.dwellSeconds ?? 10} onChange={(event) => onProfileChange({ ...profile, dwellSeconds: Number(event.target.value) })} disabled={active} /><small className="field-help">Listens to one frequency for approximately this long before moving. It cannot monitor both at once.</small></label>}
         <label className="live-field"><span>Sample rate</span><select value={profile.sampleRateHz ?? "default"} onChange={(event) => onProfileChange({ ...profile, sampleRateHz: event.target.value === "default" ? undefined : Number(event.target.value) })} disabled={active}><option value="default">250 kHz · standard</option><option value="250000">250 kHz · explicit</option><option value="1024000">1.024 MHz · wide</option></select><small className="field-help">I/Q samples per second; approximately sets RF bandwidth. 250 kS/s is standard. 1.024 MS/s is wider, not inherently better. <code>-s 250000</code> is passed explicitly.</small></label>
         </>}
         {expeditionMode === "weather" && <div className="live-fact"><span>Audio status</span><strong>{weatherAudioStatus ?? "Not started"}</strong></div>}
          {expeditionMode !== "iq" && <>
             <div className="live-fact"><span>Effective center</span><strong>{expeditionMode === "weather" ? weatherChannelLabel(weatherFrequency) : plan ? plan.frequenciesHz.map((frequency) => `${frequency / 1_000_000} MHz`).join(" → ") : "Validated at start"}</strong></div>
            <div className="live-fact"><span>Effective duration</span><strong>{plan ? `${plan.durationSeconds} seconds` : `${profile.durationSeconds ?? 60} seconds requested`}</strong></div>
            <div className="live-fact"><span>Effective sample rate</span><strong>{expeditionMode === "weather" ? "RF input not reported · 24 kHz audio" : plan ? (plan.sampleRateHz === null ? "Not reported" : `${plan.sampleRateHz / 1000} kHz · explicit`) : "Validated at start"}</strong></div>
            <div className="live-fact"><span>Decoded observations</span><strong>{observations.length}</strong></div>
            <div className="live-fact"><span>Startup elapsed</span><strong>{startupDuration.toFixed(1)} s</strong></div>
            <div className="live-fact"><span>Listening elapsed</span><strong>{duration.toFixed(1)} s</strong></div>
          </>}
          {expeditionMode === "iq" ? <span className="muted-text">Use the I/Q Capture panel beside the receiver selection.</span> : active ? <button className="stop-button" onClick={onStop}>Stop listening</button> : <button className="primary-button" onClick={onStart} disabled={!receiver}>{receiver ? "Start listening" : "Select a receiver first"}<span>→</span></button>}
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

function glanceValue(item: ResearchSummaryItem, field: string) {
  return (item.values ?? []).find((value) => value.field === field)?.value ?? null;
}

function glanceFrequency(item: ResearchSummaryItem) {
  const value = glanceValue(item, "frequencyHz");
  if (!value) return null;
  const frequency = Number(value);
  return Number.isFinite(frequency) ? `${(frequency / 1_000_000).toFixed(6)} MHz` : null;
}

function glanceInterpretation(item: ResearchSummaryItem) {
  switch (item.ruleId) {
    case "survey-repetition": return "The activity recurred during recorded survey visits. That does not show continuous transmission or one physical source.";
    case "energy-relative": return "Relative prominence helps compare detector results; it is not calibrated power or SNR.";
    case "capture-quality": return "Saved samples support Laboratory inspection, but capture metadata alone does not identify the signal.";
    case "tuner-artifacts": return "An overlapping retune could test whether the feature moves with the receiver window.";
    default: return item.statement;
  }
}

function glanceUnknown(item: ResearchSummaryItem) {
  if (item.reason === "unsupported_identity_inference") return "The station, device, modulation, location, and unique transmitter remain unknown.";
  if (item.reason === "unresolved" && item.itemId === "protocol-unknown") return "No linked decoder observation confirms a protocol. That does not show that no protocol exists.";
  return item.statement;
}

function InvestigationGlance({ summary, entries }: { summary: ResearchSummary; entries: InvestigationDetail["entries"] }) {
  const measured = summary.measuredFacts ?? [];
  const candidates = measured.filter((item) => item.itemId.startsWith("candidate:"));
  const captures = measured.filter((item) => item.itemId.startsWith("capture-group:"));
  const candidateText = candidates.slice(0, 2).map((item) => {
    const frequency = glanceFrequency(item);
    const prominence = glanceValue(item, "prominenceDb");
    return `${frequency ?? "an unknown frequency"}${prominence ? ` (${prominence} relative dB)` : ""}`;
  });
  const extraCandidates = candidates.length - candidateText.length;
  const observed = candidateText.length > 0
    ? `Measured activity near ${candidateText.join(" and ")}${extraCandidates > 0 ? `, plus ${extraCandidates} other candidate${extraCandidates === 1 ? "" : "s"}` : ""}.`
    : captures.length > 0
      ? `Verified I/Q capture metadata is available for ${captures.reduce((count, item) => count + item.citations.length, 0)} saved capture${captures.reduce((count, item) => count + item.citations.length, 0) === 1 ? "" : "s"}.`
      : measured.length > 0
        ? "A bounded survey or decoder record is linked, but its measured values are incomplete for a shorter summary."
        : "No available measured values are present in the linked records.";
  const humanEntry = entries.find((entry) => ["observation", "note", "hypothesis", "conclusion"].includes(entry.entryType));
  const next = summary.recommendations[0];
  return <section className="investigation-glance" aria-labelledby="investigation-glance-title" data-testid="investigation-glance"><div className="glance-heading"><div><p className="eyebrow">PRIMARY RESEARCH SUMMARY</p><h2 id="investigation-glance-title">Investigation at a glance</h2></div><span className="summary-version-label">{summary.summaryVersion}</span></div><div className="glance-grid"><article><p className="eyebrow">WHAT WE OBSERVED</p><p>{observed}</p>{captures.length > 0 && candidateText.length > 0 && <small>{captures.reduce((count, item) => count + item.citations.length, 0)} verified I/Q capture{captures.reduce((count, item) => count + item.citations.length, 0) === 1 ? "" : "s"} also linked.</small>}</article><article><p className="eyebrow">WHAT IT MAY SUGGEST</p><p>{summary.interpretations[0] ? glanceInterpretation(summary.interpretations[0]) : "The linked evidence does not support a further interpretation yet."}</p></article><article><p className="eyebrow">WHAT IS STILL UNKNOWN</p><p>{summary.unknowns[0] ? glanceUnknown(summary.unknowns[0]) : "No additional unknown was derived from the available records."}</p></article><article><p className="eyebrow">ONE USEFUL NEXT STEP</p><p>{next ? next.question : "Attach eligible evidence or record a human research note before drawing a conclusion."}</p>{next && <small>{next.title} · {next.destination}</small>}</article></div>{humanEntry && <p className="glance-human-note"><strong>Human-authored {humanEntry.entryType}:</strong> “{humanEntry.body}” <span>Software does not verify this statement.</span></p>}</section>;
}

function ExperimentPlanner({ detail, onRefresh, onSelect, onFeedback }: { detail: InvestigationDetail; onRefresh: () => Promise<void>; onSelect: (id: string) => void; onFeedback: (message: string) => void }) {
  const [showPlan, setShowPlan] = useState(false);
  const [templateId, setTemplateId] = useState<string | undefined>();
  const [question, setQuestion] = useState("");
  const [purpose, setPurpose] = useState("");
  const [method, setMethod] = useState("");
  const [expected, setExpected] = useState("");
  const [limitations, setLimitations] = useState("");
  const [notes, setNotes] = useState("");
  const [saving, setSaving] = useState(false);
  const [outcomeFor, setOutcomeFor] = useState<ResearchExperiment | null>(null);
  const [outcomeStatus, setOutcomeStatus] = useState<ExperimentStatus>("in_progress");
  const [outcomeText, setOutcomeText] = useState("");
  const [evidenceState, setEvidenceState] = useState<"none" | "authentic_reference" | "not_verified">("none");
  const experiments = detail.experiments ?? [];
  const availableLinked = detail.evidence.filter((item) => item.available).map((item) => ({ sourceType: item.sourceType, sourceId: item.sourceId }));
  const openPlan = (recommendation?: { recommendationId: string; question: string; statement: string; destination: string }) => {
    const id = recommendation?.recommendationId;
    const template = id === "focused-iq-capture" ? "focused-iq-capture" : id === "repeat-bounded-survey" ? "repeat-bounded-survey" : id === "tuner-overlap" ? "overlapping-window-survey" : id === "laboratory-replay" ? "laboratory-replay" : undefined;
    setTemplateId(template);
    setQuestion(recommendation?.question ?? "What bounded question should I investigate next?");
    setPurpose(recommendation?.statement ?? "Record why this question matters for the current investigation.");
    setMethod(recommendation ? `${recommendation.destination}. Starting that workflow remains a separate explicit user action.` : "Describe the supported measurement or review method.");
    setExpected("Describe the observations that would support, differ from, or fail to answer the question.");
    setLimitations("This plan will not establish modulation, protocol, station, location, or unique transmitter identity.");
    setNotes("");
    setShowPlan(true);
  };
  const savePlan = async () => {
    setSaving(true);
    try {
       const surveySource = detail.evidence.find((item) => item.sourceType === "journal_session" && item.surveyRunId && item.rangeStartHz != null && item.rangeEndHz != null);
       const surveyStart = detail.investigation.rangeStartHz ?? surveySource?.rangeStartHz;
       const surveyEnd = detail.investigation.rangeEndHz ?? surveySource?.rangeEndHz;
       const plannedSettings = templateId === "focused-iq-capture" && detail.investigation.frequencyHz ? { centerFrequencyHz: detail.investigation.frequencyHz, durationSeconds: 5, sampleRateHz: IQ_SAMPLE_RATE_HZ } : templateId && ["repeat-bounded-survey", "overlapping-window-survey"].includes(templateId) && surveyStart != null && surveyEnd != null ? { startFrequencyHz: surveyStart, endFrequencyHz: surveyEnd, dwellSeconds: 1, passes: 1, sampleRateHz: IQ_SAMPLE_RATE_HZ } : {};
       const id = await createExperiment(detail.investigation.investigationId, { templateId, templateVersion: templateId ? 1 : undefined, question, purpose, method, expectedObservations: expected, limitations, notes, plannedSettings, evidence: availableLinked.map((item) => item) });
      setShowPlan(false); await onRefresh(); onSelect(detail.investigation.investigationId); onFeedback(`Experiment plan ${id} saved. It is a plan, not a measurement.`);
    } catch (error) { onFeedback(journalErrorMessage(error)); } finally { setSaving(false); }
  };
  const saveOutcome = async () => {
    if (!outcomeFor || !outcomeText.trim()) return;
    setSaving(true);
    try {
      await recordExperimentOutcome(outcomeFor.experimentId, { status: outcomeStatus, summary: outcomeText, evidenceState, evidence: evidenceState === "authentic_reference" ? availableLinked : [] });
      setOutcomeFor(null); setOutcomeText(""); await onRefresh(); onSelect(detail.investigation.investigationId); onFeedback("User-reported experiment outcome saved. Linked measurements remain separate from this report.");
    } catch (error) { onFeedback(journalErrorMessage(error)); } finally { setSaving(false); }
  };
  return <section className="lab-card experiments-section" aria-labelledby="experiments-title"><div className="section-heading"><div><p className="eyebrow">GUIDED EXPERIMENTS · B2.1</p><h2 id="experiments-title">Plans and outcomes <span className="heading-count">{experiments.length}</span></h2></div><button className="secondary-button" onClick={() => openPlan()}>Manual plan <span>+</span></button></div><p className="lab-footnote">Suggestions are reviewed starting points. Saving a plan never starts a receiver, creates RF evidence, or approves a scientific conclusion.</p>{summaryRecommendations(detail.researchSummary?.recommendations ?? []).map((recommendation) => <article className="experiment-suggestion" key={recommendation.recommendationId}><div><span className="claim-label derived-label">APPLICATION SUGGESTION</span><strong>{recommendation.title}</strong><p>{recommendation.question}</p><small>{recommendation.statement} · {recommendation.destination}</small></div><button className="text-button" onClick={() => openPlan(recommendation)}>Review and plan</button></article>)}{experiments.length > 0 && <div className="experiment-list">{experiments.map((experiment) => <article className="experiment-card" key={experiment.experimentId}><div className="experiment-card-header"><div><span className={`experiment-status status-${experiment.status}`}>{experiment.status.replaceAll("_", " ")}</span><strong>{experiment.question}</strong></div><code>{experiment.experimentId}</code></div><p><strong>Purpose:</strong> {experiment.purpose}</p><p><strong>Method:</strong> {experiment.method}</p><details><summary>Expected observations and limitations</summary><p>{experiment.expectedObservations}</p><p className="lab-footnote">{experiment.limitations}</p></details>{experiment.evidence.length > 0 && <p className="lab-footnote">Motivation references: {experiment.evidence.filter((item) => item.role === "motivation").map((item) => `${item.sourceType}:${item.sourceId}${item.available ? "" : " (unavailable)"}`).join(", ")}</p>}{experiment.outcome && <div className="experiment-outcome"><span className="claim-label human-label">USER-REPORTED OUTCOME</span><p>{experiment.outcome.summary}</p><small>{experiment.outcome.evidenceState === "none" ? "No new authentic evidence was attached." : experiment.outcome.evidenceState === "authentic_reference" ? "Existing authentic references were attached; they are not generated by this status." : "Evidence status was not verified."}</small></div>}<div className="experiment-actions">{experiment.status === "planned" && <button className="secondary-button" onClick={() => { setOutcomeFor(experiment); setOutcomeStatus("in_progress"); }}>Mark in progress</button>}{experiment.status === "in_progress" && <button className="primary-button" onClick={() => { setOutcomeFor(experiment); setOutcomeStatus("completed"); }}>Record outcome</button>}{experiment.status === "in_progress" && <button className="text-button" onClick={() => { setOutcomeFor(experiment); setOutcomeStatus("inconclusive"); }}>Record inconclusive</button>}</div>{experiment.history.length > 0 && <details><summary>History ({experiment.history.length})</summary><ul className="experiment-history">{experiment.history.map((event) => <li key={event.historyId}>{new Date(event.createdAtMs).toLocaleString()} · {event.eventType.replaceAll("_", " ")} {event.toStatus ?? ""}{event.note ? ` · ${event.note}` : ""}</li>)}</ul></details>}</article>)}</div>}{experiments.length === 0 && <p className="muted-text">No saved plans yet. Review a suggestion or define a question manually. Existing evidence is shown above and remains unchanged.</p>}{showPlan && <div className="detail-backdrop" role="presentation" onClick={() => setShowPlan(false)}><aside className="detail-sheet composer-sheet experiment-composer" role="dialog" aria-modal="true" aria-labelledby="experiment-plan-title" onClick={(event) => event.stopPropagation()}><button className="close-button" onClick={() => setShowPlan(false)} aria-label="Close experiment plan">×</button><p className="eyebrow">REVIEW BEFORE SAVING</p><h2 id="experiment-plan-title">Plan an experiment</h2><p className="detail-lede">This is a user-reviewed plan. It does not claim that a signal was observed.</p><label className="form-label">Research question<textarea value={question} onChange={(event) => setQuestion(event.target.value)} rows={3} /></label><label className="form-label">Purpose and motivation<textarea value={purpose} onChange={(event) => setPurpose(event.target.value)} rows={3} /></label><label className="form-label">Proposed method<textarea value={method} onChange={(event) => setMethod(event.target.value)} rows={3} /></label><label className="form-label">Expected observations and meanings<textarea value={expected} onChange={(event) => setExpected(event.target.value)} rows={3} /></label><label className="form-label">Limitations and uncertainties<textarea value={limitations} onChange={(event) => setLimitations(event.target.value)} rows={3} /></label><label className="form-label">Notes and planned settings<textarea value={notes} onChange={(event) => setNotes(event.target.value)} rows={2} placeholder="Optional settings, timing or review notes" /></label><p className="lab-footnote">{availableLinked.length} available authentic reference{availableLinked.length === 1 ? "" : "s"} from this investigation will be saved as motivation. Synthetic material is never eligible.</p><div className="curation-actions"><button className="text-button" onClick={() => setShowPlan(false)}>Keep editing later</button><button className="primary-button" onClick={() => void savePlan()} disabled={saving || !question.trim() || !purpose.trim() || !method.trim() || !expected.trim() || !limitations.trim()}>Save reviewed plan</button></div></aside></div>}{outcomeFor && <div className="detail-backdrop" role="presentation" onClick={() => setOutcomeFor(null)}><aside className="detail-sheet composer-sheet" role="dialog" aria-modal="true" aria-labelledby="experiment-outcome-title" onClick={(event) => event.stopPropagation()}><button className="close-button" onClick={() => setOutcomeFor(null)} aria-label="Close experiment outcome">×</button><p className="eyebrow">HUMAN RESEARCH RECORD</p><h2 id="experiment-outcome-title">Record what happened</h2><p className="detail-lede">A status is not proof of RF reception. Report what you know and attach only authentic existing references.</p><label className="form-label">Outcome status<select value={outcomeStatus} onChange={(event) => setOutcomeStatus(event.target.value as ExperimentStatus)}><option value="in_progress">In progress</option><option value="completed">Completed</option><option value="inconclusive">Inconclusive</option><option value="canceled">Canceled</option><option value="failed">Failed</option></select></label><label className="form-label">What happened<textarea value={outcomeText} onChange={(event) => setOutcomeText(event.target.value)} rows={5} placeholder="Describe the user-observed result, failure, gap or uncertainty." /></label><label className="form-label">Evidence status<select value={evidenceState} onChange={(event) => setEvidenceState(event.target.value as typeof evidenceState)}><option value="none">No new evidence attached</option><option value="authentic_reference">Attach existing authentic references</option><option value="not_verified">Evidence not verified</option></select></label>{outcomeStatus === "completed" && evidenceState === "none" && <p className="warning-callout" role="note"><strong>Completed by report only.</strong> This records that the planned work was marked complete; it does not confirm that the intended RF signal was observed.</p>}<button className="primary-button" onClick={() => void saveOutcome()} disabled={saving || !outcomeText.trim()}>Save outcome</button></aside></div>}</section>;
}

function summaryRecommendations(recommendations: ResearchSummary["recommendations"]) {
  return recommendations.filter((recommendation) => recommendation.recommendationId !== "before-after-comparison");
}

function ExperimentHandoffs({ detail, evidence, onRefresh, onSelect, onFeedback, onOpenJournal, onOpenSurvey, onOpenCapture, onHandoff }: {
  detail: InvestigationDetail; evidence: EvidenceReference[]; onRefresh: () => Promise<void>; onSelect: (id: string) => void; onFeedback: (message: string) => void;
  onOpenJournal: (runId: string, context: ResearchReturnContext) => void; onOpenSurvey: (runId: string, context: ResearchReturnContext) => void; onOpenCapture: (captureId: string, context: ResearchReturnContext) => void; onHandoff: (experiment: ResearchExperiment) => void;
}) {
  const [selected, setSelected] = useState<ResearchExperiment | null>(null);
  const [review, setReview] = useState<ResearchExperiment | null>(null);
  const [outputs, setOutputs] = useState<EvidenceInput[]>([]);
  const [saving, setSaving] = useState(false);
  const experiments = detail.experiments ?? [];
  const outputCandidates = evidence.filter((item) => item.available && ["lab_capture", "survey_candidate", "journal_session", "observation"].includes(item.sourceType) && !selected?.evidence.some((link) => link.role === "output" && link.sourceType === item.sourceType && link.sourceId === item.sourceId));
  const supportsHandoff = (experiment: ResearchExperiment) => (experiment.templateId === "focused-iq-capture" && typeof experiment.plannedSettings.centerFrequencyHz === "number" && [1, 5, 10].includes(Number(experiment.plannedSettings.durationSeconds)) && experiment.plannedSettings.sampleRateHz === IQ_SAMPLE_RATE_HZ) || ((experiment.templateId === "repeat-bounded-survey" || experiment.templateId === "overlapping-window-survey") && typeof experiment.plannedSettings.startFrequencyHz === "number" && typeof experiment.plannedSettings.endFrequencyHz === "number");
  const toggle = (item: EvidenceReference) => setOutputs((current) => current.some((value) => value.sourceType === item.sourceType && value.sourceId === item.sourceId) ? current.filter((value) => value.sourceType !== item.sourceType || value.sourceId !== item.sourceId) : [...current, { sourceType: item.sourceType, sourceId: item.sourceId }]);
  const attach = async () => {
    if (!selected || !outputs.length) return;
    setSaving(true);
    try { await attachExperimentEvidence(selected.experimentId, outputs); setSelected(null); setOutputs([]); await onRefresh(); onSelect(detail.investigation.investigationId); onFeedback("Authentic output attached after explicit review. Experiment lifecycle remains unchanged."); }
    catch (error) { onFeedback(journalErrorMessage(error)); } finally { setSaving(false); }
  };
  const openSource = (item: EvidenceReference, experiment: ResearchExperiment) => {
    const context = { investigationId: detail.investigation.investigationId, experimentId: experiment.experimentId };
    if (item.sourceType === "lab_capture") onOpenCapture(item.sourceId, context);
    else if (item.surveyRunId) onOpenSurvey(item.surveyRunId, context);
    else if (item.journalRunId) onOpenJournal(item.journalRunId, context);
  };
  return <section className="lab-card experiments-section" aria-labelledby="handoffs-title"><div className="section-heading"><div><p className="eyebrow">GUIDED EXECUTION / B2.2</p><h2 id="handoffs-title">Handoffs and evidence</h2></div></div><p className="lab-footnote">A handoff only prefills an existing bounded workflow. Review the proposed settings, then start the receiver yourself. Opening Laboratory is review, not a new measurement.</p>{experiments.length === 0 ? <p className="muted-text">Save a reviewed plan before starting a handoff.</p> : <div className="experiment-list">{experiments.map((experiment) => <article className="experiment-card" key={experiment.experimentId}><div className="experiment-card-header"><div><span className={`experiment-status status-${experiment.status}`}>{experiment.status.replaceAll("_", " ")}</span><strong>{experiment.question}</strong></div><code>{experiment.experimentId}</code></div><div className="experiment-actions"><button className="secondary-button" onClick={() => setReview(experiment)} disabled={!supportsHandoff(experiment)}>Review proposed workflow</button><button className="secondary-button" onClick={() => { setSelected(experiment); setOutputs([]); }}>Attach result</button></div>{!supportsHandoff(experiment) && <p className="lab-footnote">This saved plan has no safely mapped settings for an existing workflow. Review or edit the plan instead of guessing a receiver request.</p>}{experiment.evidence.filter((item) => item.role === "output").map((item) => { const source = evidence.find((candidate) => candidate.sourceType === item.sourceType && candidate.sourceId === item.sourceId); return <p className="lab-footnote" key={`${item.sourceType}:${item.sourceId}`}>Output: <button className="text-button" onClick={() => source && openSource(source, experiment)}>{item.sourceType}:{item.sourceId}</button>{!item.available && " · unavailable"}</p>; })}</article>)}</div>}{review && <div className="detail-backdrop" role="presentation" onClick={() => setReview(null)}><aside className="detail-sheet composer-sheet" role="dialog" aria-modal="true" aria-labelledby="handoff-review-title" onClick={(event) => event.stopPropagation()}><button className="close-button" onClick={() => setReview(null)} aria-label="Close handoff review">×</button><p className="eyebrow">REVIEW BEFORE START</p><h2 id="handoff-review-title">{review.templateId?.replaceAll("-", " ")}</h2><p>{review.question}</p><p className="lab-footnote">Requested planned settings are shown as stored. The destination validates effective settings again. No receiver starts until the next button is pressed in Explore.</p><pre>{JSON.stringify(review.plannedSettings, null, 2)}</pre><button className="primary-button" onClick={() => { setReview(null); onHandoff(review); }}>Open existing workflow</button></aside></div>}{selected && <div className="detail-backdrop" role="presentation" onClick={() => setSelected(null)}><aside className="detail-sheet evidence-picker-sheet" role="dialog" aria-modal="true" aria-labelledby="experiment-output-title" onClick={(event) => event.stopPropagation()}><div className="picker-header"><div><p className="eyebrow">AUTHENTIC OUTPUT / REVIEW</p><h2 id="experiment-output-title">Attach result</h2><p className="detail-lede">Only persisted non-synthetic records with successful terminal evidence are eligible. This does not complete the experiment.</p></div><button className="close-button" onClick={() => setSelected(null)} aria-label="Close output picker">×</button></div><div className="picker-results">{outputCandidates.slice(0, 60).map((item) => <label className="picker-result" key={`${item.sourceType}:${item.sourceId}`}><input type="checkbox" checked={outputs.some((value) => value.sourceType === item.sourceType && value.sourceId === item.sourceId)} onChange={() => toggle(item)} /><span><strong>{item.sourceType.replaceAll("_", " ")}</strong> {item.title}<small>{item.sourceId} · {item.summary}</small></span></label>)}</div><button className="primary-button" onClick={() => void attach()} disabled={saving || !outputs.length}>Confirm attachment</button></aside></div>}</section>;
}

function LegacyExperimentComparisonWorkspace({ detail, evidence, onRefresh, onSelect, onFeedback, onOpenJournal, onOpenSurvey, onOpenCapture }: {
  detail: InvestigationDetail; evidence: EvidenceReference[]; onRefresh: () => Promise<void>; onSelect: (id: string) => void; onFeedback: (message: string) => void;
  onOpenJournal: (runId: string, context?: ResearchReturnContext) => void; onOpenSurvey: (runId: string, context?: ResearchReturnContext) => void; onOpenCapture: (captureId: string, context?: ResearchReturnContext) => void;
}) {
  const experiments = detail.experiments ?? [];
  const [experimentId, setExperimentId] = useState(experiments[0]?.experimentId ?? "");
  const [baselineKey, setBaselineKey] = useState("");
  const [followUpKey, setFollowUpKey] = useState("");
  const [saving, setSaving] = useState(false);
  const [learningFor, setLearningFor] = useState<ExperimentComparison | null>(null);
  const [learningInterpretation, setLearningInterpretation] = useState("");
  const [learningStatus, setLearningStatus] = useState<"supported" | "weakened" | "unresolved" | "qualified">("unresolved");
  const [nextInvestigation, setNextInvestigation] = useState("");
  const selectedExperiment = experiments.find((item) => item.experimentId === experimentId) ?? experiments[0];
  const candidates = evidence.filter((item) => item.available && ["lab_capture", "survey_candidate", "journal_session", "observation"].includes(item.sourceType));
  const key = (item: EvidenceReference) => `${item.sourceType}:${item.sourceId}`;
  const sourceLabel = (item: EvidenceReference) => `${item.sourceType === "lab_capture" ? "I/Q capture" : item.sourceType === "survey_candidate" ? "Survey candidate" : item.sourceType === "observation" ? "Decoder observation" : "Journal session"} · ${item.title}`;
  const sourceFor = (value: string) => candidates.find((item) => key(item) === value);
  const openSource = (item: EvidenceReference) => {
    const context = { investigationId: detail.investigation.investigationId, experimentId: selectedExperiment?.experimentId };
    if (item.sourceType === "lab_capture") onOpenCapture(item.sourceId, context);
    else if (item.sourceType === "survey_candidate" && item.surveyRunId) onOpenSurvey(item.surveyRunId, context);
    else if (item.journalRunId) onOpenJournal(item.journalRunId, context);
  };
  const compare = async () => {
    const baseline = sourceFor(baselineKey);
    const followUp = sourceFor(followUpKey);
    if (!selectedExperiment || !baseline || !followUp || baselineKey === followUpKey) { onFeedback("Choose two different available authentic records before comparing."); return; }
    setSaving(true);
    try { await createExperimentComparison(selectedExperiment.experimentId, { baseline: { sourceType: baseline.sourceType, sourceId: baseline.sourceId }, followUp: { sourceType: followUp.sourceType, sourceId: followUp.sourceId } }); await onRefresh(); onSelect(detail.investigation.investigationId); onFeedback("Deterministic comparison saved. No transmitter identity was inferred."); }
    catch (error) { onFeedback(journalErrorMessage(error)); } finally { setSaving(false); }
  };
  const saveLearning = async () => {
    if (!learningFor || !learningInterpretation.trim() || !nextInvestigation.trim()) return;
    setSaving(true);
    try { await saveExperimentLearning(learningFor.comparisonId, { question: selectedExperiment?.question ?? "What did this comparison establish?", interpretation: learningInterpretation, hypothesisStatus: learningStatus, nextInvestigation }); setLearningFor(null); setLearningInterpretation(""); setNextInvestigation(""); await onRefresh(); onSelect(detail.investigation.investigationId); onFeedback("Human learning outcome saved separately from deterministic findings."); }
    catch (error) { onFeedback(journalErrorMessage(error)); } finally { setSaving(false); }
  };
  const assessmentLabel = (value: ExperimentComparison["assessment"]) => value === "insufficient_information" ? "insufficient information" : value.replaceAll("_", " ");
  return <section className="lab-card experiments-section comparison-workspace" aria-labelledby="comparison-title"><div className="section-heading"><div><p className="eyebrow">EVIDENCE COMPARISON · B2.3</p><h2 id="comparison-title">Compare selected records</h2></div></div><p className="lab-footnote">Only saved, authentic records are eligible. Differences describe measurements or metadata; they do not explain their cause or establish a shared transmitter.</p>{experiments.length === 0 ? <p className="muted-text">Save an experiment plan before preserving a comparison.</p> : <><label className="form-label">Experiment<select value={selectedExperiment?.experimentId ?? ""} onChange={(event) => setExperimentId(event.target.value)}>{experiments.map((item) => <option key={item.experimentId} value={item.experimentId}>{item.question}</option>)}</select></label><div className="comparison-selectors"><label className="form-label">Baseline<select value={baselineKey} onChange={(event) => setBaselineKey(event.target.value)}><option value="">Choose baseline</option>{candidates.map((item) => <option key={key(item)} value={key(item)}>{sourceLabel(item)}</option>)}</select></label><label className="form-label">Follow-up<select value={followUpKey} onChange={(event) => setFollowUpKey(event.target.value)}><option value="">Choose follow-up</option>{candidates.map((item) => <option key={key(item)} value={key(item)}>{sourceLabel(item)}</option>)}</select></label></div><button className="secondary-button" onClick={() => void compare()} disabled={saving || !selectedExperiment}>Save comparison</button>{(selectedExperiment?.comparisons ?? []).length > 0 && <div className="comparison-list">{selectedExperiment?.comparisons?.map((comparison) => <article className="comparison-card" key={comparison.comparisonId}><div className="experiment-card-header"><div><span className={`experiment-status status-${comparison.assessment}`}><strong>{assessmentLabel(comparison.assessment)}</strong></span><strong>{comparison.baseline.sourceType}:{comparison.baseline.sourceId} → {comparison.followUp.sourceType}:{comparison.followUp.sourceId}</strong></div><code>{comparison.algorithmVersion}</code></div><p className="lab-footnote">Different records may represent different physical sources. This comparison does not establish shared transmitter identity.</p><div className="comparison-sources"><button className="text-button" onClick={() => { const item = sourceFor(`${comparison.baseline.sourceType}:${comparison.baseline.sourceId}`); if (item) openSource(item); }}>Open baseline</button><button className="text-button" onClick={() => { const item = sourceFor(`${comparison.followUp.sourceType}:${comparison.followUp.sourceId}`); if (item) openSource(item); }}>Open follow-up</button></div>{comparison.values.length > 0 ? <div className="comparison-values">{comparison.values.map((value) => <div key={value.property}><strong>{value.label}</strong><span>{value.baseline} → {value.followUp}{value.difference != null ? ` · difference ${value.difference.toFixed(6)} ${value.unit ?? ""}` : ""}</span><small>{value.interpretation}</small></div>)}</div> : <p className="muted-text">No numeric difference was supported by the stored measurements.</p>}<details><summary>Limitations and next investigations</summary><ul>{comparison.limitations.map((item) => <li key={item}>{item}</li>)}</ul><ul>{comparison.recommendations.map((item) => <li key={item}>{item}</li>)}</ul></details>{comparison.learning ? <div className="learning-record"><span className="claim-label human-label">HUMAN LEARNING · {comparison.learning.hypothesisStatus}</span><p><strong>Interpretation:</strong> {comparison.learning.interpretation}</p><p><strong>Next investigation:</strong> {comparison.learning.nextInvestigation}</p></div> : <button className="secondary-button" onClick={() => setLearningFor(comparison)}>Record what was learned</button>}</article>)}</div>}</>}</section>;
}

function comparisonFrequency(value: number | null) {
  if (value == null || !Number.isFinite(value)) return "frequency unknown";
  const absolute = Math.abs(value);
  if (absolute >= 1_000_000) return `${(value / 1_000_000).toFixed(3)} MHz`;
  if (absolute >= 1_000) return `${(value / 1_000).toFixed(1)} kHz`;
  return `${value.toFixed(0)} Hz`;
}

function comparisonRate(value: number | null) {
  if (value == null || !Number.isFinite(value)) return "sample rate unknown";
  if (value >= 1_000_000) return `${(value / 1_000_000).toFixed(3)} MS/s`;
  if (value >= 1_000) return `${(value / 1_000).toFixed(1)} kS/s`;
  return `${value.toFixed(0)} samples/s`;
}

function comparisonDate(value: number | null) {
  return value == null ? "time unknown" : new Date(value).toLocaleString();
}

function comparisonSourceType(value: string) {
  return value === "lab_capture" ? "I/Q capture" : value === "survey_candidate" ? "Survey candidate" : value === "observation" ? "Decoder observation" : "Journal session";
}

function comparisonEvidenceLabel(item: EvidenceReference, linked: boolean) {
  const details = [
    comparisonSourceType(item.sourceType),
    comparisonFrequency(item.frequencyHz),
    comparisonDate(item.recordedAtMs),
  ];
  if (item.captureDatatype) details.push(item.captureDatatype);
  if (item.captureSampleRateHz != null) details.push(comparisonRate(item.captureSampleRateHz));
  if (item.captureDurationSeconds != null) details.push(`${item.captureDurationSeconds.toFixed(3)} s`);
  if (item.prominenceDb != null) details.push(`${item.prominenceDb.toFixed(1)} dB relative`);
  return `${linked ? "Linked · " : "Other authentic · "}${item.title || comparisonSourceType(item.sourceType)} · ${details.join(" · ")}`;
}

function comparisonValueDisplay(value: ComparisonValue) {
  if (["center_frequency_hz", "sample_rate_hz", "duration_seconds"].includes(value.property)) return [value.baseline, value.followUp].map((item) => {
    const numeric = Number(item.split(" ")[0]);
    if (!Number.isFinite(numeric)) return item;
    if (value.property === "center_frequency_hz") return comparisonFrequency(numeric);
    if (value.property === "sample_rate_hz") return comparisonRate(numeric);
    return `${numeric.toFixed(2).replace(/\.00$/, "")} s`;
  });
  return [value.baseline, value.followUp];
}

function ExperimentComparisonWorkspace({ detail, evidence, onRefresh, onSelect, onFeedback, onOpenJournal, onOpenSurvey, onOpenCapture }: {
  detail: InvestigationDetail; evidence: EvidenceReference[]; onRefresh: () => Promise<void>; onSelect: (id: string) => void; onFeedback: (message: string) => void;
  onOpenJournal: (runId: string, context?: ResearchReturnContext) => void; onOpenSurvey: (runId: string, context?: ResearchReturnContext) => void; onOpenCapture: (captureId: string, context?: ResearchReturnContext) => void;
}) {
  const experiments = detail.experiments ?? [];
  const [experimentId, setExperimentId] = useState(experiments[0]?.experimentId ?? "");
  const [baselineKey, setBaselineKey] = useState("");
  const [followUpKey, setFollowUpKey] = useState("");
  const [search, setSearch] = useState("");
  const [sourceFilter, setSourceFilter] = useState("all");
  const [saving, setSaving] = useState(false);
  const [learningFor, setLearningFor] = useState<ExperimentComparison | null>(null);
  const [learningInterpretation, setLearningInterpretation] = useState("");
  const [learningStatus, setLearningStatus] = useState<ExperimentLearning["hypothesisStatus"]>("unresolved");
  const [nextInvestigation, setNextInvestigation] = useState("");
  const [learningError, setLearningError] = useState<string | null>(null);
  const selectedExperiment = experiments.find((item) => item.experimentId === experimentId) ?? experiments[0];
  const selectedLinks = new Set((selectedExperiment?.evidence ?? []).map((item) => `${item.sourceType}:${item.sourceId}`));
  const linkedInvestigationEvidence = new Set(detail.evidence.map((item) => `${item.sourceType}:${item.sourceId}`));
  const candidates = evidence
    .filter((item) => item.available && ["lab_capture", "survey_candidate", "journal_session", "observation"].includes(item.sourceType))
    .filter((item) => sourceFilter === "all" || item.sourceType === sourceFilter)
    .filter((item) => {
      const query = search.trim().toLowerCase();
      if (!query) return true;
      return `${item.title} ${item.summary} ${item.sourceType} ${item.sourceId} ${comparisonEvidenceLabel(item, false)}`.toLowerCase().includes(query);
    })
    .sort((left, right) => {
      const leftLinked = selectedLinks.has(`${left.sourceType}:${left.sourceId}`) || linkedInvestigationEvidence.has(`${left.sourceType}:${left.sourceId}`);
      const rightLinked = selectedLinks.has(`${right.sourceType}:${right.sourceId}`) || linkedInvestigationEvidence.has(`${right.sourceType}:${right.sourceId}`);
      if (leftLinked !== rightLinked) return leftLinked ? -1 : 1;
      return (right.recordedAtMs ?? 0) - (left.recordedAtMs ?? 0);
    });
  const allCandidates = evidence.filter((item) => item.available && ["lab_capture", "survey_candidate", "journal_session", "observation"].includes(item.sourceType));
  const sourceFor = (value: string) => allCandidates.find((item) => `${item.sourceType}:${item.sourceId}` === value);
  const openSource = (item: EvidenceReference) => {
    const context = { investigationId: detail.investigation.investigationId, experimentId: selectedExperiment?.experimentId };
    if (item.sourceType === "lab_capture") onOpenCapture(item.sourceId, context);
    else if (item.sourceType === "survey_candidate" && item.surveyRunId) onOpenSurvey(item.surveyRunId, context);
    else if (item.journalRunId) onOpenJournal(item.journalRunId, context);
  };
  const compare = async () => {
    const baseline = sourceFor(baselineKey);
    const followUp = sourceFor(followUpKey);
    if (!selectedExperiment || !baseline || !followUp || baselineKey === followUpKey) { onFeedback("Choose two different authentic records. Baseline and follow-up cannot be the same source."); return; }
    setSaving(true);
    try { await createExperimentComparison(selectedExperiment.experimentId, { baseline: { sourceType: baseline.sourceType, sourceId: baseline.sourceId }, followUp: { sourceType: followUp.sourceType, sourceId: followUp.sourceId } }); await onRefresh(); onSelect(detail.investigation.investigationId); onFeedback("Comparison saved. Metadata compatibility does not establish signal similarity or transmitter identity."); }
    catch (error) { onFeedback(journalErrorMessage(error)); } finally { setSaving(false); }
  };
  const openLearning = (comparison: ExperimentComparison) => {
    setLearningFor(comparison);
    setLearningInterpretation(comparison.learning?.interpretation ?? "");
    setLearningStatus(comparison.learning?.hypothesisStatus ?? "unresolved");
    setNextInvestigation(comparison.learning?.nextInvestigation ?? "");
    setLearningError(null);
  };
  const cancelLearning = () => { setLearningFor(null); setLearningInterpretation(""); setNextInvestigation(""); setLearningError(null); };
  const saveLearning = async () => {
    if (!learningFor) return;
    if (!learningInterpretation.trim() || !nextInvestigation.trim()) { setLearningError("Add an interpretation and a suggested next investigation before saving."); return; }
    setSaving(true);
    try { await saveExperimentLearning(learningFor.comparisonId, { question: selectedExperiment?.question ?? "What did this comparison establish?", interpretation: learningInterpretation, hypothesisStatus: learningStatus, nextInvestigation }); cancelLearning(); await onRefresh(); onSelect(detail.investigation.investigationId); onFeedback("Human learning outcome saved separately from deterministic findings."); }
    catch (error) { setLearningError(journalErrorMessage(error)); } finally { setSaving(false); }
  };
  const assessmentLabel = (value: ExperimentComparison["assessment"]) => value === "insufficient_information" ? "insufficient information" : value.replaceAll("_", " ");
  const sourceByKey = (sourceType: string, sourceId: string) => allCandidates.find((item) => item.sourceType === sourceType && item.sourceId === sourceId);
  return <section className="lab-card experiments-section comparison-workspace" aria-labelledby="comparison-title">
    <div className="section-heading"><div><p className="eyebrow">EVIDENCE COMPARISON · B2.3</p><h2 id="comparison-title">Compare selected records</h2></div></div>
    <p className="lab-footnote">This workspace compares stored evidence properties only. It does not establish signal similarity, a shared transmitter, calibrated power, SNR, or causation.</p>
    {experiments.length === 0 ? <p className="muted-text">Save an experiment plan before preserving a comparison.</p> : <>
      <div className="comparison-question"><p className="eyebrow">SELECTED EXPERIMENT QUESTION</p><p><strong>{selectedExperiment?.question}</strong></p><p className="lab-footnote">The comparison below can inform this question, but software will not mark it resolved automatically.</p></div>
      <label className="form-label">Experiment<select value={selectedExperiment?.experimentId ?? ""} onChange={(event) => { setExperimentId(event.target.value); setBaselineKey(""); setFollowUpKey(""); }}>{experiments.map((item) => <option key={item.experimentId} value={item.experimentId}>{item.question}</option>)}</select></label>
      <div className="comparison-search"><label className="form-label">Find authentic evidence<input value={search} onChange={(event) => setSearch(event.target.value)} placeholder="frequency, date, capture name, source ID…" /></label><label className="form-label">Type<select value={sourceFilter} onChange={(event) => setSourceFilter(event.target.value)}><option value="all">All authentic records</option><option value="lab_capture">I/Q captures</option><option value="survey_candidate">Survey candidates</option><option value="observation">Decoder observations</option><option value="journal_session">Journal sessions</option></select></label></div>
      <div className="comparison-selectors"><label className="form-label">Baseline<select aria-label="Baseline evidence" value={baselineKey} onChange={(event) => setBaselineKey(event.target.value)}><option value="">Choose baseline</option>{candidates.map((item) => <option key={`${item.sourceType}:${item.sourceId}`} value={`${item.sourceType}:${item.sourceId}`}>{comparisonEvidenceLabel(item, selectedLinks.has(`${item.sourceType}:${item.sourceId}`) || linkedInvestigationEvidence.has(`${item.sourceType}:${item.sourceId}`))}</option>)}</select><small className="field-help">{sourceFor(baselineKey)?.sourceId ?? "No record selected"}</small></label><label className="form-label">Follow-up<select aria-label="Follow-up evidence" value={followUpKey} onChange={(event) => setFollowUpKey(event.target.value)}><option value="">Choose follow-up</option>{candidates.map((item) => <option key={`${item.sourceType}:${item.sourceId}`} value={`${item.sourceType}:${item.sourceId}`}>{comparisonEvidenceLabel(item, selectedLinks.has(`${item.sourceType}:${item.sourceId}`) || linkedInvestigationEvidence.has(`${item.sourceType}:${item.sourceId}`))}</option>)}</select><small className="field-help">{sourceFor(followUpKey)?.sourceId ?? "No record selected"}</small></label></div>
      <p className="lab-footnote">{candidates.length} matching authentic record{candidates.length === 1 ? "" : "s"}. Linked investigation or experiment evidence is listed first; search reveals other records without changing their source identity.</p>
      <button className="secondary-button" onClick={() => void compare()} disabled={saving || !selectedExperiment || !baselineKey || !followUpKey}>Save comparison</button>
      {(selectedExperiment?.comparisons ?? []).length > 0 && <div className="comparison-list">{selectedExperiment?.comparisons?.map((comparison) => {
        const baseline = sourceByKey(comparison.baseline.sourceType, comparison.baseline.sourceId);
        const followUp = sourceByKey(comparison.followUp.sourceType, comparison.followUp.sourceId);
        const signalValues = comparison.values.filter((value) => value.property.includes("prominence") || value.property.includes("peak") || value.property.includes("fft"));
        const metadataValues = comparison.values.filter((value) => !signalValues.includes(value));
        return <article className="comparison-card" key={comparison.comparisonId}>
          <div className="experiment-card-header"><div><span className={`experiment-status status-${comparison.assessment}`}><strong>Metadata compatibility: {assessmentLabel(comparison.assessment)}</strong></span><strong>{comparisonDate(comparison.createdAtMs)}</strong></div><code>{comparison.algorithmVersion}</code></div>
          <div className="comparison-sources"><span><strong>Baseline:</strong> {baseline ? comparisonEvidenceLabel(baseline, true) : `${comparisonSourceType(comparison.baseline.sourceType)} · source unavailable`}<button className="text-button" onClick={() => baseline && openSource(baseline)} disabled={!baseline}>Open source</button></span><span><strong>Follow-up:</strong> {followUp ? comparisonEvidenceLabel(followUp, true) : `${comparisonSourceType(comparison.followUp.sourceType)} · source unavailable`}<button className="text-button" onClick={() => followUp && openSource(followUp)} disabled={!followUp}>Open source</button></span></div>
          <section className="comparison-result-group"><p className="eyebrow">ACQUISITION METADATA</p>{metadataValues.length > 0 ? <div className="comparison-values">{metadataValues.map((value) => { const display = comparisonValueDisplay(value); return <div key={value.property}><strong>{value.label}</strong><span>Baseline: {display[0]} · Follow-up: {display[1]}</span><small>{value.interpretation}</small></div>; })}</div> : <p className="muted-text">No acquisition metadata was available for this pair.</p>}</section>
          <section className="comparison-result-group"><p className="eyebrow">SIGNAL MEASUREMENTS</p>{signalValues.length > 0 ? <div className="comparison-values">{signalValues.map((value) => <div key={value.property}><strong>{value.label}</strong><span>Baseline: {value.baseline} · Follow-up: {value.followUp}</span><small>{value.interpretation}</small></div>)}</div> : <p className="warning-callout"><strong>Not evaluated:</strong> no durable compatible FFT or other signal-measurement result is stored for this comparison. Recording metadata compatibility is not spectral similarity.</p>}</section>
          <section className="comparison-result-group"><p className="eyebrow">QUESTION AND UNCERTAINTY</p><p><strong>Question status:</strong> Not resolved by this comparison. It can guide review, but it does not establish why the records differ or whether they represent the same source.</p><ul>{comparison.limitations.map((item) => <li key={item}>{item}</li>)}</ul>{comparison.recommendations.length > 0 && <><p><strong>Necessary follow-up:</strong></p><ul>{comparison.recommendations.map((item) => <li key={item}>{item}</li>)}</ul></>}</section>
          {comparison.learning ? <div className="learning-record"><p className="eyebrow">HUMAN LEARNING</p><p><strong>{comparison.learning.hypothesisStatus === "qualified" ? "Inconclusive / qualified" : comparison.learning.hypothesisStatus}</strong> · {comparison.learning.interpretation}</p><p><strong>Next investigation:</strong> {comparison.learning.nextInvestigation}</p><button className="text-button" onClick={() => openLearning(comparison)}>Edit learning</button></div> : <button className="secondary-button" onClick={() => openLearning(comparison)}>Record learning</button>}
        </article>;
      })}</div>}
      {learningFor && <div className="comparison-learning-form" role="region" aria-labelledby="comparison-learning-title"><p className="eyebrow">HUMAN-AUTHORED RESEARCH NOTE</p><h3 id="comparison-learning-title">{learningFor.learning ? "Edit learning outcome" : "Record what was learned"}</h3><p className="lab-footnote">This note is separate from instrument-derived findings and does not complete the experiment.</p><label className="form-label">Interpretation<textarea rows={4} value={learningInterpretation} onChange={(event) => setLearningInterpretation(event.target.value)} placeholder="What do these records support, weaken, or leave unresolved?" /></label><label className="form-label">Assessment<select value={learningStatus} onChange={(event) => setLearningStatus(event.target.value as ExperimentLearning["hypothesisStatus"])}><option value="supported">Supported</option><option value="weakened">Weakened</option><option value="unresolved">Unresolved</option><option value="qualified">Inconclusive / qualified</option></select></label><label className="form-label">Suggested next investigation<textarea rows={3} value={nextInvestigation} onChange={(event) => setNextInvestigation(event.target.value)} placeholder="What evidence would reduce the remaining uncertainty?" /></label>{learningError && <p className="warning-callout" role="alert">{learningError}</p>}<div className="experiment-actions"><button className="primary-button" onClick={() => void saveLearning()} disabled={saving}>Save learning</button><button className="secondary-button" onClick={cancelLearning} disabled={saving}>Cancel</button></div></div>}
    </>}
  </section>;
}

function Investigations({ investigations, specimens, detail, evidence, error, onSelect, onCreated, onRefresh, onCollection, onOpenCollection, onOpenJournal, onOpenSurvey, onOpenCapture, onHandoff }: {
  investigations: Investigation[]; specimens: CollectionSpecimen[]; detail: InvestigationDetail | null; evidence: EvidenceReference[]; error: string | null;
  onSelect: (id: string) => void; onCreated: () => Promise<void>; onRefresh: () => Promise<void>;
  onCollection: (request: { name: string; identityStatus: "unidentified" | "tentative"; notes?: string; classification?: string; investigationId?: string; evidence: EvidenceInput[] }) => Promise<void>;
  onOpenCollection: () => void;
  onOpenJournal: (runId: string, context?: ResearchReturnContext) => void;
  onOpenSurvey: (runId: string, context?: ResearchReturnContext) => void;
  onOpenCapture: (captureId: string, context?: ResearchReturnContext) => void;
  onHandoff: (experiment: ResearchExperiment) => void;
}) {
  const [showCreate, setShowCreate] = useState(false);
  const [title, setTitle] = useState("Activity near 97.7 MHz");
  const [description, setDescription] = useState("");
  const [frequency, setFrequency] = useState("97700000");
  const [identityStatus, setIdentityStatus] = useState<IdentityStatus>("unknown");
  const [selectedEvidence, setSelectedEvidence] = useState<EvidenceInput[]>([]);
  const [entryType, setEntryType] = useState<EntryType>("note");
  const [entryBody, setEntryBody] = useState("");
  const [hypothesisStatus, setHypothesisStatus] = useState<HypothesisStatus>("untested");
  const [specimenName, setSpecimenName] = useState("");
  const [specimenStatus, setSpecimenStatus] = useState<"unidentified" | "tentative">("unidentified");
  const [feedback, setFeedback] = useState<string | null>(null);
  const [showEvidencePicker, setShowEvidencePicker] = useState(false);
  const [evidenceQuery, setEvidenceQuery] = useState("");
  const [evidenceFilter, setEvidenceFilter] = useState("all");
  const [evidenceOutcome, setEvidenceOutcome] = useState("all");
  const [showCuration, setShowCuration] = useState(false);
  const [curated, setCurated] = useState(false);
  const existingSpecimen = detail ? specimens.find((item) => item.investigationId === detail.investigation.investigationId) : undefined;
  const toggleEvidence = (item: EvidenceReference) => setSelectedEvidence((current) => current.some((e) => e.sourceType === item.sourceType && e.sourceId === item.sourceId) ? current.filter((e) => !(e.sourceType === item.sourceType && e.sourceId === item.sourceId)) : [...current, { sourceType: item.sourceType, sourceId: item.sourceId }]);
  const linkedEvidence = detail?.evidence ?? [];
  const availableEvidence = evidence.filter((item) => item.available && !linkedEvidence.some((linked) => linked.sourceType === item.sourceType && linked.sourceId === item.sourceId));
  const filteredEvidence = availableEvidence
    .filter((item) => {
      const query = evidenceQuery.trim().toLowerCase();
      const normalizedQuery = query.replace(/[^0-9]/g, "");
      const frequencyText = item.frequencyHz ? `${item.frequencyHz} ${(item.frequencyHz / 1_000_000).toFixed(6)} ${(item.frequencyHz / 1_000_000).toFixed(3)}` : "";
      const haystack = `${item.title} ${item.summary} ${item.quality} ${item.sourceType} ${item.sourceId} ${frequencyText} ${item.recordedAtMs ? new Date(item.recordedAtMs).toLocaleString() : ""}`.toLowerCase();
      const matchesType = evidenceFilter === "all" || item.sourceType === evidenceFilter;
      const outcome = `${item.summary} ${item.quality}`.toLowerCase();
      const matchesOutcome = evidenceOutcome === "all" || outcome.includes(evidenceOutcome);
      const matchesText = !query || haystack.includes(query) || (normalizedQuery.length >= 4 && frequencyText.replace(/[^0-9]/g, "").includes(normalizedQuery));
      return matchesType && matchesOutcome && matchesText;
    })
    .sort((left, right) => {
      const target = detail?.investigation.frequencyHz;
      const distance = (item: EvidenceReference) => target != null && item.frequencyHz != null ? Math.abs(item.frequencyHz - target) : Number.MAX_SAFE_INTEGER;
      const outcomeRank = (item: EvidenceReference) => {
        const outcome = `${item.summary} ${item.quality}`.toLowerCase();
        if (outcome.includes("completed") || outcome.includes("success")) return 0;
        if (outcome.includes("in progress")) return 1;
        if (outcome.includes("stopped")) return 2;
        if (outcome.includes("failed") || outcome.includes("error")) return 3;
        return 1;
      };
      const outcomeDelta = outcomeRank(left) - outcomeRank(right);
      if (outcomeDelta !== 0) return outcomeDelta;
      const distanceDelta = distance(left) - distance(right);
      if (distanceDelta !== 0) return distanceDelta;
      return (right.recordedAtMs ?? 0) - (left.recordedAtMs ?? 0);
    });
  const sourceLabel = (sourceType: string) => sourceType === "survey_candidate" ? "Survey" : sourceType === "lab_capture" ? "I/Q capture" : sourceType === "observation" ? "Decoder observation" : "Journal session";
  const evidenceDate = (timestamp: number | null) => timestamp ? new Date(timestamp).toLocaleDateString() : "date unknown";
  const openEvidence = (item: EvidenceReference) => {
    if (!item.available) return;
     const context = { investigationId: detail!.investigation.investigationId };
     if (item.sourceType === "lab_capture") onOpenCapture(item.sourceId, context);
     else if (item.sourceType === "survey_candidate" && item.surveyRunId) onOpenSurvey(item.surveyRunId, context);
     else if (item.sourceType === "journal_session") onOpenJournal(item.journalRunId ?? item.sourceId, context);
     else if (item.sourceType === "observation" && item.journalRunId) onOpenJournal(item.journalRunId, context);
  };
  const evidenceIsNavigable = (item: EvidenceReference) => item.available && (item.sourceType === "lab_capture" || (item.sourceType === "survey_candidate" && Boolean(item.surveyRunId)) || item.sourceType === "journal_session" || (item.sourceType === "observation" && Boolean(item.journalRunId)));
  const openSummaryCitation = (citation: ResearchSummaryCitation) => {
    const item = linkedEvidence.find((candidate) => candidate.sourceType === citation.sourceType && candidate.sourceId === citation.sourceId);
    if (item) openEvidence(item);
  };
  const renderSummaryCitations = (citations: ResearchSummaryCitation[]) => <div className="summary-citations" aria-label="Supporting evidence">{citations.map((citation) => {
    const item = linkedEvidence.find((candidate) => candidate.sourceType === citation.sourceType && candidate.sourceId === citation.sourceId);
    const navigable = item ? evidenceIsNavigable(item) : false;
    return navigable
      ? <button className="text-button summary-citation" key={`${citation.sourceType}:${citation.sourceId}:${citation.field ?? "source"}`} onClick={() => openSummaryCitation(citation)}>Open {citation.sourceTitle} · {citation.sourceId}{citation.field ? ` · ${citation.field}` : ""}</button>
      : <span className="summary-citation unavailable" key={`${citation.sourceType}:${citation.sourceId}:${citation.field ?? "source"}`}>{citation.sourceTitle} · {citation.sourceId} · unavailable</span>;
  })}</div>;
  const renderSummaryItems = (items: ResearchSummaryItem[], empty: string) => items.length ? <div className="summary-items">{items.map((item) => <details className="summary-item" key={item.itemId}><summary className="summary-item-heading"><span>{item.title}</span>{item.reason && <span className="summary-reason">{item.reason.replaceAll("_", " ")}</span>}</summary><p>{item.statement}</p>{(item.values ?? []).length > 0 && <div className="summary-values" aria-label="Measured values">{(item.values ?? []).map((value) => <span key={`${value.field}:${value.value}`}><strong>{value.value}</strong> {value.unit ?? ""} <small>{value.field}</small></span>)}</div>}{item.fields.length > 0 && <small>Technical fields: {item.fields.join(", ")}</small>}{renderSummaryCitations(item.citations)}</details>)}</div> : <p className="muted-text">{empty}</p>;
  const create = async () => { try { const id = await createInvestigation({ title, description, frequencyHz: frequency ? Number(frequency) : undefined, identityStatus, evidence: selectedEvidence }); await onCreated(); onSelect(id); setShowCreate(false); setFeedback("Investigation saved with original evidence references."); } catch (caught) { setFeedback(journalErrorMessage(caught)); } };
  const addEntry = async () => { if (!detail || !entryBody.trim()) return; try { await addResearchEntry(detail.investigation.investigationId, { entryType, body: entryBody, hypothesisStatus: entryType === "hypothesis" ? hypothesisStatus : undefined }); setEntryBody(""); await onRefresh(); onSelect(detail.investigation.investigationId); setFeedback("Timestamped entry saved."); } catch (caught) { setFeedback(journalErrorMessage(caught)); } };
  const attach = async () => { if (!detail || !selectedEvidence.length) return; try { await linkInvestigationEvidence(detail.investigation.investigationId, selectedEvidence); await onRefresh(); onSelect(detail.investigation.investigationId); setFeedback("Evidence link saved; the source record was not copied."); } catch (caught) { setFeedback(journalErrorMessage(caught)); } };
  const curate = async () => { if (!detail || !specimenName.trim() || !detail.evidence.some((item) => item.available)) return; try { await onCollection({ name: specimenName, identityStatus: specimenStatus, investigationId: detail.investigation.investigationId, notes: `Curated from investigation ${detail.investigation.title}.`, evidence: detail.evidence.filter((item) => item.available).map((item) => ({ sourceType: item.sourceType, sourceId: item.sourceId })) }); setSpecimenName(""); setCurated(true); setFeedback("Specimen saved. It links to this investigation and keeps its identity uncertain."); } catch (caught) { setFeedback(journalErrorMessage(caught)); } };
  const rename = async () => { if (!detail) return; const next = window.prompt("Rename investigation", detail.investigation.title)?.trim(); if (!next || next === detail.investigation.title) return; try { await updateInvestigation(detail.investigation.investigationId, { title: next, description: detail.investigation.description ?? undefined, frequencyHz: detail.investigation.frequencyHz ?? undefined, rangeStartHz: detail.investigation.rangeStartHz ?? undefined, rangeEndHz: detail.investigation.rangeEndHz ?? undefined, identityStatus: detail.investigation.identityStatus }); await onRefresh(); onSelect(detail.investigation.investigationId); } catch (caught) { setFeedback(journalErrorMessage(caught)); } };
   const summary = detail?.researchSummary;
   return <div className="page investigations-page"><div className="page-heading"><div><p className="eyebrow">RESEARCH NOTEBOOK / 007D-B1</p><h1>Investigations.</h1><p className="lede">Keep measured evidence, human notes and uncertainty together. Nothing here automatically identifies a transmitter.</p></div><button className="primary-button" onClick={() => setShowCreate(true)}>New investigation <span>+</span></button></div>
    {error && <div className="live-error" role="alert"><strong>Notebook read failed.</strong><span>{error}</span></div>}
     {feedback && <div className="notice" role="status"><div className="notice-icon">i</div><div>{feedback}</div></div>}
     {detail?.researchSummary && <InvestigationGlance summary={detail.researchSummary} entries={detail.entries} />}
        {detail && <ExperimentPlanner detail={detail} onRefresh={onRefresh} onSelect={onSelect} onFeedback={setFeedback} />}
        {detail && <ExperimentHandoffs detail={detail} evidence={evidence} onRefresh={onRefresh} onSelect={onSelect} onFeedback={setFeedback} onOpenJournal={onOpenJournal} onOpenSurvey={onOpenSurvey} onOpenCapture={onOpenCapture} onHandoff={onHandoff} />}
        {detail && <ExperimentComparisonWorkspace detail={detail} evidence={evidence} onRefresh={onRefresh} onSelect={onSelect} onFeedback={setFeedback} onOpenJournal={onOpenJournal} onOpenSurvey={onOpenSurvey} onOpenCapture={onOpenCapture} />}
    <div className="research-layout"><section className="research-list"><div className="section-heading"><div><p className="eyebrow">HUMAN RESEARCH</p><h2>Open notebook <span className="heading-count">{investigations.length}</span></h2></div></div>{investigations.length ? investigations.map((item) => <button className={`journal-session-card ${detail?.investigation.investigationId === item.investigationId ? "selected" : ""}`} key={item.investigationId} onClick={() => onSelect(item.investigationId)}><div><strong>{item.identityStatus.toUpperCase()} · {item.archived ? "ARCHIVED" : "ACTIVE"}</strong><span>{new Date(item.updatedAtMs).toLocaleString()}</span></div><div><span>{item.title}</span><span>{item.evidenceCount} evidence · {item.entryCount} entries</span><span>{item.frequencyHz ? `${(item.frequencyHz / 1_000_000).toFixed(3)} MHz` : "frequency unknown"}</span></div><code>{item.investigationId}</code></button>) : <EmptyState title="Start with an unknown" text="Create a notebook for a real survey, capture or decoder session. Similar frequencies are not linked automatically." action="Create investigation" onAction={() => setShowCreate(true)} compact />}</section>
      <section className="research-detail">{detail ? <><div className="journal-sheet"><div className="journal-header"><div><span className="source-badge real-source-badge"><span className="source-dot" /> HUMAN RESEARCH / OFFLINE</span><h2>{detail.investigation.title}</h2><p>{detail.investigation.identityStatus} identity · updated {new Date(detail.investigation.updatedAtMs).toLocaleString()}</p></div><div><button className="text-button" onClick={() => void rename()}>Rename</button><button className="text-button" onClick={() => void archiveInvestigation(detail.investigation.investigationId, !detail.investigation.archived).then(onRefresh)}>{detail.investigation.archived ? "Restore" : "Archive"}</button></div></div>{detail.investigation.description && <p className="journal-note">{detail.investigation.description}</p>}<div className="stats-row"><Stat label="Evidence" value={detail.evidence.length} /><Stat label="Entries" value={detail.entries.length} /><Stat label="Guide" value={detail.fieldGuideVersion} /><Stat label="Identity" value="Not automatic" /></div></div>
          <section className="lab-card field-guide-panel research-summary-panel"><p className="eyebrow">FIELD GUIDE · {detail.fieldGuideVersion}</p><p className="summary-version-label">RESEARCH SUMMARY · {summary?.summaryVersion ?? detail.fieldGuideVersion}</p><h2>What did we learn?</h2>{linkedEvidence.length === 0 ? <div className="guide-empty"><strong>Attach authentic evidence to ground this guide.</strong><p>These explanations use saved survey, capture or decoder metadata. With no linked record, RF Pokédex will not manufacture a finding.</p><button className="secondary-button" onClick={() => setShowEvidencePicker(true)}>Attach evidence</button></div> : summary ? <><div className="summary-state"><span><strong>{summary.availableEvidenceCount}</strong> available evidence</span><span><strong>{summary.unavailableEvidenceCount}</strong> unavailable links</span><span><strong>{detail.investigation.identityStatus}</strong> identity state</span></div><section className="summary-group"><p className="eyebrow">WHAT WAS OBSERVED</p><h3>Measured facts</h3>{renderSummaryItems(summary.measuredFacts, "No supported measured facts are available from the linked records.")}</section><section className="summary-group"><p className="eyebrow">WHAT IT MAY SUGGEST</p><h3>Interpretations</h3>{renderSummaryItems(summary.interpretations, "No evidence-backed interpretation is applicable yet.")}</section><section className="summary-group"><p className="eyebrow">WHAT REMAINS UNCERTAIN</p><h3>Unknowns and limitations</h3>{renderSummaryItems(summary.unknowns, "No additional limitation was derived from the linked records.")}</section>{summary.conflicts.length > 0 && <section className="summary-group summary-conflicts"><p className="eyebrow">DATA REVIEW</p><h3>Conflicting metadata</h3><div className="summary-items">{summary.conflicts.map((conflict) => <article className="summary-item" key={conflict.conflictId}><div className="summary-item-heading"><h3>{conflict.field}</h3><span className="summary-reason">do not reconcile automatically</span></div><p>{conflict.statement}</p>{renderSummaryCitations(conflict.citations)}</article>)}</div></section>}<section className="summary-group"><p className="eyebrow">USEFUL NEXT STEPS</p><h3>Suggested experiments</h3>{summary.recommendations.length ? <div className="summary-items">{summary.recommendations.map((recommendation) => <article className="summary-item" key={recommendation.recommendationId}><div className="summary-item-heading"><h3>{recommendation.title}</h3><span className="summary-destination">Suggestion · {recommendation.destination}</span></div><p><strong>Question:</strong> {recommendation.question}</p><p>{recommendation.statement}</p>{renderSummaryCitations(recommendation.citations)}</article>)}</div> : <p className="muted-text">No evidence-backed next step is available yet.</p>}</section></> : <div className="guide-grid">{detail.fieldGuide.map((card) => <article key={card.ruleId}><h3>{card.title}</h3><p><strong>Measured</strong> {card.measured}</p><p><strong>May suggest</strong> {card.maySuggest}</p><p><strong>Unknown</strong> {card.unknown}</p><p><strong>Next experiment</strong> {card.nextExperiment}</p></article>)}</div>}</section>
        <section className="lab-card"><div className="section-heading"><div><p className="eyebrow">CHRONOLOGICAL NOTES</p><h2>Research entries</h2></div></div>{detail.entries.length ? <div className="research-entries">{detail.entries.map((entry) => <article key={entry.entryId}><div><strong>{entry.entryType}</strong><span>{new Date(entry.createdAtMs).toLocaleString()}</span>{entry.hypothesisStatus && <span>{entry.hypothesisStatus}</span>}</div><p>{entry.body}</p></article>)}</div> : <p className="muted-text">No entries yet. Record what was observed before deciding what it means.</p>}<div className="research-entry-form"><select value={entryType} onChange={(event) => setEntryType(event.target.value as EntryType)}><option value="note">Note</option><option value="observation">Observation</option><option value="hypothesis">Hypothesis</option><option value="question">Question</option><option value="conclusion">Conclusion</option></select>{entryType === "hypothesis" && <select value={hypothesisStatus} onChange={(event) => setHypothesisStatus(event.target.value as HypothesisStatus)}><option value="untested">Untested</option><option value="supported">Supported</option><option value="contradicted">Contradicted</option><option value="inconclusive">Inconclusive</option></select>}<textarea value={entryBody} onChange={(event) => setEntryBody(event.target.value)} rows={3} placeholder="What did you measure, wonder, or learn?"/><button className="secondary-button" onClick={() => void addEntry()} disabled={!entryBody.trim()}>Add timestamped entry</button></div></section>
          <section className="lab-card evidence-section"><div className="section-heading"><div><p className="eyebrow">AUTHENTIC REFERENCES</p><h2>Evidence <span className="heading-count">{linkedEvidence.length}</span></h2></div><button className="secondary-button compact-button" onClick={() => setShowEvidencePicker(true)}>Attach evidence</button></div>{linkedEvidence.length ? <div className="evidence-list">{linkedEvidence.map((item) => { const navigable = evidenceIsNavigable(item); return <article className={navigable ? "evidence-reference-card navigable" : "evidence-reference-card"} key={`${item.sourceType}:${item.sourceId}`} role={navigable ? "button" : undefined} tabIndex={navigable ? 0 : undefined} onClick={navigable ? () => openEvidence(item) : undefined} onKeyDown={navigable ? (event) => { if (event.key === "Enter" || event.key === " ") { event.preventDefault(); openEvidence(item); } } : undefined}><div><strong>{item.title}</strong><span>{sourceLabel(item.sourceType)} · {item.available ? item.quality : "unavailable"}</span></div><p>{item.summary}{item.frequencyHz ? ` · ${(item.frequencyHz / 1_000_000).toFixed(6)} MHz` : ""} · {evidenceDate(item.recordedAtMs)}</p><code>{item.sourceId}</code>{item.available && item.sourceType === "journal_session" && <button className="text-button evidence-open-link" onClick={(event) => { event.stopPropagation(); onOpenJournal(item.journalRunId ?? item.sourceId); }}>Open Journal</button>}{item.available && item.sourceType === "survey_candidate" && item.surveyRunId && <button className="text-button evidence-open-link" onClick={(event) => { event.stopPropagation(); onOpenSurvey(item.surveyRunId!); }}>Open Survey</button>}{item.available && item.sourceType === "observation" && item.journalRunId && <button className="text-button evidence-open-link" onClick={(event) => { event.stopPropagation(); onOpenJournal(item.journalRunId!); }}>Open Journal</button>}{item.available && item.sourceType === "lab_capture" && <button className="text-button evidence-open-link" onClick={(event) => { event.stopPropagation(); onOpenCapture(item.sourceId); }}>Open Laboratory</button>}</article>; })}</div> : <p className="muted-text">No evidence linked. Attach a real survey, verified I/Q capture or decoder observation to begin grounded interpretation.</p>}</section>
          {linkedEvidence.some((item) => item.available) && <section className="lab-card curation-section"><div className="section-heading"><div><p className="eyebrow">OPTIONAL / HUMAN DECISION</p><h2>Collect a specimen</h2></div><span className="muted-text">not automatic</span></div>{existingSpecimen || curated ? <div className="curation-saved"><strong>{existingSpecimen ? `Already in Collection as “${existingSpecimen.name}” (${existingSpecimen.identityStatus}).` : "Saved as an unidentified/tentative specimen."}</strong><button className="text-button" onClick={onOpenCollection}>View in Collection</button></div> : !showCuration ? <><p className="lab-footnote">Collection is a personal shelf for a research discovery, not a list of measurements. It will save your name, uncertainty, investigation link and authentic evidence references.</p><button className="secondary-button" onClick={() => setShowCuration(true)}>Review for Collection</button></> : <div className="research-entry-form"><label className="form-label">Specimen name<input value={specimenName} onChange={(event) => setSpecimenName(event.target.value)} placeholder="e.g. Evening band activity" /></label><label className="form-label">Identity status<select value={specimenStatus} onChange={(event) => setSpecimenStatus(event.target.value as "unidentified" | "tentative")}><option value="unidentified">Unidentified</option><option value="tentative">Tentative</option></select></label><p className="lab-footnote">This saves a link back to <strong>{detail.investigation.title}</strong>. It does not rename the signal, prove a transmitter, or copy I/Q bytes.</p><div className="curation-actions"><button className="text-button" onClick={() => setShowCuration(false)}>Cancel</button><button className="primary-button" onClick={() => void curate()} disabled={!specimenName.trim()}>Save specimen</button></div></div>}</section>}
      </> : <EmptyState title="Choose an investigation" text="Your notebook keeps evidence references, entries and grounded explanations together. Similar frequencies are never linked without your choice." compact />}</section></div>
     {showCreate && <div className="detail-backdrop" role="presentation" onClick={() => setShowCreate(false)}><aside className="detail-sheet composer-sheet" role="dialog" aria-modal="true" aria-labelledby="investigation-create-title" onClick={(event) => event.stopPropagation()}><button className="close-button" onClick={() => setShowCreate(false)} aria-label="Close investigation form">×</button><p className="eyebrow">NEW RESEARCH ACTIVITY</p><h2 id="investigation-create-title">Create investigation</h2><label className="form-label">Title<input value={title} onChange={(event) => setTitle(event.target.value)} maxLength={160}/></label><label className="form-label">Description<textarea value={description} onChange={(event) => setDescription(event.target.value)} rows={3} placeholder="What are you trying to understand?"/></label><div className="raw-import-fields"><label>Frequency (Hz)<input value={frequency} onChange={(event) => setFrequency(event.target.value)} placeholder="unknown"/></label><label>Starting identity<select value={identityStatus} onChange={(event) => setIdentityStatus(event.target.value as IdentityStatus)}><option value="unknown">Unknown / unconfirmed</option><option value="tentative">Tentative</option></select></label></div><p className="lab-footnote">Attach evidence after creation. Synthetic fixtures and the synthetic Laboratory demo are not eligible.</p><button className="primary-button" onClick={() => void create()} disabled={!title.trim()}>Save investigation <span>→</span></button></aside></div>}
     {showEvidencePicker && detail && <div className="detail-backdrop" role="presentation" onClick={() => setShowEvidencePicker(false)}><aside className="detail-sheet evidence-picker-sheet" role="dialog" aria-modal="true" aria-labelledby="evidence-picker-title" onClick={(event) => event.stopPropagation()}><div className="picker-header"><div><p className="eyebrow">CHOOSE SAVED REAL RECORDS</p><h2 id="evidence-picker-title">Attach evidence</h2><p className="detail-lede">{detail.investigation.frequencyHz ? `Prioritised near ${(detail.investigation.frequencyHz / 1_000_000).toFixed(3)} MHz. ` : ""}Search by frequency, date, source or outcome. Similar frequencies do not imply a shared transmitter.</p></div><button className="close-button" onClick={() => setShowEvidencePicker(false)} aria-label="Close evidence picker">×</button></div><div className="evidence-picker-controls"><label className="form-label">Search<input value={evidenceQuery} onChange={(event) => setEvidenceQuery(event.target.value)} placeholder="97.7 MHz, 97700000, survey…" autoFocus /></label><label className="form-label">Source<select value={evidenceFilter} onChange={(event) => setEvidenceFilter(event.target.value)}><option value="all">All eligible sources</option><option value="survey_candidate">Survey</option><option value="lab_capture">I/Q capture</option><option value="observation">Decoder observation</option><option value="journal_session">Journal session</option></select></label><label className="form-label">Outcome<select value={evidenceOutcome} onChange={(event) => setEvidenceOutcome(event.target.value)}><option value="all">Any outcome</option><option value="completed">Completed</option><option value="stopped">Stopped</option><option value="failed">Failed</option><option value="in progress">In progress</option></select></label></div><div className="picker-results" aria-live="polite">{filteredEvidence.slice(0, 60).map((item) => <label className="picker-result" key={`${item.sourceType}:${item.sourceId}`}><input type="checkbox" checked={selectedEvidence.some((selected) => selected.sourceType === item.sourceType && selected.sourceId === item.sourceId)} onChange={() => toggleEvidence(item)} /><span><strong>{item.title}</strong><small>{sourceLabel(item.sourceType)} · {item.summary} · {evidenceDate(item.recordedAtMs)}{item.frequencyHz ? ` · ${(item.frequencyHz / 1_000_000).toFixed(6)} MHz` : ""}</small><code>{item.sourceId}</code></span></label>)}{filteredEvidence.length > 60 && <p className="muted-text">Showing 60 of {filteredEvidence.length}. Refine the search to narrow the list.</p>}{filteredEvidence.length === 0 && <p className="muted-text">No eligible evidence matches. Failed or synthetic records are excluded.</p>}</div><div className="picker-footer"><span>{selectedEvidence.length} selected · {filteredEvidence.length} eligible match{filteredEvidence.length === 1 ? "" : "es"}</span><button className="primary-button" onClick={() => { setShowEvidencePicker(false); void attach(); }} disabled={!selectedEvidence.length}>Attach selected</button></div></aside></div>}
  </div>;
}

function Collection({
  discoveries,
  sampleObservations,
  detail,
  error,
  onLoad,
  onSelect,
  onSelectSynthetic,
  specimens,
  investigations,
  onOpenInvestigation,
  onRefresh,
}: {
  discoveries: Discovery[];
  sampleObservations: NormalizedObservation[];
  detail: DiscoveryDetail | null;
  error: string | null;
  onLoad: () => void;
  onSelect: (discoveryId: string) => void;
  onSelectSynthetic: (observation: NormalizedObservation) => void;
  specimens: CollectionSpecimen[];
  investigations: Investigation[];
  onOpenInvestigation: (investigationId: string) => void;
  onRefresh: () => void;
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
      {specimens.length > 0 && <section className="collection-section"><div className="section-heading"><div><p className="eyebrow">CURATED SURVEY / LAB EVIDENCE</p><h2>Signal specimens <span className="heading-count">{specimens.length}</span></h2></div><span className="muted-text">human-selected · identity remains uncertain</span></div><div className="collection-grid">{specimens.map((specimen) => { const investigation = specimen.investigationId ? investigations.find((item) => item.investigationId === specimen.investigationId) : undefined; return <article className="discovery-card specimen-card" key={specimen.specimenId}><div className="specimen-card-topline"><span className="source-badge real-source-badge"><span className="source-dot" /> Authentic evidence</span><span className="specimen-status">{specimen.identityStatus}</span></div><h2>{specimen.name}</h2><p className="specimen-summary">{specimen.notes ?? "Human-curated specimen backed by authentic evidence."}</p><div className="specimen-facts"><span><strong>Identity</strong>{specimen.identityStatus}</span><span><strong>Classification</strong>{specimen.classification ?? "Not assigned"}</span><span><strong>Frequency</strong>{investigation?.frequencyHz ? `${(investigation.frequencyHz / 1_000_000).toFixed(3)} MHz` : "Unknown"}</span><span><strong>Evidence</strong>{specimen.evidenceCount} authentic reference{specimen.evidenceCount === 1 ? "" : "s"}</span></div>{investigation ? <button className="secondary-button specimen-investigation-link" onClick={() => onOpenInvestigation(investigation.investigationId)}>Open investigation: {investigation.title}</button> : <span className="muted-text">No investigation linked</span>}<code className="specimen-id">Specimen ID · {specimen.specimenId}</code></article>; })}</div></section>}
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
       ) : specimens.length === 0 ? (
        <EmptyState
          title="The collection is waiting"
          text="No real discoveries have been curated yet. Open a saved Journal observation and name it yourself. Synthetic sample material is intentionally ineligible."
          action="Open Journal"
          onAction={() => onLoad()}
        />
       ) : <p className="collection-secondary-empty">No legacy rtl_433 discoveries have been curated. Research specimens remain available above.</p>}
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
  onOpenCapture,
}: {
  detail: JournalSessionDetail;
  isWeather: boolean;
  selectedObservationIds: string[];
  selectedObservations: JournalObservation[];
  onSelectObservation: (observationId: string, selected: boolean) => void;
  onCreateDiscovery: (observations: JournalObservation[]) => void;
  onOpenCapture: (captureId: string) => void;
}) {
  const session = detail.session;
  const isSurvey = session.sourceKind === "rf_survey_live";
  const requestedGain = session.effectivePlan?.gain;
  const gainLabel = requestedGain?.mode === "manual" ? `Manual ${requestedGain.gainDb} dB requested` : requestedGain?.mode === "automatic" ? "Automatic gain requested (-g 0)" : "Gain not recorded in this historical plan";
  return (
    <section className="journal-sheet" aria-label="Saved expedition details">
      <div className="journal-header">
        <div>
          <span className="source-badge">
            <span className="source-dot" />
             {session.sourceKind === "iq_capture_live" ? "Native RTL-SDR / cu8" : isWeather ? "NOAA Weather Radio / rtl_fm" : isSurvey ? "Measured RF survey / I/Q windows" : "Real decoder / rtl_433"}
          </span>
           <h2>{session.sourceKind === "iq_capture_live" ? "I/Q capture" : isWeather ? "Weather Radio session" : isSurvey ? "Discovery survey" : "Expedition"} {session.runId}</h2>
          <p>{journalOutcomeLabel(session.outcome)} · {isWeather ? "audio session" : isSurvey ? `${detail.surveyWindows?.length ?? 0} measured windows · ${detail.surveyCandidates?.length ?? 0} candidates` : `${detail.observations.length} saved observations`}</p>
        </div>
      </div>
      <div className="stats-row">
        <Stat label="Date" value={new Date(session.createdAtMs).toLocaleDateString()} />
        <Stat label="Duration" value={session.listeningDurationMs === null ? "Unknown" : `${(session.listeningDurationMs / 1000).toFixed(1)} s`} />
        <Stat label={isWeather ? "Backend" : "Decoder"} value={`${session.decoderName} ${session.decoderVersion ?? "version unknown"}`} />
        <Stat label="Frequency" value={configuredFrequencyLabel(session.configuredFrequencyHz)} />
        <Stat label="Sample rate" value={isWeather ? "RF input not reported · 24 kHz audio" : session.sampleRateHz === null ? "Not reported" : `${session.sampleRateHz / 1000} kHz`} />
        {session.sourceKind === "iq_capture_live" && <Stat label="Gain" value={gainLabel} />}
       </div>
       {isSurvey && <div className="survey-journal-summary"><div><span>Survey range</span><strong>{session.surveyStartFrequencyHz !== null && session.surveyStartFrequencyHz !== undefined && session.surveyEndFrequencyHz !== null && session.surveyEndFrequencyHz !== undefined ? `${session.surveyStartFrequencyHz.toLocaleString()}–${session.surveyEndFrequencyHz.toLocaleString()} Hz` : "unknown"}</strong></div><div><span>Completed windows</span><strong>{detail.surveyWindows?.length ?? 0}</strong></div><div><span>Candidates</span><strong>{detail.surveyCandidates?.length ?? 0}</strong></div><div><span>Status</span><strong>{journalOutcomeLabel(session.outcome)}</strong></div></div>}
       {session.sourceKind === "iq_capture_live" ? (
          <div className="live-empty"><strong>Native I/Q capture linked to Laboratory.</strong><span>Capture reference: <code>{session.captureId ?? "not linked"}</code></span><span>{gainLabel}. The requested setting is provenance, not independent verification of applied tuner state.</span>{session.effectivePlan?.commandArgs && <code>rtl_sdr {session.effectivePlan.commandArgs.join(" ")}</code>}{session.captureId && <button className="primary-button" onClick={() => onOpenCapture(session.captureId!)}>Analyze in Laboratory</button>}</div>
       ) : isSurvey ? (
         <div className="live-observation-list"><div className="live-empty"><strong>Measured activity is not an identification.</strong><span>Survey results preserve bounded windows and detector candidates. They do not prove a transmission, protocol, station, or decoding.</span></div>{detail.surveyCandidates?.map((candidate) => <details className="live-observation" key={candidate.candidateId}><summary><strong>Candidate near {(candidate.centerFrequencyHz / 1_000_000).toFixed(6)} MHz</strong><span>{candidate.prominenceDb.toFixed(1)} dB prominence</span></summary><div className="live-observation-meta">Region {(candidate.regionStartHz / 1_000_000).toFixed(6)}–{(candidate.regionEndHz / 1_000_000).toFixed(6)} MHz · windows {candidate.windowIndices.join(", ")}</div><p>{candidate.explanation}</p><small>{candidate.limitations.join(" · ")}</small></details>)}</div>
       ) : isWeather ? (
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
  returnContext,
  onReturn,
  onOpenSession,
  onCreateDiscovery,
  onOpenCapture,
  onLoad,
  onLoadEmpty,
}: {
  result: ParseResult | null;
  sessions: JournalSession[];
  loading: boolean;
  error: string | null;
  detail: JournalSessionDetail | null;
  selectedRunId: string | null;
  returnContext: ResearchReturnContext | null;
  onReturn: () => void;
  onOpenSession: (runId: string) => void;
  onCreateDiscovery: (observations: JournalObservation[]) => void;
  onOpenCapture: (captureId: string) => void;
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
         </div>{returnContext && <button className="secondary-button" onClick={onReturn}>Return to experiment</button>}
      </div>
      {error && <div className="live-error" role="alert"><strong>Journal read failed.</strong><span>{error} Live session outcomes remain separate from this read failure.</span></div>}
      {loading ? <div className="journal-sheet"><p>Reading the local journal…</p></div> : sessions.length > 0 ? <section className="journal-list" aria-label="Saved real expeditions">
         <div className="section-heading"><div><p className="eyebrow">REAL RECEIVER SESSIONS</p><h2>Saved expeditions <span className="heading-count">{sessions.length}</span></h2></div></div>
         {sessions.map((session) => <button className={`journal-session-card ${selectedRunId === session.runId ? "selected" : ""}`} key={session.runId} onClick={() => onOpenSession(session.runId)}>
           <div><strong>{journalOutcomeLabel(session.outcome)}</strong><span>{new Date(session.createdAtMs).toLocaleString()}</span></div>
                <div><span>{session.sourceKind === "rf_survey_live" ? "RTL-SDR spectrum survey" : session.sourceKind === "weather_radio_live" ? "NOAA Weather Radio" : session.sourceKind === "iq_capture_live" ? "Native RTL-SDR I/Q capture" : (session.receiverSnapshot.usb.product ?? session.receiverSnapshot.name ?? "Receiver descriptor not reported")}</span><span>{session.sourceKind === "rf_survey_live" ? `${session.surveyStartFrequencyHz?.toLocaleString() ?? "unknown"}–${session.surveyEndFrequencyHz?.toLocaleString() ?? "unknown"} Hz · measured windows` : session.sourceKind === "weather_radio_live" ? "voice audio session" : session.sourceKind === "iq_capture_live" ? `${session.captureId ? "Laboratory linked" : "Laboratory link not confirmed"} · cu8` : `${session.observationCount} decoded observation${session.observationCount === 1 ? "" : "s"}`}</span><span>{session.effectivePlan?.frequenciesHz?.map((frequency) => `${frequency / 1_000_000} MHz`).join(" → ") ?? configuredFrequencyLabel(session.configuredFrequencyHz)}</span><span>{session.sourceKind === "rf_survey_live" ? "sequential I/Q windows" : session.sourceKind === "weather_radio_live" ? "NFM / PipeWire" : session.sourceKind === "iq_capture_live" ? "1.024 MS/s raw samples" : (session.effectivePlan?.coverageKind?.replace("_", " ") ?? "fixed")}</span></div><code>EXPEDITION ID · {session.runId}</code>
         </button>)}
      </section> : <div className="journal-sheet"><div className="journal-note"><span>↳</span><p>No saved real expeditions yet. A real session is recorded even when the decoder produces zero valid JSON objects.</p></div></div>}
        {detail && <JournalDetail detail={detail} isWeather={detail.session.sourceKind === "weather_radio_live"} selectedObservationIds={selectedObservationIds} selectedObservations={selectedObservations} onSelectObservation={(observationId, selected) => setSelectedObservationIds((current) => selected ? [...current, observationId] : current.filter((id) => id !== observationId))} onCreateDiscovery={onCreateDiscovery} onOpenCapture={onOpenCapture} />}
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

export default function AppRoot() {
  return <AppErrorBoundary><App /></AppErrorBoundary>;
}
