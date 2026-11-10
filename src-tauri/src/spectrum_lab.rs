use crate::storage::JournalStore;
use rustfft::{FftPlanner, num_complex::Complex};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::f32::consts::PI;
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use tauri::State;

const MAX_BYTES: usize = 128 * 1024 * 1024;
const MAX_WATERFALL_ROWS: usize = 96;
const ALGORITHM_VERSION: &str = "rf-pokedex-dsp-1";
const FEATURE_SCHEMA_VERSION: &str = "rf-pokedex-features-1";
const MAX_FEATURE_WINDOWS: usize = 8;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LabCapture {
    pub capture_id: String,
    pub interpretation_key: String,
    pub title: String,
    pub source_kind: String,
    pub source_name: String,
    pub data_sha256: String,
    pub data_bytes: usize,
    pub datatype: String,
    pub sample_rate_hz: f64,
    pub center_frequency_hz: Option<f64>,
    pub sample_count: usize,
    pub duration_seconds: f64,
    pub notes: String,
    pub imported_at_ms: i64,
    pub integrity: String,
    pub parameter_corrections: Vec<ParameterCorrection>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParameterCorrection {
    pub corrected_at_ms: i64,
    pub previous_sample_rate_hz: f64,
    pub sample_rate_hz: f64,
    pub previous_center_frequency_hz: Option<f64>,
    pub center_frequency_hz: Option<f64>,
    pub reason: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportRequest {
    pub metadata_json: Option<String>,
    pub metadata_name: String,
    pub data_bytes: Vec<u8>,
    pub data_name: String,
    pub raw_format: Option<String>,
    pub sample_rate_hz: Option<f64>,
    pub center_frequency_hz: Option<f64>,
    pub title: Option<String>,
    pub source_kind: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileImportRequest {
    pub metadata_path: Option<String>,
    pub data_path: String,
    pub raw_format: Option<String>,
    pub sample_rate_hz: Option<f64>,
    pub center_frequency_hz: Option<f64>,
    pub title: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnalysisRequest {
    pub capture_id: String,
    pub fft_size: usize,
    pub hop_size: Option<usize>,
    pub window: String,
    pub start_sample: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnalysisResult {
    pub capture: LabCapture,
    pub fft_size: usize,
    pub hop_size: usize,
    pub window: String,
    pub algorithm_version: String,
    pub bin_resolution_hz: f64,
    pub spectrum_offsets_hz: Vec<f64>,
    pub spectrum_frequencies_hz: Option<Vec<f64>>,
    pub spectrum_db: Vec<f32>,
    pub waterfall: Vec<Vec<f32>>,
    pub waterfall_times_seconds: Vec<f64>,
    pub peak_offset_hz: f64,
    pub peak_level_db: f32,
    pub selected_duration_seconds: f64,
    pub waterfall_start_seconds: f64,
    pub waterfall_end_seconds: f64,
    pub invalid_sample_count: usize,
    pub saturated_sample_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CaptureQuality {
    pub datatype: String,
    pub complex_sample_count: usize,
    pub endpoint_i_count: usize,
    pub endpoint_q_count: usize,
    pub saturated_complex_count: usize,
    pub saturation_fraction: f64,
    pub i_min: u8,
    pub i_max: u8,
    pub q_min: u8,
    pub q_max: u8,
    pub i_mean: f64,
    pub q_mean: f64,
    pub dc_offset_magnitude: f64,
    pub mean_magnitude: f64,
    pub rms_magnitude: f64,
    pub max_magnitude: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FeatureAnalysisRequest {
    pub capture_id: String,
    pub fft_size: usize,
    pub hop_size: usize,
    pub window: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpectralPeak {
    pub offset_hz: f64,
    pub frequency_hz: Option<f64>,
    pub level_db: f64,
    pub prominence_db: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FeatureAnalysis {
    pub analysis_id: String,
    pub capture: LabCapture,
    pub source_sha256: String,
    pub feature_schema_version: String,
    pub algorithm_version: String,
    pub fft_size: usize,
    pub hop_size: usize,
    pub window: String,
    pub window_starts: Vec<usize>,
    pub coverage_start_sample: usize,
    pub coverage_end_sample: usize,
    pub spectral_lower_hz: f64,
    pub spectral_upper_hz: f64,
    pub peaks: Vec<SpectralPeak>,
    pub spectral_centroid_offset_hz: f64,
    pub spectral_centroid_frequency_hz: Option<f64>,
    pub spectral_spread_hz: f64,
    pub spectral_flatness: f64,
    pub occupied_bandwidth_hz: f64,
    pub occupancy_threshold_db: f64,
    pub spectral_floor_db: f64,
    pub energy_mean: f64,
    pub energy_coefficient_variation: f64,
    pub energy_range_db: f64,
    pub saturated_sample_count: usize,
    pub invalid_sample_count: usize,
    pub sampled_complex_count: usize,
    pub total_complex_count: usize,
    pub saturation_fraction: f64,
    pub invalid_fraction: f64,
    pub warnings: Vec<String>,
    pub trustworthy_for_comparison: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FeatureComparisonRequest {
    pub baseline_analysis_id: String,
    pub follow_up_analysis_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FeatureComparison {
    pub baseline: FeatureAnalysis,
    pub follow_up: FeatureAnalysis,
    pub assessment: String,
    pub score: Option<f64>,
    pub values: Vec<ComparisonMetric>,
    pub similarities: Vec<String>,
    pub differences: Vec<String>,
    pub limitations: Vec<String>,
    pub algorithm_version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ComparisonMetric {
    pub label: String,
    pub baseline: f64,
    pub follow_up: f64,
    pub difference: f64,
    pub unit: String,
    pub comparable: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveNotesRequest {
    pub capture_id: String,
    pub title: String,
    pub notes: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CorrectParametersRequest {
    pub capture_id: String,
    pub sample_rate_hz: Option<f64>,
    pub center_frequency_hz: Option<f64>,
    pub reason: String,
}

pub fn list_captures(store: &JournalStore) -> Result<Vec<LabCapture>, String> {
    store.list_lab_captures()
}

pub fn import(store: &JournalStore, request: ImportRequest) -> Result<LabCapture, String> {
    import_with_identity(store, request, None)
}

/// Persist a live acquisition as its own source, even when its bytes match a prior run.
pub fn import_live_capture(
    store: &JournalStore,
    request: ImportRequest,
    run_id: &str,
) -> Result<LabCapture, String> {
    if run_id.trim().is_empty() {
        return Err("Live capture run ID must not be empty.".into());
    }
    import_with_identity(store, request, Some(run_id))
}

fn import_with_identity(
    store: &JournalStore,
    request: ImportRequest,
    live_run_id: Option<&str>,
) -> Result<LabCapture, String> {
    if request.data_bytes.is_empty() {
        return Err("The recording is empty.".into());
    }
    if request.data_bytes.len() > MAX_BYTES {
        return Err(format!(
            "Recording exceeds the {} MiB import limit.",
            MAX_BYTES / 1024 / 1024
        ));
    }
    let (datatype, rate, center, sample_count) =
        if let Some(metadata) = request.metadata_json.as_deref() {
            parse_sigmf(metadata, &request.data_bytes)?
        } else {
            let datatype = request
                .raw_format
                .ok_or("Standalone raw IQ requires an explicit format.")?;
            let rate = request
                .sample_rate_hz
                .ok_or("Standalone raw IQ requires a positive sample rate.")?;
            if rate <= 0.0 || !rate.is_finite() {
                return Err("Sample rate must be a finite positive number.".into());
            }
            let (bytes_per_sample, label) = match datatype.as_str() {
                "cu8" => (2, "cu8"),
                "cf32_le" => (8, "cf32_le"),
                _ => return Err(format!("Unsupported IQ datatype: {datatype}")),
            };
            if request.data_bytes.len() % bytes_per_sample != 0 {
                return Err("Recording ends part-way through a complex IQ sample.".into());
            }
            (
                label.to_owned(),
                rate,
                request.center_frequency_hz,
                request.data_bytes.len() / bytes_per_sample,
            )
        };
    let hash = hex_hash(&request.data_bytes);
    let source_kind = request
        .source_kind
        .clone()
        .unwrap_or_else(|| "imported_real_user_declared".into());
    if source_kind != "imported_real_user_declared" && source_kind != "generated_synthetic_fixture"
    {
        return Err("Unsupported laboratory source kind.".into());
    }
    let interpretation_key = hex_hash(
        format!(
            "{source_kind}\0{hash}\0{datatype}\0{rate:.17}\0{}\0{}",
            center.map_or_else(|| "unknown".into(), |value| format!("{value:.17}")),
            live_run_id.unwrap_or("content-deduplicated")
        )
        .as_bytes(),
    );
    let id = format!("iq-{}", &interpretation_key[..16]);
    if live_run_id.is_none() {
        if let Some(existing) = store.get_lab_capture(&id)? {
            return Ok(existing);
        }
    }
    let title = request
        .title
        .filter(|v| !v.trim().is_empty())
        .unwrap_or_else(|| request.data_name.clone());
    let source_name = if let Some(run_id) = live_run_id {
        format!("rtl_sdr live capture {run_id}")
    } else if request.metadata_json.is_some() {
        format!("{} + {}", request.metadata_name, request.data_name)
    } else {
        request.data_name
    };
    let capture = LabCapture {
        capture_id: id.clone(),
        title,
        interpretation_key,
        source_kind,
        source_name,
        data_sha256: hash,
        data_bytes: request.data_bytes.len(),
        datatype,
        sample_rate_hz: rate,
        center_frequency_hz: center,
        sample_count,
        duration_seconds: sample_count as f64 / rate,
        notes: String::new(),
        imported_at_ms: now_ms(),
        integrity: "verified_at_import".into(),
        parameter_corrections: Vec::new(),
    };
    let path = store.lab_capture_path(&id)?;
    let temporary_path = path.with_extension("iq.part");
    fs::write(&temporary_path, request.data_bytes)
        .map_err(|e| format!("could not stage recording: {e}"))?;
    if let Err(error) =
        fs::rename(&temporary_path, &path).map_err(|e| format!("could not finalize recording: {e}"))
    {
        let _ = fs::remove_file(&temporary_path);
        return Err(error);
    }
    if let Err(error) = store.insert_lab_capture(&capture) {
        let _ = fs::remove_file(&path);
        return Err(error);
    }
    Ok(capture)
}

pub fn import_files(
    store: &JournalStore,
    request: FileImportRequest,
) -> Result<LabCapture, String> {
    let data_path = std::path::Path::new(&request.data_path);
    let data_metadata =
        fs::metadata(data_path).map_err(|e| format!("could not inspect IQ file: {e}"))?;
    if !data_metadata.is_file() {
        return Err("The selected IQ path is not a regular file.".into());
    }
    if data_metadata.len() > MAX_BYTES as u64 {
        return Err(format!(
            "Recording exceeds the {} MiB import limit.",
            MAX_BYTES / 1024 / 1024
        ));
    }
    let data = fs::read(data_path).map_err(|e| format!("could not read IQ file: {e}"))?;
    let (metadata_json, metadata_name) = if let Some(path) = request.metadata_path.as_deref() {
        let metadata_path = std::path::Path::new(path);
        let data_extension = data_path
            .extension()
            .and_then(|value| value.to_str())
            .unwrap_or_default();
        if !data_extension.eq_ignore_ascii_case("sigmf-data") {
            return Err("SigMF metadata must be paired with a .sigmf-data file; use Choose raw IQ for standalone recordings.".into());
        }
        let metadata = fs::metadata(metadata_path)
            .map_err(|e| format!("could not inspect SigMF metadata: {e}"))?;
        if !metadata.is_file() {
            return Err("The selected SigMF metadata path is not a regular file.".into());
        }
        if metadata.len() > 4 * 1024 * 1024 {
            return Err("SigMF metadata exceeds the 4 MiB import limit.".into());
        }
        (
            Some(
                fs::read_to_string(metadata_path)
                    .map_err(|e| format!("could not read SigMF metadata: {e}"))?,
            ),
            metadata_path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("metadata.sigmf-meta")
                .to_owned(),
        )
    } else {
        (None, "standalone raw IQ".into())
    };
    import(
        store,
        ImportRequest {
            metadata_json,
            metadata_name,
            data_bytes: data,
            data_name: data_path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("capture.iq")
                .to_owned(),
            raw_format: request.raw_format,
            sample_rate_hz: request.sample_rate_hz,
            center_frequency_hz: request.center_frequency_hz,
            title: request.title,
            source_kind: None,
        },
    )
}

pub fn synthetic(store: &JournalStore) -> Result<AnalysisResult, String> {
    let mut data = Vec::with_capacity(8192 * 2);
    for n in 0..8192 {
        let burst = (n / 2048) % 2 == 1;
        let a = if burst { 0.7 } else { 0.12 };
        let phase = n as f32 / 1024.0;
        data.push((128.0 + a * (2.0 * PI * 37.0 * phase).sin() * 127.0).round() as u8);
        data.push((128.0 + a * (2.0 * PI * -91.0 * phase).sin() * 127.0).round() as u8);
    }
    let request = ImportRequest {
        metadata_json: Some(format!(
            r#"{{"global":{{"core:datatype":"cu8","core:sample_rate":8192}},"captures":[{{"core:sample_start":0}}]}}"#
        )),
        metadata_name: "synthetic-demo.sigmf-meta".into(),
        data_bytes: data,
        data_name: "synthetic-demo.sigmf-data".into(),
        raw_format: None,
        sample_rate_hz: None,
        center_frequency_hz: None,
        title: Some("Deterministic two-tone burst".into()),
        source_kind: Some("generated_synthetic_fixture".into()),
    };
    let mut capture = import(store, request)?;
    if capture.notes.is_empty() {
        capture.notes =
            "Deterministic two-tone/burst learning fixture; not a field recording.".into();
        store.update_lab_capture(&capture)?;
    }
    analyze(
        store,
        AnalysisRequest {
            capture_id: capture.capture_id,
            fft_size: 1024,
            hop_size: Some(256),
            window: "hann".into(),
            start_sample: 0,
        },
    )
}

pub fn analyze(store: &JournalStore, request: AnalysisRequest) -> Result<AnalysisResult, String> {
    let capture = store
        .get_lab_capture(&request.capture_id)
        .map_err(|error| format!("Laboratory catalog error: {error}"))?
        .ok_or("Recording reference was not found.")?;
    let path = store
        .lab_capture_path(&capture.capture_id)
        .map_err(|error| format!("Laboratory catalog error: {error}"))?;
    let bytes = fs::read(path).map_err(|_| {
        "Laboratory file error: the imported recording is missing; it was not silently replaced.".to_string()
    })?;
    if hex_hash(&bytes) != capture.data_sha256 {
        return Err(
            "Laboratory integrity error: the imported recording changed after it was saved; analysis is blocked.".into(),
        );
    }
    if !matches!(request.fft_size, 1024 | 2048 | 4096) {
        return Err("FFT size must be 1024, 2048, or 4096.".into());
    }
    if request.window != "hann" && request.window != "rectangular" {
        return Err("Unsupported FFT window.".into());
    }
    let hop = request.hop_size.unwrap_or(request.fft_size / 2);
    if hop == 0 || hop > request.fft_size {
        return Err("Hop size must be between 1 and FFT size.".into());
    }
    let (samples, invalid_sample_count, saturated_sample_count) =
        decode_samples(&bytes, &capture.datatype)?;
    if request.start_sample >= samples.len() {
        return Err("Selected time window starts beyond the recording.".into());
    }
    let available = samples.len() - request.start_sample;
    if available < request.fft_size {
        return Err("The selected time window is shorter than the FFT size.".into());
    }
    let rows = ((available.saturating_sub(request.fft_size)) / hop + 1)
        .min(MAX_WATERFALL_ROWS)
        .max(1);
    let mut waterfall = Vec::with_capacity(rows);
    let mut times = Vec::with_capacity(rows);
    for row in 0..rows {
        let start = request.start_sample + row * hop;
        let db = fft_db(
            &samples[start..start + request.fft_size],
            request.fft_size,
            &request.window,
        );
        waterfall.push(db);
        times.push(start as f64 / capture.sample_rate_hz);
    }
    let spectrum = waterfall[0].clone();
    let bins = spectrum.len();
    let resolution = capture.sample_rate_hz / request.fft_size as f64;
    let peak = spectrum
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.partial_cmp(b.1).unwrap())
        .map(|(i, level)| (i, *level))
        .unwrap_or((0, -120.0));
    let peak_bin = peak.0 as isize - (bins as isize / 2);
    let selected_duration_seconds = request.fft_size as f64 / capture.sample_rate_hz;
    let waterfall_start_seconds = times.first().copied().unwrap_or(0.0);
    let waterfall_end_seconds =
        times.last().copied().unwrap_or(waterfall_start_seconds) + selected_duration_seconds;
    let spectrum_frequencies_hz = capture.center_frequency_hz.map(|center| {
        (0..bins)
            .map(|i| center + (i as isize - bins as isize / 2) as f64 * resolution)
            .collect()
    });
    Ok(AnalysisResult {
        capture,
        fft_size: request.fft_size,
        hop_size: hop,
        window: request.window,
        algorithm_version: ALGORITHM_VERSION.into(),
        bin_resolution_hz: resolution,
        spectrum_offsets_hz: (0..bins)
            .map(|i| (i as isize - bins as isize / 2) as f64 * resolution)
            .collect(),
        spectrum_frequencies_hz,
        spectrum_db: spectrum,
        waterfall,
        waterfall_times_seconds: times,
        peak_offset_hz: peak_bin as f64 * resolution,
        peak_level_db: peak.1,
        selected_duration_seconds,
        waterfall_start_seconds,
        waterfall_end_seconds,
        invalid_sample_count,
        saturated_sample_count,
    })
}

pub fn extract_features(
    store: &JournalStore,
    request: FeatureAnalysisRequest,
) -> Result<FeatureAnalysis, String> {
    let capture = store
        .get_lab_capture(&request.capture_id)
        .map_err(|error| format!("Laboratory catalog error: {error}"))?
        .ok_or("Recording reference was not found.")?;
    if !matches!(request.fft_size, 1024 | 2048 | 4096) {
        return Err("Feature FFT size must be 1024, 2048, or 4096.".into());
    }
    if request.hop_size == 0 || request.hop_size > request.fft_size {
        return Err("Feature hop size must be between 1 and FFT size.".into());
    }
    if request.window != "hann" && request.window != "rectangular" {
        return Err("Unsupported feature FFT window.".into());
    }
    let path = store.lab_capture_path(&capture.capture_id)?;
    let metadata = fs::metadata(&path)
        .map_err(|_| "Laboratory file error: the imported recording is missing; feature analysis was not run.".to_string())?;
    if metadata.len() != capture.data_bytes as u64 {
        return Err("Laboratory integrity error: the recording size changed after import.".into());
    }
    let mut file = File::open(&path).map_err(|e| format!("could not open Laboratory recording: {e}"))?;
    let mut hasher = Sha256::new();
    let mut hash_buffer = [0_u8; 64 * 1024];
    let mut hashed_bytes = 0_u64;
    loop {
        let count = file.read(&mut hash_buffer).map_err(|e| format!("could not read Laboratory recording: {e}"))?;
        if count == 0 { break; }
        hasher.update(&hash_buffer[..count]);
        hashed_bytes += count as u64;
    }
    let observed_hash = format!("{:x}", hasher.finalize());
    if observed_hash != capture.data_sha256 || hashed_bytes != capture.data_bytes as u64 {
        return Err("Laboratory integrity error: the imported recording changed after it was saved; feature analysis is blocked.".into());
    }
    let (bytes_per_sample, expected_bytes) = match capture.datatype.as_str() {
        "cu8" => (2usize, capture.sample_count.saturating_mul(2)),
        "cf32_le" => (8usize, capture.sample_count.saturating_mul(8)),
        _ => return Err("Unsupported IQ datatype for feature extraction.".into()),
    };
    if expected_bytes != capture.data_bytes || capture.sample_count < request.fft_size {
        return Err("The recording is shorter than the requested feature FFT window.".into());
    }
    let window_count = ((capture.sample_count - request.fft_size) / request.hop_size + 1)
        .min(MAX_FEATURE_WINDOWS)
        .max(1);
    let starts = representative_starts(capture.sample_count, request.fft_size, window_count);
    let mut aggregate_power = vec![0.0_f64; request.fft_size];
    let mut energies = Vec::with_capacity(starts.len());
    let mut planner = FftPlanner::<f32>::new();
    let fft = planner.plan_fft_forward(request.fft_size);
    for start in &starts {
        file.seek(SeekFrom::Start((*start * bytes_per_sample) as u64))
            .map_err(|e| format!("could not seek Laboratory recording: {e}"))?;
        let mut bytes = vec![0_u8; request.fft_size * bytes_per_sample];
        file.read_exact(&mut bytes).map_err(|e| format!("could not read feature window: {e}"))?;
        let (samples, invalid, saturated) = decode_samples(&bytes, &capture.datatype)?;
        if invalid > 0 || saturated > 0 {
            // These are retained as warnings below; no samples are silently discarded.
        }
        let (power, energy) = fft_power(&samples, &request.window, &*fft);
        for (target, value) in aggregate_power.iter_mut().zip(power) { *target += value as f64; }
        energies.push(energy as f64);
    }
    let (total_invalid, total_saturated) = scan_quality(&mut file, &capture, bytes_per_sample)?;
    for value in &mut aggregate_power { *value /= starts.len() as f64; }
    let shifted = shifted_power(&aggregate_power);
    let resolution = capture.sample_rate_hz / request.fft_size as f64;
    let offsets: Vec<f64> = (0..request.fft_size)
        .map(|i| (i as isize - request.fft_size as isize / 2) as f64 * resolution)
        .collect();
    let floor = median(shifted.iter().map(|v| 10.0 * v.max(1.0e-12).log10()).collect());
    let threshold = floor + 6.0;
    let levels: Vec<f64> = shifted.iter().map(|v| 10.0 * v.max(1.0e-12).log10()).collect();
    let peaks = top_peaks(&levels, &offsets, capture.center_frequency_hz, floor);
    let weighted_power: f64 = shifted.iter().sum::<f64>().max(1.0e-12);
    let centroid = shifted.iter().zip(&offsets).map(|(power, offset)| power * offset).sum::<f64>() / weighted_power;
    let spread = (shifted.iter().zip(&offsets).map(|(power, offset)| power * (offset - centroid).powi(2)).sum::<f64>() / weighted_power).sqrt();
    let arithmetic = weighted_power / shifted.len() as f64;
    let geometric = shifted.iter().map(|v| v.max(1.0e-12).ln()).sum::<f64>() / shifted.len() as f64;
    let flatness = (geometric.exp() / arithmetic.max(1.0e-12)).clamp(0.0, 1.0);
    let occupied: Vec<_> = levels.iter().zip(&offsets).filter(|(level, _)| **level >= threshold).map(|(_, offset)| *offset).collect();
    let occupied_bandwidth = occupied.last().zip(occupied.first()).map_or(0.0, |(last, first)| last - first + resolution);
    let energy_mean = energies.iter().sum::<f64>() / energies.len() as f64;
    let energy_std = (energies.iter().map(|value| (value - energy_mean).powi(2)).sum::<f64>() / energies.len() as f64).sqrt();
    let energy_min = energies.iter().copied().fold(f64::INFINITY, f64::min).max(1.0e-12);
    let energy_max = energies.iter().copied().fold(0.0, f64::max).max(1.0e-12);
    let saturation_fraction = total_saturated as f64 / capture.sample_count.max(1) as f64;
    let invalid_fraction = total_invalid as f64 / capture.sample_count.max(1) as f64;
    let mut warnings = Vec::new();
    if saturation_fraction > 0.0 { warnings.push(format!("{:.2}% of complex samples contain a cu8 endpoint (0 or 255); amplitude and spectral interpretation may be distorted.", saturation_fraction * 100.0)); }
    if saturation_fraction >= 0.10 { warnings.push("Saturation is at or above the 10% comparison threshold; this analysis remains inspectable but is not eligible for a quantitative similarity score.".into()); }
    if invalid_fraction > 0.0 { warnings.push(format!("{total_invalid} non-finite cf32 samples were replaced with zero for computation.")); }
    if capture.center_frequency_hz.is_none() { warnings.push("Center frequency is unknown; results use baseband offsets and cannot establish absolute-frequency alignment.".into()); }
    let trustworthy = capture.integrity == "verified_at_import" && invalid_fraction == 0.0 && saturation_fraction < 0.10;
    let analysis_id = format!("feature-{}", &hex_hash(format!("{FEATURE_SCHEMA_VERSION}\0{}\0{}\0{}\0{}", capture.capture_id, request.fft_size, request.hop_size, request.window).as_bytes())[..24]);
    let result = FeatureAnalysis {
        analysis_id,
        source_sha256: capture.data_sha256.clone(),
        feature_schema_version: FEATURE_SCHEMA_VERSION.into(),
        algorithm_version: ALGORITHM_VERSION.into(),
        fft_size: request.fft_size,
        hop_size: request.hop_size,
        window: request.window,
        window_starts: starts.clone(),
        coverage_start_sample: *starts.first().unwrap_or(&0),
        coverage_end_sample: starts.last().copied().unwrap_or(0) + request.fft_size,
        spectral_lower_hz: offsets[0] + capture.center_frequency_hz.unwrap_or(0.0),
        spectral_upper_hz: offsets.last().copied().unwrap_or(0.0) + capture.center_frequency_hz.unwrap_or(0.0),
        peaks,
        spectral_centroid_offset_hz: centroid,
        spectral_centroid_frequency_hz: capture.center_frequency_hz.map(|center| center + centroid),
        spectral_spread_hz: spread,
        spectral_flatness: flatness,
        occupied_bandwidth_hz: occupied_bandwidth,
        occupancy_threshold_db: 6.0,
        spectral_floor_db: floor,
        energy_mean,
        energy_coefficient_variation: energy_std / energy_mean.max(1.0e-12),
        energy_range_db: 10.0 * (energy_max / energy_min).log10(),
        saturated_sample_count: total_saturated,
        invalid_sample_count: total_invalid,
        sampled_complex_count: starts.len() * request.fft_size,
        total_complex_count: capture.sample_count,
        saturation_fraction,
        invalid_fraction,
        warnings,
        trustworthy_for_comparison: trustworthy,
        capture,
    };
    store.save_lab_feature_analysis(&result)?;
    Ok(result)
}

pub fn compare_features(store: &JournalStore, request: FeatureComparisonRequest) -> Result<FeatureComparison, String> {
    let baseline = store.get_lab_feature_analysis(&request.baseline_analysis_id)?.ok_or("Baseline feature analysis was not found.")?;
    let follow_up = store.get_lab_feature_analysis(&request.follow_up_analysis_id)?.ok_or("Comparison feature analysis was not found.")?;
    let mut limitations: Vec<String> = Vec::new();
    if baseline.capture.source_kind == "generated_synthetic_fixture" || follow_up.capture.source_kind == "generated_synthetic_fixture" { limitations.push("Synthetic fixtures are not authentic RF evidence and are excluded from quantitative comparison.".into()); }
    if baseline.capture.sample_rate_hz != follow_up.capture.sample_rate_hz || baseline.fft_size != follow_up.fft_size || baseline.window != follow_up.window { limitations.push("Sample rate, FFT size, or window settings differ; FFT bins are not treated as equivalent.".into()); }
    let overlap = (baseline.spectral_upper_hz.min(follow_up.spectral_upper_hz) - baseline.spectral_lower_hz.max(follow_up.spectral_lower_hz)).max(0.0);
    if overlap <= 0.0 || baseline.capture.center_frequency_hz.is_none() || follow_up.capture.center_frequency_hz.is_none() { limitations.push("Absolute spectral coverage is unknown or does not overlap; no frequency-aligned score is reported.".into()); }
    if baseline.source_sha256 != baseline.capture.data_sha256 || follow_up.source_sha256 != follow_up.capture.data_sha256 { limitations.push("A source digest no longer matches its persisted capture metadata.".into()); }
    if !baseline.trustworthy_for_comparison || !follow_up.trustworthy_for_comparison { limitations.push("One or both analyses contain quality warnings that exceed the quantitative comparison threshold.".into()); }
    let comparable = limitations.is_empty();
    let centroid_delta = baseline.spectral_centroid_frequency_hz.zip(follow_up.spectral_centroid_frequency_hz).map_or(f64::NAN, |(a,b)| b-a);
    let values = vec![
        ComparisonMetric { label: "Spectral centroid".into(), baseline: baseline.spectral_centroid_frequency_hz.unwrap_or(baseline.spectral_centroid_offset_hz), follow_up: follow_up.spectral_centroid_frequency_hz.unwrap_or(follow_up.spectral_centroid_offset_hz), difference: centroid_delta, unit: "Hz".into(), comparable },
        ComparisonMetric { label: "Spectral spread".into(), baseline: baseline.spectral_spread_hz, follow_up: follow_up.spectral_spread_hz, difference: follow_up.spectral_spread_hz - baseline.spectral_spread_hz, unit: "Hz".into(), comparable },
        ComparisonMetric { label: "Occupied bandwidth".into(), baseline: baseline.occupied_bandwidth_hz, follow_up: follow_up.occupied_bandwidth_hz, difference: follow_up.occupied_bandwidth_hz - baseline.occupied_bandwidth_hz, unit: "Hz".into(), comparable },
        ComparisonMetric { label: "Spectral flatness".into(), baseline: baseline.spectral_flatness, follow_up: follow_up.spectral_flatness, difference: follow_up.spectral_flatness - baseline.spectral_flatness, unit: "ratio".into(), comparable },
        ComparisonMetric { label: "Energy variation".into(), baseline: baseline.energy_coefficient_variation, follow_up: follow_up.energy_coefficient_variation, difference: follow_up.energy_coefficient_variation - baseline.energy_coefficient_variation, unit: "coefficient".into(), comparable },
    ];
    let score = if comparable {
        let scale = |value: f64, width: f64| (value / width.max(1.0)).abs().min(1.0);
        Some((1.0 - (scale(centroid_delta, overlap) + scale(values[1].difference, baseline.spectral_spread_hz.max(follow_up.spectral_spread_hz)) + scale(values[2].difference, overlap) + values[3].difference.abs().min(1.0) + values[4].difference.abs().min(1.0)) / 5.0).clamp(0.0, 1.0))
    } else { None };
    let mut similarities = Vec::new();
    let mut differences = Vec::new();
    for value in &values {
        if !value.comparable { continue; }
        if value.difference.abs() <= if value.unit == "Hz" { overlap * 0.05 } else { 0.05 } { similarities.push(format!("{} is within the 5% comparison tolerance.", value.label)); } else { differences.push(format!("{} differs by {:.3} {}.", value.label, value.difference.abs(), value.unit)); }
    }
    let assessment = if comparable { "comparable" } else if limitations.iter().any(|item| item.contains("overlap") || item.contains("settings")) { "not_comparable" } else { "limited" };
    Ok(FeatureComparison { baseline, follow_up, assessment: assessment.into(), score, values, similarities, differences, limitations, algorithm_version: "rf-pokedex-feature-compare-1".into() })
}

fn representative_starts(sample_count: usize, fft_size: usize, count: usize) -> Vec<usize> {
    let last = sample_count - fft_size;
    (0..count).map(|index| if count == 1 { 0 } else { index * last / (count - 1) }).collect()
}

fn scan_quality(file: &mut File, capture: &LabCapture, bytes_per_sample: usize) -> Result<(usize, usize), String> {
    file.seek(SeekFrom::Start(0)).map_err(|e| format!("could not rewind Laboratory recording: {e}"))?;
    let mut bytes = vec![0_u8; 64 * 1024];
    let mut invalid = 0;
    let mut saturated = 0;
    let mut carry = Vec::new();
    loop {
        let read = file.read(&mut bytes).map_err(|e| format!("could not scan recording quality: {e}"))?;
        if read == 0 { break; }
        carry.extend_from_slice(&bytes[..read]);
        let complete = carry.len() / bytes_per_sample * bytes_per_sample;
        let (ready, remainder) = carry.split_at(complete);
        if capture.datatype == "cu8" { saturated += ready.chunks_exact(2).filter(|sample| sample.iter().any(|value| *value == 0 || *value == 255)).count(); }
        else { invalid += ready.chunks_exact(8).filter(|sample| f32::from_le_bytes(sample[0..4].try_into().unwrap()).is_nan() || f32::from_le_bytes(sample[4..8].try_into().unwrap()).is_nan() || !f32::from_le_bytes(sample[0..4].try_into().unwrap()).is_finite() || !f32::from_le_bytes(sample[4..8].try_into().unwrap()).is_finite()).count(); }
        carry = remainder.to_vec();
    }
    Ok((invalid, saturated))
}

pub fn quality_report(bytes: &[u8], datatype: &str) -> Result<CaptureQuality, String> {
    if datatype != "cu8" {
        return Err("Capture quality currently supports only cu8 recordings.".into());
    }
    if bytes.is_empty() || bytes.len() % 2 != 0 {
        return Err("cu8 quality input must contain complete complex samples.".into());
    }
    let complex_sample_count = bytes.len() / 2;
    let mut endpoint_i_count = 0;
    let mut endpoint_q_count = 0;
    let mut saturated_complex_count = 0;
    let mut i_min = u8::MAX;
    let mut i_max = u8::MIN;
    let mut q_min = u8::MAX;
    let mut q_max = u8::MIN;
    let mut i_sum = 0.0;
    let mut q_sum = 0.0;
    let mut magnitude_sum = 0.0;
    let mut magnitude_squared_sum = 0.0;
    let mut max_magnitude: f64 = 0.0;
    for pair in bytes.chunks_exact(2) {
        let i = pair[0];
        let q = pair[1];
        let centered_i = i as f64 - 127.5;
        let centered_q = q as f64 - 127.5;
        let magnitude = centered_i.hypot(centered_q);
        let i_endpoint = i == 0 || i == u8::MAX;
        let q_endpoint = q == 0 || q == u8::MAX;
        endpoint_i_count += usize::from(i_endpoint);
        endpoint_q_count += usize::from(q_endpoint);
        saturated_complex_count += usize::from(i_endpoint || q_endpoint);
        i_min = i_min.min(i);
        i_max = i_max.max(i);
        q_min = q_min.min(q);
        q_max = q_max.max(q);
        i_sum += centered_i;
        q_sum += centered_q;
        magnitude_sum += magnitude;
        magnitude_squared_sum += magnitude * magnitude;
        max_magnitude = max_magnitude.max(magnitude);
    }
    let count = complex_sample_count as f64;
    let i_mean = i_sum / count;
    let q_mean = q_sum / count;
    Ok(CaptureQuality {
        datatype: datatype.into(),
        complex_sample_count,
        endpoint_i_count,
        endpoint_q_count,
        saturated_complex_count,
        saturation_fraction: saturated_complex_count as f64 / count,
        i_min,
        i_max,
        q_min,
        q_max,
        i_mean,
        q_mean,
        dc_offset_magnitude: i_mean.hypot(q_mean),
        mean_magnitude: magnitude_sum / count,
        rms_magnitude: (magnitude_squared_sum / count).sqrt(),
        max_magnitude,
    })
}

fn fft_power(samples: &[Complex<f32>], window: &str, fft: &dyn rustfft::Fft<f32>) -> (Vec<f32>, f32) {
    let mut buffer = samples.to_vec();
    let size = buffer.len();
    let mut gain = 0.0;
    for (index, sample) in buffer.iter_mut().enumerate() { let weight = if window == "hann" { 0.5 - 0.5 * (2.0 * PI * index as f32 / size as f32).cos() } else { 1.0 }; *sample *= weight; gain += weight; }
    let energy = samples.iter().map(|sample| sample.norm_sqr()).sum::<f32>() / samples.len().max(1) as f32;
    fft.process(&mut buffer);
    let scale = gain.max(1.0).powi(2);
    (buffer.into_iter().map(|sample| sample.norm_sqr() / scale).collect(), energy)
}

fn shifted_power(power: &[f64]) -> Vec<f64> { (0..power.len()).map(|index| power[(index + power.len() / 2) % power.len()]).collect() }

fn median(mut values: Vec<f64>) -> f64 { values.sort_by(|a,b| a.partial_cmp(b).unwrap()); values[values.len() / 2] }

fn top_peaks(levels: &[f64], offsets: &[f64], center: Option<f64>, floor: f64) -> Vec<SpectralPeak> {
    let mut indices: Vec<usize> = (1..levels.len().saturating_sub(1)).filter(|index| levels[*index] >= levels[index - 1] && levels[*index] >= levels[index + 1]).collect();
    indices.sort_by(|a,b| levels[*b].partial_cmp(&levels[*a]).unwrap());
    let mut selected = Vec::new();
    for index in indices { if selected.iter().all(|other: &usize| index.abs_diff(*other) > 2) { selected.push(index); } if selected.len() == 3 { break; } }
    selected.into_iter().map(|index| SpectralPeak { offset_hz: offsets[index], frequency_hz: center.map(|value| value + offsets[index]), level_db: levels[index], prominence_db: levels[index] - floor }).collect()
}

fn parse_sigmf(text: &str, data: &[u8]) -> Result<(String, f64, Option<f64>, usize), String> {
    let value: serde_json::Value =
        serde_json::from_str(text).map_err(|e| format!("Invalid SigMF JSON: {e}"))?;
    let global = value
        .get("global")
        .ok_or("SigMF metadata is missing global.")?;
    let datatype = global
        .get("core:datatype")
        .and_then(|v| v.as_str())
        .ok_or("SigMF metadata is missing core:datatype.")?;
    let rate = global
        .get("core:sample_rate")
        .and_then(|v| v.as_f64())
        .ok_or("SigMF metadata is missing core:sample_rate.")?;
    if rate <= 0.0 || !rate.is_finite() {
        return Err("SigMF sample rate must be finite and positive.".into());
    }
    if global
        .get("core:num_channels")
        .and_then(|v| v.as_u64())
        .unwrap_or(1)
        != 1
    {
        return Err("Only single-channel SigMF recordings are supported.".into());
    }
    let captures = value
        .get("captures")
        .and_then(|v| v.as_array())
        .ok_or("SigMF metadata is missing captures.")?;
    if captures.len() != 1
        || captures[0]
            .get("core:sample_start")
            .and_then(|v| v.as_u64())
            != Some(0)
    {
        return Err(
            "Only one contiguous SigMF capture with explicit sample_start 0 is supported.".into(),
        );
    }
    let center = captures[0]
        .get("core:frequency")
        .and_then(|v| v.as_f64())
        .or_else(|| global.get("core:frequency").and_then(|v| v.as_f64()));
    let width = match datatype {
        "cu8" => 2,
        "cf32_le" => 8,
        _ => return Err(format!("Unsupported SigMF datatype: {datatype}")),
    };
    if data.len() % width != 0 {
        return Err("SigMF data has a truncated complex sample.".into());
    }
    if let Some(count) = global.get("core:sample_count").and_then(|v| v.as_u64()) {
        if count as usize != data.len() / width {
            return Err("SigMF sample count does not match the data file.".into());
        }
    }
    Ok((datatype.into(), rate, center, data.len() / width))
}

fn decode_samples(
    bytes: &[u8],
    datatype: &str,
) -> Result<(Vec<Complex<f32>>, usize, usize), String> {
    match datatype {
        "cu8" => {
            let saturated = bytes
                .chunks_exact(2)
                .filter(|c| c.iter().any(|v| *v == 0 || *v == 255))
                .count();
            Ok((
                bytes
                    .chunks_exact(2)
                    .map(|c| {
                        Complex::new((c[0] as f32 - 127.5) / 127.5, (c[1] as f32 - 127.5) / 127.5)
                    })
                    .collect(),
                0,
                saturated,
            ))
        }
        "cf32_le" => {
            let mut samples: Vec<_> = bytes
                .chunks_exact(8)
                .map(|c| {
                    Complex::new(
                        f32::from_le_bytes(c[0..4].try_into().unwrap()),
                        f32::from_le_bytes(c[4..8].try_into().unwrap()),
                    )
                })
                .collect();
            let invalid = samples
                .iter()
                .filter(|sample| !sample.re.is_finite() || !sample.im.is_finite())
                .count();
            for sample in &mut samples {
                if !sample.re.is_finite() || !sample.im.is_finite() {
                    *sample = Complex::new(0.0, 0.0);
                }
            }
            Ok((samples, invalid, 0))
        }
        _ => Err("Unsupported IQ datatype.".into()),
    }
}

fn fft_db(samples: &[Complex<f32>], size: usize, window: &str) -> Vec<f32> {
    let mut planner = FftPlanner::<f32>::new();
    let fft = planner.plan_fft_forward(size);
    let mut buffer = samples.to_vec();
    let sum: f32 = (0..size)
        .map(|i| {
            let w = if window == "hann" {
                0.5 - 0.5 * (2.0 * PI * i as f32 / size as f32).cos()
            } else {
                1.0
            };
            buffer[i] *= w;
            w
        })
        .sum();
    fft.process(&mut buffer);
    // Coherent-gain normalization makes a bin-centered full-scale tone 0 dB
    // relative to the selected window, without implying calibrated RF power.
    let scale = sum.max(1.0).powi(2);
    (0..size)
        .map(|shifted| {
            let raw = (shifted + size / 2) % size;
            let power = buffer[raw].norm_sqr() / scale;
            (10.0 * power.max(1.0e-12).log10()).max(-120.0)
        })
        .collect()
}
fn hex_hash(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
pub(crate) fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|v| v.as_millis() as i64)
        .unwrap_or(0)
}

#[tauri::command]
pub async fn list_lab_captures(state: State<'_, JournalStore>) -> Result<Vec<LabCapture>, String> {
    let store = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || list_captures(&store))
        .await
        .map_err(|e| e.to_string())?
}
#[tauri::command]
pub async fn import_iq_recording(
    state: State<'_, JournalStore>,
    request: ImportRequest,
) -> Result<LabCapture, String> {
    let store = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || import(&store, request))
        .await
        .map_err(|e| e.to_string())?
}
#[tauri::command]
pub async fn import_iq_files(
    state: State<'_, JournalStore>,
    request: FileImportRequest,
) -> Result<LabCapture, String> {
    let store = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || import_files(&store, request))
        .await
        .map_err(|e| e.to_string())?
}
#[tauri::command]
pub async fn open_synthetic_lab_demo(
    state: State<'_, JournalStore>,
) -> Result<AnalysisResult, String> {
    let store = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || synthetic(&store))
        .await
        .map_err(|e| e.to_string())?
}
#[tauri::command]
pub async fn analyze_lab_capture(
    state: State<'_, JournalStore>,
    request: AnalysisRequest,
) -> Result<AnalysisResult, String> {
    let store = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || analyze(&store, request))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn extract_lab_features(
    state: State<'_, JournalStore>,
    request: FeatureAnalysisRequest,
) -> Result<FeatureAnalysis, String> {
    let store = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || extract_features(&store, request))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn list_lab_feature_analyses(
    state: State<'_, JournalStore>,
    capture_id: String,
) -> Result<Vec<FeatureAnalysis>, String> {
    let store = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || store.list_lab_feature_analyses(&capture_id))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn compare_lab_features(
    state: State<'_, JournalStore>,
    request: FeatureComparisonRequest,
) -> Result<FeatureComparison, String> {
    let store = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || compare_features(&store, request))
        .await
        .map_err(|e| e.to_string())?
}
#[tauri::command]
pub async fn save_lab_capture_notes(
    state: State<'_, JournalStore>,
    request: SaveNotesRequest,
) -> Result<LabCapture, String> {
    let store = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        store.save_lab_notes(&request.capture_id, &request.title, &request.notes)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn correct_lab_capture_parameters(
    state: State<'_, JournalStore>,
    request: CorrectParametersRequest,
) -> Result<LabCapture, String> {
    let store = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut capture = store
            .get_lab_capture(&request.capture_id)
            .map_err(|error| format!("Laboratory catalog error: {error}"))?
            .ok_or("Laboratory recording reference was not found.")?;
        let rate = request.sample_rate_hz.unwrap_or(capture.sample_rate_hz);
        if !rate.is_finite() || rate <= 0.0 {
            return Err(
                "Laboratory parameter correction requires a finite positive sample rate.".into(),
            );
        }
        if request.reason.trim().is_empty() {
            return Err("Laboratory parameter correction requires a reason.".into());
        }
        capture.parameter_corrections.push(ParameterCorrection {
            corrected_at_ms: now_ms(),
            previous_sample_rate_hz: capture.sample_rate_hz,
            sample_rate_hz: rate,
            previous_center_frequency_hz: capture.center_frequency_hz,
            center_frequency_hz: request.center_frequency_hz,
            reason: request.reason.trim().to_owned(),
        });
        capture.sample_rate_hz = rate;
        capture.center_frequency_hz = request.center_frequency_hz;
        capture.duration_seconds = capture.sample_count as f64 / rate;
        store
            .update_lab_capture_parameters(&capture)
            .map_err(|error| format!("Laboratory catalog error: {error}"))?;
        Ok(capture)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cu8_conversion_centers_unsigned_samples() {
        let (samples, invalid, saturated) = decode_samples(&[0, 255, 127, 128], "cu8").unwrap();
        assert!((samples[0].re + 1.0).abs() < 0.01);
        assert!((samples[0].im - 1.0).abs() < 0.01);
        assert!(samples[1].norm() < 0.01);
        assert_eq!(invalid, 0);
        assert_eq!(saturated, 1);
    }

    #[test]
    fn fft_shift_maps_positive_and_negative_bin() {
        let size = 1024;
        let samples: Vec<_> = (0..size)
            .map(|n| {
                let phase = 2.0 * PI * 37.0 * n as f32 / size as f32;
                Complex::new(phase.cos(), phase.sin())
            })
            .collect();
        let spectrum = fft_db(&samples, size, "rectangular");
        let peak = spectrum
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.partial_cmp(b.1).unwrap())
            .unwrap()
            .0 as isize
            - size as isize / 2;
        assert_eq!(peak, 37);
    }

    #[test]
    fn sigmf_rejects_unsupported_and_truncated_data() {
        let metadata = r#"{"global":{"core:datatype":"ci16_le","core:sample_rate":1000},"captures":[{"core:sample_start":0}]}"#;
        assert!(
            parse_sigmf(metadata, &[0, 0])
                .unwrap_err()
                .contains("Unsupported")
        );
        let metadata = r#"{"global":{"core:datatype":"cu8","core:sample_rate":1000},"captures":[{"core:sample_start":0}]}"#;
        assert!(
            parse_sigmf(metadata, &[0])
                .unwrap_err()
                .contains("truncated")
        );
    }

    #[test]
    fn raw_import_requires_supported_format_and_size_bound() {
        let path = std::env::temp_dir().join(format!(
            "rf-pokedex-lab-input-{}.sqlite",
            std::process::id()
        ));
        let store = JournalStore::open_for_test(path.clone()).unwrap();
        let missing_format = ImportRequest {
            metadata_json: None,
            metadata_name: "".into(),
            data_bytes: vec![0, 128],
            data_name: "capture.iq".into(),
            raw_format: None,
            sample_rate_hz: Some(1_000.0),
            center_frequency_hz: None,
            title: None,
            source_kind: None,
        };
        assert!(import(&store, missing_format).is_err());
        let oversized = ImportRequest {
            metadata_json: None,
            metadata_name: "".into(),
            data_bytes: vec![0; MAX_BYTES + 1],
            data_name: "capture.iq".into(),
            raw_format: Some("cu8".into()),
            sample_rate_hz: Some(1_000.0),
            center_frequency_hz: None,
            title: None,
            source_kind: None,
        };
        assert!(import(&store, oversized).unwrap_err().contains("128 MiB"));
        drop(store);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn live_import_keeps_identical_consecutive_runs_distinct() {
        let path = std::env::temp_dir().join(format!(
            "rf-pokedex-live-lineage-{}.sqlite",
            std::process::id()
        ));
        let store = JournalStore::open_for_test(path.clone()).unwrap();
        let request = |name: &str| ImportRequest {
            metadata_json: None,
            metadata_name: String::new(),
            data_bytes: vec![128, 129, 127, 130],
            data_name: name.into(),
            raw_format: Some("cu8".into()),
            sample_rate_hz: Some(1_024_000.0),
            center_frequency_hz: Some(97_700_000.0),
            title: Some("Native rtl_sdr I/Q capture".into()),
            source_kind: Some("imported_real_user_declared".into()),
        };

        let first = import_live_capture(&store, request("first.cu8"), "iq-run-first").unwrap();
        let second = import_live_capture(&store, request("second.cu8"), "iq-run-second").unwrap();

        assert_ne!(first.capture_id, second.capture_id);
        assert_eq!(first.data_sha256, second.data_sha256);
        assert_eq!(first.source_name, "rtl_sdr live capture iq-run-first");
        assert_eq!(second.source_name, "rtl_sdr live capture iq-run-second");
        assert_eq!(store.list_lab_captures().unwrap().len(), 2);
        assert!(store.lab_capture_path(&first.capture_id).unwrap().is_file());
        assert!(store.lab_capture_path(&second.capture_id).unwrap().is_file());

        let _ = std::fs::remove_dir_all(path.with_file_name("lab-captures"));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn feature_extraction_maps_tone_and_persists_reproducibly() {
        let path = std::env::temp_dir().join(format!("rf-pokedex-feature-tone-{}.sqlite", std::process::id()));
        let store = JournalStore::open_for_test(path.clone()).unwrap();
        let size = 8_192;
        let data: Vec<u8> = (0..size).flat_map(|n| {
            let phase = 2.0 * PI * 37.0 * n as f32 / 1_024.0;
            [
                (128.0 + phase.cos() * 70.0).round() as u8,
                (128.0 + phase.sin() * 70.0).round() as u8,
            ]
        }).collect();
        let capture = import(&store, ImportRequest { metadata_json: None, metadata_name: String::new(), data_bytes: data, data_name: "tone.cu8".into(), raw_format: Some("cu8".into()), sample_rate_hz: Some(8_192.0), center_frequency_hz: Some(1_000_000.0), title: Some("tone".into()), source_kind: Some("imported_real_user_declared".into()) }).unwrap();
        let request = FeatureAnalysisRequest { capture_id: capture.capture_id.clone(), fft_size: 1_024, hop_size: 512, window: "rectangular".into() };
        let first = extract_features(&store, request.clone()).unwrap();
        let second = extract_features(&store, request).unwrap();
        assert_eq!(first.analysis_id, second.analysis_id);
        assert_eq!(first.window_starts, vec![0, 1_024, 2_048, 3_072, 4_096, 5_120, 6_144, 7_168]);
        assert!((first.peaks[0].offset_hz - 296.0).abs() <= 8.0, "peaks: {:?}", first.peaks);
        assert!(first.spectral_flatness < 0.1);
        assert_eq!(store.list_lab_feature_analyses(&capture.capture_id).unwrap().len(), 1);
        drop(store);
        let reopened = JournalStore::open_for_test(path.clone()).unwrap();
        assert_eq!(reopened.list_lab_feature_analyses(&capture.capture_id).unwrap().len(), 1);
        let _ = std::fs::remove_dir_all(path.with_file_name("lab-captures"));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn saturated_feature_analysis_is_visible_but_not_score_eligible() {
        let path = std::env::temp_dir().join(format!("rf-pokedex-feature-saturated-{}.sqlite", std::process::id()));
        let store = JournalStore::open_for_test(path.clone()).unwrap();
        let capture = import(&store, ImportRequest { metadata_json: None, metadata_name: String::new(), data_bytes: (0..2_048).flat_map(|_| [0_u8, 255_u8]).collect(), data_name: "saturated.cu8".into(), raw_format: Some("cu8".into()), sample_rate_hz: Some(8_192.0), center_frequency_hz: Some(1_000_000.0), title: Some("saturated".into()), source_kind: Some("imported_real_user_declared".into()) }).unwrap();
        let result = extract_features(&store, FeatureAnalysisRequest { capture_id: capture.capture_id, fft_size: 1_024, hop_size: 512, window: "hann".into() }).unwrap();
        assert!(result.saturation_fraction > 0.9);
        assert!(!result.trustworthy_for_comparison);
        assert!(result.warnings.iter().any(|warning| warning.contains("10%")));
        let _ = std::fs::remove_dir_all(path.with_file_name("lab-captures"));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn cu8_quality_counts_endpoint_bytes_and_complex_samples() {
        let report = quality_report(&[0, 255, 255, 128, 128, 0, 128, 128], "cu8").unwrap();
        assert_eq!(report.complex_sample_count, 4);
        assert_eq!(report.endpoint_i_count, 2);
        assert_eq!(report.endpoint_q_count, 2);
        assert_eq!(report.saturated_complex_count, 3);
        assert!((report.saturation_fraction - 0.75).abs() < f64::EPSILON);
        assert_eq!((report.i_min, report.i_max, report.q_min, report.q_max), (0, 255, 0, 255));
        assert!(report.dc_offset_magnitude < 1.0);
        assert!(report.rms_magnitude > 0.0);
    }

    #[test]
    fn cu8_quality_rejects_truncated_or_unsupported_input() {
        assert!(quality_report(&[128], "cu8").is_err());
        assert!(quality_report(&[128, 128], "cf32_le").is_err());
    }

    #[test]
    fn feature_comparison_rejects_non_overlapping_absolute_coverage() {
        let path = std::env::temp_dir().join(format!("rf-pokedex-feature-compare-{}.sqlite", std::process::id()));
        let store = JournalStore::open_for_test(path.clone()).unwrap();
        let make = |center: f64, name: &str| import(&store, ImportRequest { metadata_json: None, metadata_name: String::new(), data_bytes: vec![128; 4_096], data_name: format!("{name}.cu8"), raw_format: Some("cu8".into()), sample_rate_hz: Some(8_192.0), center_frequency_hz: Some(center), title: Some(name.into()), source_kind: Some("imported_real_user_declared".into()) }).unwrap();
        let left = make(1_000_000.0, "left");
        let right = make(2_000_000.0, "right");
        let feature = |capture: &LabCapture| extract_features(&store, FeatureAnalysisRequest { capture_id: capture.capture_id.clone(), fft_size: 1_024, hop_size: 512, window: "hann".into() }).unwrap();
        let comparison = compare_features(&store, FeatureComparisonRequest { baseline_analysis_id: feature(&left).analysis_id, follow_up_analysis_id: feature(&right).analysis_id }).unwrap();
        assert_eq!(comparison.assessment, "not_comparable");
        assert!(comparison.score.is_none());
        let _ = std::fs::remove_dir_all(path.with_file_name("lab-captures"));
        let _ = std::fs::remove_file(path);
    }
}
