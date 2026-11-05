import { invoke } from "@tauri-apps/api/core";

export type IdentityStatus = "unknown" | "tentative" | "identified";
export type EntryType = "hypothesis" | "observation" | "question" | "conclusion" | "note";
export type HypothesisStatus = "untested" | "supported" | "contradicted" | "inconclusive";

export interface EvidenceInput { sourceType: string; sourceId: string }
export interface Investigation {
  investigationId: string; title: string; description: string | null; frequencyHz: number | null;
  rangeStartHz: number | null; rangeEndHz: number | null; identityStatus: IdentityStatus;
  archived: boolean; createdAtMs: number; updatedAtMs: number; entryCount: number; evidenceCount: number;
}
export interface ResearchEntry { entryId: string; investigationId: string; entryType: EntryType; body: string; hypothesisStatus: HypothesisStatus | null; createdAtMs: number; editedAtMs: number | null }
export interface EvidenceReference { sourceType: string; sourceId: string; title: string; recordedAtMs: number | null; frequencyHz: number | null; rangeStartHz: number | null; rangeEndHz: number | null; summary: string; quality: string; available: boolean; journalRunId?: string | null; surveyRunId?: string | null; sessionOutcome?: string | null; surveyPasses?: number | null; surveyCompletedWindows?: number | null; surveyCandidateCount?: number | null; observedPassCount?: number | null; prominenceDb?: number | null; captureDatatype?: string | null; captureSampleRateHz?: number | null; captureDurationSeconds?: number | null }
export interface FieldGuideCard { ruleId: string; title: string; measured: string; maySuggest: string; unknown: string; nextExperiment: string }
export interface ResearchSummaryCitation { sourceType: string; sourceId: string; sourceTitle: string; available: boolean; field: string | null }
export interface ResearchSummaryValue { field: string; value: string; unit: string | null }
export interface ResearchSummaryItem { itemId: string; title: string; statement: string; citations: ResearchSummaryCitation[]; fields: string[]; values: ResearchSummaryValue[]; ruleId: string | null; reason: string | null }
export interface ResearchSummaryConflict { conflictId: string; field: string; statement: string; citations: ResearchSummaryCitation[] }
export interface ResearchSummaryRecommendation { recommendationId: string; title: string; question: string; statement: string; destination: string; citations: ResearchSummaryCitation[] }
export interface ResearchSummary { summaryVersion: string; measuredFacts: ResearchSummaryItem[]; interpretations: ResearchSummaryItem[]; unknowns: ResearchSummaryItem[]; conflicts: ResearchSummaryConflict[]; recommendations: ResearchSummaryRecommendation[]; availableEvidenceCount: number; unavailableEvidenceCount: number }
export type ExperimentStatus = "planned" | "in_progress" | "completed" | "inconclusive" | "canceled" | "failed";
export interface ExperimentEvidence { role: string; sourceType: string; sourceId: string; available: boolean }
export interface ExperimentHistory { historyId: number; eventType: string; fromStatus: ExperimentStatus | null; toStatus: ExperimentStatus | null; note: string | null; createdAtMs: number }
export interface ExperimentOutcome { outcomeId: string; summary: string; evidenceState: "none" | "authentic_reference" | "not_verified"; recordedAtMs: number }
export type ComparisonAssessment = "comparable" | "limited" | "not_comparable" | "insufficient_information";
export interface ComparisonValue { property: string; label: string; baseline: string; followUp: string; difference: number | null; unit: string | null; interpretation: string; comparable: boolean }
export interface ExperimentLearning { learningId: string; question: string; interpretation: string; hypothesisStatus: "supported" | "weakened" | "unresolved" | "qualified"; nextInvestigation: string; createdAtMs: number; updatedAtMs: number }
export interface ExperimentComparison { comparisonId: string; experimentId: string; baseline: ExperimentEvidence; followUp: ExperimentEvidence; assessment: ComparisonAssessment; values: ComparisonValue[]; limitations: string[]; recommendations: string[]; algorithmVersion: string; createdAtMs: number; learning: ExperimentLearning | null }
export interface ResearchExperiment { experimentId: string; investigationId: string; templateId: string | null; templateVersion: number | null; question: string; purpose: string; method: string; expectedObservations: string; limitations: string; notes: string; plannedSettings: Record<string, unknown>; status: ExperimentStatus; createdAtMs: number; updatedAtMs: number; startedAtMs: number | null; endedAtMs: number | null; evidence: ExperimentEvidence[]; history: ExperimentHistory[]; outcome: ExperimentOutcome | null; comparisons?: ExperimentComparison[] }
export interface InvestigationDetail { investigation: Investigation; entries: ResearchEntry[]; evidence: EvidenceReference[]; fieldGuideVersion: string; fieldGuide: FieldGuideCard[]; researchSummary: ResearchSummary; experiments: ResearchExperiment[] }
export interface CollectionSpecimen { specimenId: string; name: string; identityStatus: "unidentified" | "tentative"; notes: string | null; classification: string | null; investigationId: string | null; createdAtMs: number; updatedAtMs: number; evidenceCount: number }

