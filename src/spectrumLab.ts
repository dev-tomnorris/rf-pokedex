import { invoke } from "@tauri-apps/api/core";

export interface LabCapture {
  captureId: string;
  interpretationKey: string;
  title: string;
  sourceKind: "imported_real_user_declared" | "generated_synthetic_fixture";
  sourceName: string;
  dataSha256: string;
  dataBytes: number;
  datatype: "cu8" | "cf32_le";
  sampleRateHz: number;
  centerFrequencyHz: number | null;
  sampleCount: number;
  durationSeconds: number;
  notes: string;
  importedAtMs: number;
  integrity: string;
  parameterCorrections: ParameterCorrection[];
}
export interface CaptureQuality {
  datatype: "cu8";
  complexSampleCount: number;
  endpointICount: number;
  endpointQCount: number;
  saturatedComplexCount: number;
  saturationFraction: number;
  iMin: number;
  iMax: number;
  qMin: number;
  qMax: number;
  iMean: number;
  qMean: number;
  dcOffsetMagnitude: number;
  meanMagnitude: number;
  rmsMagnitude: number;
  maxMagnitude: number;
}
export interface ParameterCorrection {
  correctedAtMs: number;
  previousSampleRateHz: number;
  sampleRateHz: number;
  previousCenterFrequencyHz: number | null;
  centerFrequencyHz: number | null;
  reason: string;
}
export interface LabAnalysis {
  capture: LabCapture;
  fftSize: number;
  hopSize: number;
  window: string;
  algorithmVersion: string;
  binResolutionHz: number;
  spectrumOffsetsHz: number[];
  spectrumFrequenciesHz: number[] | null;
  spectrumDb: number[];
  waterfall: number[][];
  waterfallTimesSeconds: number[];
  peakOffsetHz: number;
  peakLevelDb: number;
  selectedDurationSeconds: number;
  waterfallStartSeconds: number;
  waterfallEndSeconds: number;
  invalidSampleCount: number;
  saturatedSampleCount: number;
}
export interface SpectralPeak { offsetHz: number; frequencyHz: number | null; levelDb: number; prominenceDb: number }
export interface FeatureAnalysis {
  analysisId: string; capture: LabCapture; sourceSha256: string; featureSchemaVersion: string; algorithmVersion: string;
  fftSize: number; hopSize: number; window: string; windowStarts: number[]; coverageStartSample: number; coverageEndSample: number;
  spectralLowerHz: number; spectralUpperHz: number; peaks: SpectralPeak[]; spectralCentroidOffsetHz: number; spectralCentroidFrequencyHz: number | null;
  spectralSpreadHz: number; spectralFlatness: number; occupiedBandwidthHz: number; occupancyThresholdDb: number; spectralFloorDb: number;
  energyMean: number; energyCoefficientVariation: number; energyRangeDb: number; saturatedSampleCount: number; invalidSampleCount: number;
  sampledComplexCount: number; totalComplexCount: number; saturationFraction: number; invalidFraction: number; warnings: string[]; trustworthyForComparison: boolean;
}
export interface FeatureComparisonMetric { label: string; baseline: number; followUp: number; difference: number; unit: string; comparable: boolean }
export interface FeatureComparison { baseline: FeatureAnalysis; followUp: FeatureAnalysis; assessment: string; score: number | null; values: FeatureComparisonMetric[]; similarities: string[]; differences: string[]; limitations: string[]; algorithmVersion: string }
export interface SatDumpFile { fileId: string; relativePath: string; sourcePath: string; byteSize: number; dataSha256: string; kind: string; status: string; metadataJson: string | null; productType: string | null; productInstrument: string | null; decodedProduct: boolean; imageProduct: boolean; available: boolean; error: string | null }
export interface SatDumpImport { importId: string; sourcePath: string; sourceKind: "user_captured_satdump" | "external_reference" | "synthetic_test_fixture"; importedAtMs: number; totalFiles: number; supportedFiles: number; decodedProductCount: number; imageProductCount: number; unknowns: string[]; files: SatDumpFile[] }

export const listLabCaptures = () => invoke<LabCapture[]>("list_lab_captures");
export const openSyntheticLabDemo = () => invoke<LabAnalysis>("open_synthetic_lab_demo");
export const importLabFiles = (request: { metadataPath?: string; dataPath: string; rawFormat?: string; sampleRateHz?: number; centerFrequencyHz?: number; title?: string }) => invoke<LabCapture>("import_iq_files", { request });
export const analyzeLabCapture = (captureId: string, fftSize: number, window: string, startSample = 0, hopSize?: number) => invoke<LabAnalysis>("analyze_lab_capture", { request: { captureId, fftSize, window, startSample, hopSize } });
export const extractLabFeatures = (captureId: string, fftSize: number, window: string, hopSize: number) => invoke<FeatureAnalysis>("extract_lab_features", { request: { captureId, fftSize, window, hopSize } });
export const listLabFeatureAnalyses = (captureId: string) => invoke<FeatureAnalysis[]>("list_lab_feature_analyses", { captureId });
export const compareLabFeatures = (baselineAnalysisId: string, followUpAnalysisId: string) => invoke<FeatureComparison>("compare_lab_features", { request: { baselineAnalysisId, followUpAnalysisId } });
export const saveLabCaptureNotes = (captureId: string, title: string, notes: string) => invoke<LabCapture>("save_lab_capture_notes", { request: { captureId, title, notes } });
export const correctLabCaptureParameters = (captureId: string, sampleRateHz: number, centerFrequencyHz: number | null, reason: string) => invoke<LabCapture>("correct_lab_capture_parameters", { request: { captureId, sampleRateHz, centerFrequencyHz, reason } });
export const importSatDumpDirectory = (directoryPath: string, sourceKind: SatDumpImport["sourceKind"] = "user_captured_satdump") => invoke<SatDumpImport>("import_satdump_directory", { request: { directoryPath, sourceKind } });
export const listSatDumpImports = () => invoke<SatDumpImport[]>("list_satdump_imports");
export async function importLabRecording(request: { metadataJson?: string; metadataName: string; dataBytes: number[]; dataName: string; rawFormat?: string; sampleRateHz?: number; centerFrequencyHz?: number; title?: string }) {
  return invoke<LabCapture>("import_iq_recording", { request });
}
