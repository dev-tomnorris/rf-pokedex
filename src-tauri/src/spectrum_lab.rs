use crate::storage::JournalStore;
use rustfft::{FftPlanner, num_complex::Complex};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::f32::consts::PI;
use std::fs;
use tauri::State;

const MAX_BYTES: usize = 128 * 1024 * 1024;
const MAX_WATERFALL_ROWS: usize = 96;
const ALGORITHM_VERSION: &str = "rf-pokedex-dsp-1";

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
            "{source_kind}\0{hash}\0{datatype}\0{rate:.17}\0{}",
            center.map_or_else(|| "unknown".into(), |value| format!("{value:.17}"))
        )
        .as_bytes(),
    );
    let id = format!("iq-{}", &interpretation_key[..16]);
    if let Some(existing) = store.get_lab_capture(&id)? {
        return Ok(existing);
    }
    let title = request
        .title
        .filter(|v| !v.trim().is_empty())
        .unwrap_or_else(|| request.data_name.clone());
    let source_name = if request.metadata_json.is_some() {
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
fn now_ms() -> i64 {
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
}