export function listInvestigations(includeArchived = false) { return invoke<Investigation[]>("list_investigations", { includeArchived }); }
export function getInvestigation(investigationId: string) { return invoke<InvestigationDetail | null>("get_investigation", { investigationId }); }
export function listInvestigationEvidence() { return invoke<EvidenceReference[]>("list_investigation_evidence"); }
export function createInvestigation(request: { title: string; description?: string; frequencyHz?: number; rangeStartHz?: number; rangeEndHz?: number; identityStatus: IdentityStatus; evidence: EvidenceInput[] }) { return invoke<string>("create_investigation", { request }); }
export function updateInvestigation(investigationId: string, request: { title: string; description?: string; frequencyHz?: number; rangeStartHz?: number; rangeEndHz?: number; identityStatus: IdentityStatus }) { return invoke<void>("update_investigation", { investigationId, request }); }
export function archiveInvestigation(investigationId: string, archived: boolean) { return invoke<void>("archive_investigation", { investigationId, archived }); }
export function addResearchEntry(investigationId: string, request: { entryType: EntryType; body: string; hypothesisStatus?: HypothesisStatus }) { return invoke<string>("add_research_entry", { investigationId, request }); }
export function linkInvestigationEvidence(investigationId: string, evidence: EvidenceInput[]) { return invoke<void>("link_investigation_evidence", { investigationId, evidence }); }
export function createExperiment(investigationId: string, request: { templateId?: string; templateVersion?: number; question: string; purpose: string; method: string; expectedObservations: string; limitations: string; notes?: string; plannedSettings?: Record<string, unknown>; evidence: EvidenceInput[] }) { return invoke<string>("create_experiment", { investigationId, request }); }
export function recordExperimentOutcome(experimentId: string, request: { status: ExperimentStatus; summary: string; evidenceState: "none" | "authentic_reference" | "not_verified"; evidence: EvidenceInput[] }) { return invoke<void>("record_experiment_outcome", { experimentId, request }); }
export function attachExperimentEvidence(experimentId: string, evidence: EvidenceInput[]) { return invoke<void>("attach_experiment_evidence", { experimentId, evidence }); }
export function createExperimentComparison(experimentId: string, request: { baseline: EvidenceInput; followUp: EvidenceInput }) { return invoke<ExperimentComparison>("create_experiment_comparison", { experimentId, request }); }
export function saveExperimentLearning(comparisonId: string, request: { question: string; interpretation: string; hypothesisStatus: ExperimentLearning["hypothesisStatus"]; nextInvestigation: string }) { return invoke<void>("save_experiment_learning", { comparisonId, request }); }
export function listCollectionSpecimens() { return invoke<CollectionSpecimen[]>("list_collection_specimens"); }
export function createCollectionSpecimen(request: { name: string; identityStatus: "unidentified" | "tentative"; notes?: string; classification?: string; investigationId?: string; evidence: EvidenceInput[] }) { return invoke<string>("create_collection_specimen", { request }); }
