use crate::storage::{JournalStore, SatDumpImport};
use ciborium::de::from_reader;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
use tauri::State;

const MAX_FILES: usize = 256;
const MAX_TOTAL_BYTES: usize = 64 * 1024 * 1024;
const MAX_METADATA_BYTES: usize = 256 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SatDumpFile {
    pub file_id: String,
    pub relative_path: String,
    pub source_path: String,
    pub byte_size: usize,
    pub data_sha256: String,
    pub kind: String,
    pub status: String,
    pub metadata_json: Option<String>,
    pub product_type: Option<String>,
    pub product_instrument: Option<String>,
    pub decoded_product: bool,
    pub image_product: bool,
    pub available: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportRequest {
    pub directory_path: String,
    pub source_kind: Option<String>,
}

pub fn import_directory(
    store: &JournalStore,
    request: ImportRequest,
) -> Result<SatDumpImport, String> {
    let root = fs::canonicalize(&request.directory_path)
        .map_err(|e| format!("SatDump directory could not be opened: {e}"))?;
    if !root.is_dir() {
        return Err("SatDump import requires a directory.".into());
    }
    let source_kind = request
        .source_kind
        .unwrap_or_else(|| "user_captured_satdump".into());
    if !matches!(
        source_kind.as_str(),
        "user_captured_satdump" | "external_reference" | "synthetic_test_fixture"
    ) {
        return Err("Unsupported SatDump evidence source kind.".into());
    }
    let mut paths = Vec::new();
    let mut scan_unknowns = Vec::new();
    collect_files(&root, &root, &mut paths, &mut scan_unknowns)?;
    paths.sort_by(|a, b| a.0.cmp(&b.0));
    let mut total_bytes = 0usize;
    let mut files = Vec::new();
    let mut manifest = Sha256::new();
    manifest.update(source_kind.as_bytes());
    for (relative, path) in paths {
        let metadata = fs::symlink_metadata(&path)
            .map_err(|e| format!("Could not inspect {relative}: {e}"))?;
        let size = usize::try_from(metadata.len())
            .map_err(|_| format!("File is too large: {relative}"))?;
        if total_bytes.saturating_add(size) > MAX_TOTAL_BYTES {
            return Err(format!(
                "SatDump directory exceeds the {} MiB bounded scan limit.",
                MAX_TOTAL_BYTES / 1024 / 1024
            ));
        }
        total_bytes += size;
        let bytes = fs::read(&path).map_err(|e| format!("Could not read {relative}: {e}"))?;
        let digest = hash(&bytes);
        manifest.update(relative.as_bytes());
        manifest.update(digest.as_bytes());
        files.push(inspect_file(&root, &relative, &path, size, digest, bytes));
    }
    let import_id = format!("satdump-{}", hash(&manifest.finalize())[..16].to_owned());
    let total_files = files.len();
    let supported_files = files
        .iter()
        .filter(|file| file.status != "unsupported")
        .count();
    let decoded_product_count = files.iter().filter(|file| file.decoded_product).count();
    let image_product_count = files.iter().filter(|file| file.image_product).count();
    let mut unknowns = scan_unknowns;
    unknowns.extend(files.iter().filter_map(|file| file.error.clone()));
    if total_files == 0 {
        unknowns.push("The selected directory contains no regular files.".into());
    }
    if decoded_product_count == 0 {
        unknowns.push(
            "No decoded SatDump product was established from the supported metadata files.".into(),
        );
    }
    let import = SatDumpImport {
        import_id,
        source_path: root.to_string_lossy().into_owned(),
        source_kind,
        imported_at_ms: now_ms(),
        total_files,
        supported_files,
        decoded_product_count,
        image_product_count,
        unknowns,
        files,
    };
    store.save_satdump_import(&import)
}

fn collect_files(
    root: &Path,
    directory: &Path,
    output: &mut Vec<(String, PathBuf)>,
    unknowns: &mut Vec<String>,
) -> Result<(), String> {
    let entries =
        fs::read_dir(directory).map_err(|e| format!("SatDump directory is unreadable: {e}"))?;
    for entry in entries {
        if output.len() >= MAX_FILES {
            unknowns.push(format!("Scanning stopped at the {MAX_FILES}-file limit."));
            break;
        }
        let entry = entry.map_err(|e| format!("Could not enumerate SatDump output: {e}"))?;
        let path = entry.path();
        let metadata = fs::symlink_metadata(&path)
            .map_err(|e| format!("Could not inspect SatDump entry: {e}"))?;
        if metadata.file_type().is_symlink() {
            unknowns.push(format!("Skipped symlink: {}", path.display()));
            continue;
        }
        if metadata.is_dir() {
            collect_files(root, &path, output, unknowns)?;
            continue;
        }
        if metadata.is_file() {
            let relative = path
                .strip_prefix(root)
                .map_err(|_| "SatDump path escaped selected directory.".to_string())?
                .to_string_lossy()
                .replace('\\', "/");
            output.push((relative, path));
        }
    }
    Ok(())
}

fn inspect_file(
    root: &Path,
    relative: &str,
    path: &Path,
    size: usize,
    digest: String,
    bytes: Vec<u8>,
) -> SatDumpFile {
    let lower = relative.to_ascii_lowercase();
    let (kind, supported) = if lower.ends_with("product.cbor") {
        ("product_metadata", true)
    } else if lower.ends_with("dataset.json") {
        ("dataset_metadata", true)
    } else if lower.ends_with("telemetry.json") {
        ("telemetry_metadata", true)
    } else if [".png", ".jpg", ".jpeg", ".tif", ".tiff"]
        .iter()
        .any(|ext| lower.ends_with(ext))
    {
        ("candidate_product_file", true)
    } else if lower.ends_with(".cadu") {
        ("cadu_frames", true)
    } else {
        ("unsupported", false)
    };
    let mut file = SatDumpFile {
        file_id: format!("file-{digest}"),
        relative_path: relative.into(),
        source_path: path.to_string_lossy().into_owned(),
        byte_size: size,
        data_sha256: digest,
        kind: kind.into(),
        status: if supported {
            "present".into()
        } else {
            "unsupported".into()
        },
        metadata_json: None,
        product_type: None,
        product_instrument: None,
        decoded_product: false,
        image_product: false,
        available: true,
        error: None,
    };
    if !supported {
        return file;
    }
    if lower.ends_with(".cadu") {
        if size == 0 {
            file.status = "empty".into();
            file.error = Some(format!(
                "{relative} is empty; this is not evidence of recovered frames."
            ));
        } else {
            file.status = "frame_bytes_present_unparsed".into();
            file.error = Some(format!(
                "{relative} contains bytes, but frame decoding is not implemented in this increment."
            ));
        }
        return file;
    }
    if size > MAX_METADATA_BYTES {
        file.status = "metadata_too_large".into();
        file.error = Some(format!("{relative} exceeds the bounded metadata size."));
        return file;
    }
    let parsed = if lower.ends_with("product.cbor") {
        from_reader::<Value, _>(bytes.as_slice()).map_err(|e| e.to_string())
    } else {
        serde_json::from_slice::<Value>(&bytes).map_err(|e| e.to_string())
    };
    match parsed {
        Ok(value) => {
            file.metadata_json = serde_json::to_string(&value).ok();
            if lower.ends_with("product.cbor") {
                file.product_type = value.get("type").and_then(Value::as_str).map(str::to_owned);
                file.product_instrument = value
                    .get("instrument")
                    .and_then(Value::as_str)
                    .map(str::to_owned);
                file.decoded_product =
                    file.product_type.is_some() && file.product_instrument.is_some();
                file.image_product = file.product_type.as_deref() == Some("image");
                file.status = if file.decoded_product {
                    "recognized_product_metadata".into()
                } else {
                    "metadata_only_incomplete".into()
                };
                if !file.decoded_product {
                    file.error = Some(
                        "product.cbor decoded, but its product type or instrument was not present."
                            .into(),
                    );
                }
            } else {
                file.status = "recognized_metadata".into();
            }
        }
        Err(error) => {
            file.status = "malformed_metadata".into();
            file.error = Some(format!("{relative} could not be parsed safely: {error}"));
        }
    }
    let _ = root;
    file
}

fn hash(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    format!("{:x}", hasher.finalize())
}
fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|v| v.as_millis() as i64)
        .unwrap_or(0)
}

