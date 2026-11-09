use libloading::{Library, Symbol};
use serde::{Deserialize, Serialize};
use std::ffi::{CStr, c_char, c_int, c_void};
use std::fmt::{Display, Formatter};

const USB_STRING_CAPACITY: usize = 256;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawUsbStrings {
    pub manufacturer: Option<String>,
    pub product: Option<String>,
    pub serial: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawReceiver {
    pub index: u32,
    pub name: Option<String>,
    pub usb: Result<RawUsbStrings, i32>,
}

pub trait RtlSdrEnumerator {
    fn enumerate_raw(&self) -> Result<Vec<RawReceiver>, ReceiverDiscoveryError>;
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IdentityQuality {
    UniqueSerial,
    DuplicateSerial,
    MissingSerial,
    DescriptorUnavailable,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SelectionField {
    UsbSerial,
    EnumerationIndex,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReceiverIdentity {
    pub quality: IdentityQuality,
    pub selection_field: SelectionField,
    pub selection_value: Option<String>,
    pub warning: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UsbDescriptor {
    pub manufacturer: Option<String>,
    pub product: Option<String>,
    pub serial: Option<String>,
    pub read_error: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReceiverDescriptor {
    pub index: u32,
    pub name: Option<String>,
    pub usb: UsbDescriptor,
    pub identity: ReceiverIdentity,
    #[serde(default, rename = "gainCapabilities", alias = "gain_capabilities")]
    pub gain_capabilities: Option<GainCapabilities>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GainCapabilities {
    pub tuner: Option<String>,
    pub supported_gains_db: Option<Vec<f64>>,
    pub read_error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReceiverScan {
    pub receivers: Vec<ReceiverDescriptor>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ReceiverDiscoveryError {
    LibraryUnavailable {
        message: String,
    },
    MissingApi {
        symbol: String,
    },
    #[allow(dead_code)]
    EnumerationFailed {
        message: String,
    },
}

impl Display for ReceiverDiscoveryError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::LibraryUnavailable { message } => {
                write!(formatter, "RTL-SDR library unavailable: {message}")
            }
            Self::MissingApi { symbol } => {
                write!(formatter, "RTL-SDR library is missing API symbol {symbol}")
            }
            Self::EnumerationFailed { message } => {
                write!(formatter, "RTL-SDR enumeration failed: {message}")
            }
        }
    }
}

impl std::error::Error for ReceiverDiscoveryError {}

pub fn discover_receivers<E: RtlSdrEnumerator>(
    enumerator: &E,
) -> Result<ReceiverScan, ReceiverDiscoveryError> {
    let raw_receivers = enumerator.enumerate_raw()?;
    let serial_counts = raw_receivers
        .iter()
        .filter_map(|receiver| receiver.usb.as_ref().ok()?.serial.as_deref())
        .filter(|serial| !serial.trim().is_empty())
        .fold(std::collections::HashMap::new(), |mut counts, serial| {
            *counts.entry(serial.to_owned()).or_insert(0usize) += 1;
            counts
        });

    let receivers = raw_receivers
        .into_iter()
        .map(|receiver| normalize_receiver(receiver, &serial_counts))
        .collect();

    Ok(ReceiverScan { receivers })
}

fn normalize_receiver(
    receiver: RawReceiver,
    serial_counts: &std::collections::HashMap<String, usize>,
) -> ReceiverDescriptor {
    let (usb, identity) = match receiver.usb {
        Ok(strings) => {
            let serial = strings
                .serial
                .clone()
                .filter(|value| !value.trim().is_empty());
            let quality = match serial.as_deref() {
                Some(value) if serial_counts.get(value) == Some(&1) => {
                    IdentityQuality::UniqueSerial
                }
                Some(_) => IdentityQuality::DuplicateSerial,
                None => IdentityQuality::MissingSerial,
            };
            let warning = match quality {
        IdentityQuality::UniqueSerial => None,
        IdentityQuality::DuplicateSerial => Some("USB serial is duplicated in this scan; selection is snapshot-only.".to_owned()),
        IdentityQuality::MissingSerial => Some("No non-empty USB serial was reported; selection uses the temporary scan index.".to_owned()),
        IdentityQuality::DescriptorUnavailable => None,
      };
            let selection_field = if matches!(quality, IdentityQuality::UniqueSerial) {
                SelectionField::UsbSerial
            } else {
                SelectionField::EnumerationIndex
            };
            let selection_value = if matches!(quality, IdentityQuality::UniqueSerial) {
                serial.clone()
            } else {
                Some(receiver.index.to_string())
            };
            (
                UsbDescriptor {
                    manufacturer: strings.manufacturer,
                    product: strings.product,
                    serial,
                    read_error: None,
                },
                ReceiverIdentity {
                    quality,
                    selection_field,
                    selection_value,
                    warning,
                },
            )
        }
        Err(error_code) => (
            UsbDescriptor {
                manufacturer: None,
                product: None,
                serial: None,
                read_error: Some(error_code),
            },
            ReceiverIdentity {
                quality: IdentityQuality::DescriptorUnavailable,
                selection_field: SelectionField::EnumerationIndex,
                selection_value: Some(receiver.index.to_string()),
                warning: Some(
                    "USB descriptors could not be read; selection uses the temporary scan index."
                        .to_owned(),
                ),
            },
        ),
    };

    ReceiverDescriptor {
        index: receiver.index,
        name: receiver.name,
        usb,
        identity,
        gain_capabilities: None,
    }
}

pub struct LibRtlSdrEnumerator {
    library_candidates: Vec<String>,
}

impl Default for LibRtlSdrEnumerator {
    fn default() -> Self {
        Self {
            library_candidates: vec!["librtlsdr.so.0".to_owned(), "librtlsdr.so".to_owned()],
        }
    }
}

impl LibRtlSdrEnumerator {
    fn load_library(&self) -> Result<Library, ReceiverDiscoveryError> {
        let mut last_error = None;
        for candidate in &self.library_candidates {
            // Loading the shared object is the only dynamic operation. Enumeration below
            // calls only the three read-only discovery APIs and never opens a device.
            match unsafe { Library::new(candidate) } {
                Ok(library) => return Ok(library),
                Err(error) => last_error = Some(format!("{candidate}: {error}")),
            }
        }
        Err(ReceiverDiscoveryError::LibraryUnavailable {
            message: last_error.unwrap_or_else(|| "no library candidates configured".to_owned()),
        })
    }
}

impl RtlSdrEnumerator for LibRtlSdrEnumerator {
    fn enumerate_raw(&self) -> Result<Vec<RawReceiver>, ReceiverDiscoveryError> {
        let library = self.load_library()?;
        let get_count: Symbol<unsafe extern "C" fn() -> u32> = unsafe {
            library.get(b"rtlsdr_get_device_count\0")
        }
        .map_err(|_| ReceiverDiscoveryError::MissingApi {
            symbol: "rtlsdr_get_device_count".to_owned(),
        })?;
        let get_name: Symbol<unsafe extern "C" fn(u32) -> *const c_char> = unsafe {
            library.get(b"rtlsdr_get_device_name\0")
        }
        .map_err(|_| ReceiverDiscoveryError::MissingApi {
            symbol: "rtlsdr_get_device_name".to_owned(),
        })?;
        let get_usb_strings: Symbol<
            unsafe extern "C" fn(u32, *mut c_char, *mut c_char, *mut c_char) -> c_int,
        > = unsafe { library.get(b"rtlsdr_get_device_usb_strings\0") }.map_err(|_| {
            ReceiverDiscoveryError::MissingApi {
                symbol: "rtlsdr_get_device_usb_strings".to_owned(),
            }
        })?;

        let count = unsafe { get_count() };
        let mut receivers = Vec::with_capacity(count as usize);
        for index in 0..count {
            let name = unsafe { c_string(get_name(index)) };
            let mut manufacturer = [0 as c_char; USB_STRING_CAPACITY];
            let mut product = [0 as c_char; USB_STRING_CAPACITY];
            let mut serial = [0 as c_char; USB_STRING_CAPACITY];
            let usb_result = unsafe {
                get_usb_strings(
                    index,
                    manufacturer.as_mut_ptr(),
                    product.as_mut_ptr(),
                    serial.as_mut_ptr(),
                )
            };
            let usb = if usb_result == 0 {
                Ok(RawUsbStrings {
                    manufacturer: buffer_string(&manufacturer),
                    product: buffer_string(&product),
                    serial: buffer_string(&serial),
                })
            } else {
                Err(usb_result)
            };
            receivers.push(RawReceiver { index, name, usb });
        }
        Ok(receivers)
    }
}

unsafe fn c_string(pointer: *const c_char) -> Option<String> {
    if pointer.is_null() {
        return None;
    }
    unsafe { CStr::from_ptr(pointer) }
        .to_str()
        .ok()
        .map(str::to_owned)
}

fn buffer_string(buffer: &[c_char; USB_STRING_CAPACITY]) -> Option<String> {
    let bytes = buffer.iter().map(|value| *value as u8).collect::<Vec<_>>();
    let end = bytes
        .iter()
        .position(|value| *value == 0)
        .unwrap_or(bytes.len());
    String::from_utf8(bytes[..end].to_vec())
        .ok()
        .filter(|value| !value.trim().is_empty())
}

#[tauri::command]
pub async fn list_rtl_sdr_receivers() -> Result<ReceiverScan, ReceiverDiscoveryError> {
    discover_receivers_with_capabilities_on_worker(LibRtlSdrEnumerator::default()).await
}

async fn discover_receivers_with_capabilities_on_worker(
    enumerator: LibRtlSdrEnumerator,
) -> Result<ReceiverScan, ReceiverDiscoveryError> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut scan = discover_receivers(&enumerator)?;
        attach_gain_capabilities(&mut scan);
        Ok(scan)
    })
    .await
    .map_err(|error| ReceiverDiscoveryError::EnumerationFailed {
        message: format!("read-only discovery worker failed: {error}"),
    })?
}

fn attach_gain_capabilities(scan: &mut ReceiverScan) {
    let Ok(library) = LibRtlSdrEnumerator::default().load_library() else {
        return;
    };
    type Device = *mut c_void;
    let open: Symbol<unsafe extern "C" fn(*mut Device, u32) -> c_int> = unsafe {
        match library.get(b"rtlsdr_open\0") {
            Ok(symbol) => symbol,
            Err(_) => return,
        }
    };
    let close: Symbol<unsafe extern "C" fn(Device) -> c_int> = unsafe {
        match library.get(b"rtlsdr_close\0") {
            Ok(symbol) => symbol,
            Err(_) => return,
        }
    };
    let tuner_type: Symbol<unsafe extern "C" fn(Device) -> c_int> = unsafe {
        match library.get(b"rtlsdr_get_tuner_type\0") {
            Ok(symbol) => symbol,
            Err(_) => return,
        }
    };
    let tuner_gains: Symbol<unsafe extern "C" fn(Device, *mut c_int) -> c_int> = unsafe {
        match library.get(b"rtlsdr_get_tuner_gains\0") {
            Ok(symbol) => symbol,
            Err(_) => return,
        }
    };
    for receiver in &mut scan.receivers {
        let mut device: Device = std::ptr::null_mut();
        let result = unsafe { open(&mut device, receiver.index) };
        if result != 0 || device.is_null() {
            receiver.gain_capabilities = Some(GainCapabilities { tuner: None, supported_gains_db: None, read_error: Some(format!("rtlsdr_open failed with {result}")) });
            continue;
        }
        let tuner = match unsafe { tuner_type(device) } {
            1 => Some("E4000".into()),
            2 => Some("FC0012".into()),
            3 => Some("FC0013".into()),
            4 => Some("FC2580".into()),
            5 => Some("R820T".into()),
            6 => Some("R828D".into()),
            _ => None,
        };
        let count = unsafe { tuner_gains(device, std::ptr::null_mut()) };
        let supported_gains_db = if count > 0 {
            let mut gains = vec![0; count as usize];
            let returned = unsafe { tuner_gains(device, gains.as_mut_ptr()) };
            if returned > 0 {
                gains.truncate(returned as usize);
                Some(gains.into_iter().map(|gain| gain as f64 / 10.0).collect())
            } else {
                None
            }
        } else {
            None
        };
        unsafe { close(device); }
        receiver.gain_capabilities = Some(GainCapabilities { tuner, supported_gains_db, read_error: None });
    }
}

pub(crate) fn attach_gain_capabilities_for_capture(scan: &mut ReceiverScan) {
    attach_gain_capabilities(scan);
}

async fn discover_receivers_on_worker<E>(
    enumerator: E,
) -> Result<ReceiverScan, ReceiverDiscoveryError>
where
    E: RtlSdrEnumerator + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(move || discover_receivers(&enumerator))
        .await
        .map_err(|error| ReceiverDiscoveryError::EnumerationFailed {
            message: format!("read-only discovery worker failed: {error}"),
        })?
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FakeEnumerator {
        result: Result<Vec<RawReceiver>, ReceiverDiscoveryError>,
    }

    impl RtlSdrEnumerator for FakeEnumerator {
        fn enumerate_raw(&self) -> Result<Vec<RawReceiver>, ReceiverDiscoveryError> {
            self.result.clone()
        }
    }

    fn receiver(index: u32, serial: Option<&str>) -> RawReceiver {
        RawReceiver {
            index,
            name: Some("RTL2838UHIDIR".to_owned()),
            usb: Ok(RawUsbStrings {
                manufacturer: Some("Test manufacturer".to_owned()),
                product: Some("Test product".to_owned()),
                serial: serial.map(str::to_owned),
            }),
        }
    }

    #[test]
    fn supports_zero_receivers() {
        let scan = discover_receivers(&FakeEnumerator { result: Ok(vec![]) }).unwrap();
        assert!(scan.receivers.is_empty());
    }

    #[test]
    fn marks_one_unique_serial_as_candidate_identity() {
        let scan = discover_receivers(&FakeEnumerator {
            result: Ok(vec![receiver(4, Some("ABC"))]),
        })
        .unwrap();
        assert_eq!(
            scan.receivers[0].identity.quality,
            IdentityQuality::UniqueSerial
        );
        assert_eq!(
            scan.receivers[0].identity.selection_field,
            SelectionField::UsbSerial
        );
    }

    #[test]
    fn serializes_tuner_capabilities_with_the_frontend_contract() {
        let mut scan = discover_receivers(&FakeEnumerator {
            result: Ok(vec![receiver(0, Some("E4000-TEST"))]),
        })
        .unwrap();
        scan.receivers[0].gain_capabilities = Some(GainCapabilities {
            tuner: Some("E4000".into()),
            supported_gains_db: Some(vec![-1.0, 14.0]),
            read_error: None,
        });
        let value = serde_json::to_value(scan.receivers[0].clone()).unwrap();
        assert_eq!(value["gainCapabilities"]["tuner"], "E4000");
        assert_eq!(value["gainCapabilities"]["supportedGainsDb"][1], 14.0);
        assert!(value.get("gain_capabilities").is_none());
    }

    #[test]
    fn keeps_two_distinct_serials_distinct() {
        let scan = discover_receivers(&FakeEnumerator {
            result: Ok(vec![receiver(0, Some("A")), receiver(1, Some("B"))]),
        })
        .unwrap();
        assert!(
            scan.receivers
                .iter()
                .all(|item| item.identity.quality == IdentityQuality::UniqueSerial)
        );
    }

    #[test]
    fn marks_duplicate_and_blank_serials_without_fabricating_identity() {
        let scan = discover_receivers(&FakeEnumerator {
            result: Ok(vec![
                receiver(0, Some("same")),
                receiver(1, Some("same")),
                receiver(2, Some("  ")),
            ]),
        })
        .unwrap();
        assert_eq!(
            scan.receivers[0].identity.quality,
            IdentityQuality::DuplicateSerial
        );
        assert_eq!(
            scan.receivers[1].identity.quality,
            IdentityQuality::DuplicateSerial
        );
        assert_eq!(
            scan.receivers[2].identity.quality,
            IdentityQuality::MissingSerial
        );
        assert_eq!(
            scan.receivers[2].identity.selection_value.as_deref(),
            Some("2")
        );
    }

    #[test]
    fn retains_partial_descriptors_and_read_errors() {
        let mut item = receiver(3, None);
        item.name = None;
        item.usb = Err(-3);
        let scan = discover_receivers(&FakeEnumerator {
            result: Ok(vec![item]),
        })
        .unwrap();
        assert_eq!(
            scan.receivers[0].identity.quality,
            IdentityQuality::DescriptorUnavailable
        );
        assert_eq!(scan.receivers[0].usb.read_error, Some(-3));
        assert!(scan.receivers[0].name.is_none());
    }

    #[test]
    fn models_backend_errors_without_panicking() {
        let error = discover_receivers(&FakeEnumerator {
            result: Err(ReceiverDiscoveryError::EnumerationFailed {
                message: "fake failure".to_owned(),
            }),
        })
        .unwrap_err();
        assert_eq!(
            error,
            ReceiverDiscoveryError::EnumerationFailed {
                message: "fake failure".to_owned()
            }
        );
    }

    #[test]
    fn preserves_changed_order_and_temporary_indices() {
        let first = discover_receivers(&FakeEnumerator {
            result: Ok(vec![receiver(0, Some("A")), receiver(1, Some("B"))]),
        })
        .unwrap();
        let second = discover_receivers(&FakeEnumerator {
            result: Ok(vec![receiver(0, Some("B")), receiver(1, Some("A"))]),
        })
        .unwrap();
        assert_eq!(first.receivers[0].usb.serial.as_deref(), Some("A"));
        assert_eq!(second.receivers[0].usb.serial.as_deref(), Some("B"));
    }

    #[test]
    fn runs_in_the_async_blocking_worker_path() {
        let scan = tauri::async_runtime::block_on(discover_receivers_on_worker(FakeEnumerator {
            result: Ok(vec![receiver(0, Some("WORKER-SERIAL"))]),
        }))
        .unwrap();
        assert_eq!(
            scan.receivers[0].usb.serial.as_deref(),
            Some("WORKER-SERIAL")
        );
    }

    #[test]
    #[ignore = "requires the local librtlsdr runtime and reports attached hardware"]
    fn probes_local_librtlsdr_without_opening_devices() {
        let raw = LibRtlSdrEnumerator::default().enumerate_raw().unwrap();
        println!("read-only librtlsdr enumeration: {raw:#?}");
    }
}