#[tauri::command]
pub async fn import_satdump_directory(
    state: State<'_, JournalStore>,
    request: ImportRequest,
) -> Result<SatDumpImport, String> {
    let store = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || import_directory(&store, request))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn list_satdump_imports(
    state: State<'_, JournalStore>,
) -> Result<Vec<SatDumpImport>, String> {
    let store = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || store.list_satdump_imports())
        .await
        .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn temp_dir(name: &str) -> PathBuf {
        let path =
            std::env::temp_dir().join(format!("rf-pokedex-satdump-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        path
    }

    #[test]
    fn empty_cadu_and_metadata_only_are_not_successful_decode() {
        let root = temp_dir("empty");
        fs::write(root.join("a.cadu"), []).unwrap();
        fs::write(root.join("dataset.json"), br#"{"satellite":"unknown"}"#).unwrap();
        let store = JournalStore::open_for_test(root.with_extension("sqlite")).unwrap();
        let result = import_directory(
            &store,
            ImportRequest {
                directory_path: root.to_string_lossy().into(),
                source_kind: None,
            },
        )
        .unwrap();
        assert_eq!(result.decoded_product_count, 0);
        assert!(result.files.iter().any(|file| file.status == "empty"));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn malformed_json_and_duplicate_manifest_are_safe() {
        let root = temp_dir("malformed");
        let mut file = fs::File::create(root.join("telemetry.json")).unwrap();
        file.write_all(b"{").unwrap();
        let store = JournalStore::open_for_test(root.with_extension("sqlite")).unwrap();
        let request = ImportRequest {
            directory_path: root.to_string_lossy().into(),
            source_kind: Some("external_reference".into()),
        };
        let first = import_directory(&store, request.clone()).unwrap();
        let second = import_directory(&store, request).unwrap();
        assert_eq!(first.import_id, second.import_id);
        assert_eq!(store.list_satdump_imports().unwrap().len(), 1);
        assert_eq!(first.files[0].status, "malformed_metadata");
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn recognized_product_manifest_is_metadata_not_image_reception() {
        let root = temp_dir("product");
        fs::write(root.join("dataset.json"), br#"{"pipeline":"meteor_m2-x"}"#).unwrap();
        let mut bytes = Vec::new();
        ciborium::ser::into_writer(
            &serde_json::json!({"type":"image","instrument":"meteor","product_source":"M2-4"}),
            &mut bytes,
        )
        .unwrap();
        fs::write(root.join("product.cbor"), bytes).unwrap();
        fs::write(root.join("image.png"), [0u8, 1, 2]).unwrap();
        let store = JournalStore::open_for_test(root.with_extension("sqlite")).unwrap();
        let result = import_directory(
            &store,
            ImportRequest {
                directory_path: root.to_string_lossy().into(),
                source_kind: None,
            },
        )
        .unwrap();
        assert_eq!(result.decoded_product_count, 1);
        assert_eq!(result.image_product_count, 1);
        assert!(
            result
                .files
                .iter()
                .any(|file| file.status == "recognized_product_metadata")
        );
        assert!(
            !result
                .unknowns
                .iter()
                .any(|item| item.contains("successful"))
        );
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn bounded_scan_and_missing_source_are_visible() {
        let root = temp_dir("bounds");
        for index in 0..(MAX_FILES + 4) {
            fs::write(root.join(format!("file-{index}.bin")), [0u8]).unwrap();
        }
        let store = JournalStore::open_for_test(root.with_extension("sqlite")).unwrap();
        let result = import_directory(
            &store,
            ImportRequest {
                directory_path: root.to_string_lossy().into(),
                source_kind: None,
            },
        )
        .unwrap();
        assert_eq!(result.total_files, MAX_FILES);
        assert!(
            result
                .unknowns
                .iter()
                .any(|item| item.contains("file limit"))
        );
        let first_path = root.join(&result.files[0].relative_path);
        fs::remove_file(first_path).unwrap();
        let reloaded = store.list_satdump_imports().unwrap();
        assert!(
            !reloaded[0]
                .files
                .iter()
                .find(|file| file.file_id == result.files[0].file_id)
                .unwrap()
                .available
        );
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn source_labels_remain_distinct_and_missing_directory_fails() {
        let root = temp_dir("sources");
        fs::write(root.join("dataset.json"), b"{} ").unwrap();
        let store = JournalStore::open_for_test(root.with_extension("sqlite")).unwrap();
        let directory_path = root.to_string_lossy().into_owned();
        let captured = import_directory(
            &store,
            ImportRequest {
                directory_path: directory_path.clone(),
                source_kind: Some("user_captured_satdump".into()),
            },
        )
        .unwrap();
        let external = import_directory(
            &store,
            ImportRequest {
                directory_path: directory_path.clone(),
                source_kind: Some("external_reference".into()),
            },
        )
        .unwrap();
        let fixture = import_directory(
            &store,
            ImportRequest {
                directory_path: directory_path.clone(),
                source_kind: Some("synthetic_test_fixture".into()),
            },
        )
        .unwrap();
        assert_ne!(captured.import_id, external.import_id);
        assert_ne!(external.import_id, fixture.import_id);
        assert_eq!(store.list_satdump_imports().unwrap().len(), 3);
        assert!(
            import_directory(
                &store,
                ImportRequest {
                    directory_path: root.join("missing").to_string_lossy().into(),
                    source_kind: None
                }
            )
            .is_err()
        );
        let _ = fs::remove_dir_all(root);
    }
}
