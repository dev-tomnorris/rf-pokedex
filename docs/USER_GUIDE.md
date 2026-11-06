# RF Pokédex — User Guide and Intended Experience

**Version:** Product UX baseline, 2026-11-05; NOAA-first roadmap and accepted 007D-A/B1/B2.1/B2.2/B2.3/C3 research revision. This guide describes **both the currently working application** and the **approved future workflow**, clearly labeled.

## What RF Pokédex is for

Use RF Pokédex to make a radio expedition **purposeful, reproducible and educational**. We want approachable starting points without sacrificing expert information and controls.

### The core loop

1. **Choose a discovery goal.** Examples: find wireless sensors, listen to NOAA broadcasts, capture a weather satellite, investigate an unknown burst, or tune manually. Profiles suggest—but do not silently dictate—receiver and decoder settings.
2. **Scan, tune, listen or receive.** Select an SDR and appropriate processing engine. Preview actual band, center frequency, bandwidth/sample rate if supported, duration, hopping/dwell, antenna notes and any receiver conflict. Start with informed operator consent.
3. **Detect and decode.** See which information is measured RF activity, which is an actual decoder message, and which is a failure/no-output condition. A session may end with no decodes and still be valuable.
4. **Preserve the evidence.** Journal saves equipment, versions, frequency *actually monitored*, start/end, outcome, diagnostics, saved JSON and later artifacts or I/Q recordings. Unknown fields stay preserved; measurements and metadata remain separate from guesses.
5. **Investigate with DSP or ML.** Where raw I/Q exists, inspect the FFT, waterfall, timing, and repeat behavior. Compare unknown signals. A model proposes hypotheses with uncertainty, never silently overwrites observations.
6. **Catalog and learn.** You explicitly curate evidence-backed Collection specimens, optionally name and annotate them. Link multiple observations cautiously. A local Field Guide can eventually explain the evidence.
7. **Plan the next expedition.** Save comparison notes, revisit a band or receiver configuration, or attempt a satellite pass with better conditions.

> **Guided and Advanced use the same underlying evidence.** Guided mode makes sane recommendations; Advanced mode reveals/editable supported settings, logs and raw data. No separate simplified-only backend.

## What you can do today (P1 complete)

**Explore:** scan and select the Nooelec receiver; choose a validated **433.92 MHz**, **315 MHz**, or sequential **315 + 433.92 MHz** Wireless Sensor plan; adjust bounded duration, hop dwell and sample rate; then start/stop the supervised `rtl_433` experiment. The backend reports the effective plan, lifecycle, diagnostic evidence and live decodes if a supported transmitter is heard. The current default run is 60 seconds. The receiver has been hardware-tested; a successful physical sensor decode has not yet been observed.

**Guided native capture (Task 013 implementation):** switch Explore to **I/Q Capture**, scan and select a uniquely identified receiver, choose the FM 97.7 MHz or NOAA 162.450 MHz example (or enter a custom frequency), review `cu8` at 1.024 MS/s and a 1/5/10-second duration, then press **Start I/Q capture**. Nothing touches the receiver before that explicit action. A completed recording reports exact bytes, hash-backed persistence, endpoint/clipping symptoms, DC offset and amplitude statistics, then offers **Inspect spectrum and features in Laboratory**. These measurements describe the recording bytes; they do not prove local activity, gain failure, calibrated power, SNR, modulation or identity.

**Journal:** review real saved expeditions—even manually stopped or zero-decoding attempts—with receiver and decoder metadata and diagnostics. Entries survive a restart. Zero decodes do not create a discovery.

**Collection:** curate a legacy discovery from an actually saved real decoder observation, or curate an unidentified/tentative research specimen from authentic survey, I/Q or supported decoder evidence. Research specimens retain their human-authored name, uncertainty, evidence count and investigation link. Existing specimens are shown as already curated to prevent accidental duplicate promotion. Explicitly synthetic sample expedition data appear in a **separate read-only Sample Gallery**; they cannot be promoted into a real discovery.

**Explore Discovery (Task 007C implementation):** choose the measured survey mode after selecting a uniquely identified receiver, enter a bounded range and dwell, and inspect sequential native I/Q windows. The UI reports actual windows, samples, gaps, relative candidates and detector limitations. Candidate regions are not stations, devices, modulation or protocol identities. Select a candidate to prefill the existing I/Q Capture frequency, then switch deliberately to capture and open the verified recording in Laboratory. The native survey and handoff path has been hardware-accepted on the silver Nooelec SMArt XTR v5; this does not establish calibrated power, transmitter identity, modulation, protocol or continuous coverage. A quiet band must remain an honest empty result.

**Research Investigations (Task 007D-A/B1):** create a notebook around authentic saved evidence, attach survey candidates/I/Q captures/supported decoder records, add timestamped observations, hypotheses, questions and conclusions, and read the deterministic `field-guide-2` plus the typed `research-summary-1` Investigation at a glance. The glance answers what was observed, what the evidence may suggest, what remains unknown and one useful next step. Detailed findings expose measured values, units, fields, citations and source navigation; human research entries remain attributed and are never rewritten or verified by the software. The summary is not automatic signal identification.

**Guided experiments (Task 007D-B2.1/B2.2):** inside an investigation, review an application suggestion or choose **Manual plan**, edit the research question, purpose, proposed method, expected observations, limitations, notes and planned settings, then save the reviewed plan. For supported capture and survey plans, choose **Review proposed workflow** to inspect the stored settings before opening Explore; the receiver still requires a separate explicit start action. Existing linked captures open in Laboratory and survey sessions open in Journal using exact source IDs, with **Return to experiment** available. After a successful persisted workflow, return to the experiment and choose **Attach result**, review the authentic source, and confirm the v14 `output` evidence role. Missing, failed, canceled, incomplete, synthetic and duplicate sources are rejected, and attachment does not automatically complete the experiment. Later, reopen the investigation and record **In Progress**, **Completed**, **Inconclusive**, **Canceled** or **Failed** as a user-authored outcome where the lifecycle permits. A completed plan without a new authentic result is clearly reported as user completion, not proof that an intended RF signal was observed.

B2.1/B2.2/B2.3 store references to eligible authentic Journal, survey, decoder-observation or verified Laboratory evidence; they do not copy raw recordings or turn a plan, status or note into a measurement. SQLite schema v18 keeps experiment plans, SatDump imports, motivation/input/output/comparison evidence roles, timestamped history, deterministic comparison records, human learning and user-reported outcomes separate. From an experiment, choose two available authentic records as baseline and follow-up. RF Pokédex compares only stored compatible properties: frequency, capture sample rate/duration, and survey relative prominence where present. It reports limitations for quality warnings, missing processing metadata, differing sample formats/rates and the absence of durable FFT results. Relative prominence is never calibrated power or SNR, and no comparison establishes a shared transmitter. Save a human interpretation and next investigation separately; this does not change experiment status. B3 Collection learning progression remains deferred.

**Not yet available:** FM broadcast audio, SatDump processing/orchestration and imagery rendering, ML, autonomous assistant workflows, advanced recommendation prioritization and 007D-B3 Collection learning progression. Task 008 adds a bounded SatDump output-directory import inside Laboratory: it records JSON/CBOR metadata, empty or unparsed `.cadu` files, unsupported files, hashes and original paths without executing SatDump. A metadata-only import is not a successful decode. B2.3 comparison is implemented inside the existing experiment workspace, but still requires human acceptance. The offline Laboratory accepts the documented SigMF/raw-IQ subset and computes measured FFT/waterfall results; NOAA Weather Radio is available as a bounded backend path and has passed the first physical audible-reception acceptance test.

## Global AI research assistant (Tasks 007D-C1/C2/C3)

The assistant is available from every main workspace screen as a collapsible, resizable panel. It keeps conversations while navigating, stores messages in the local SQLite Journal, supports new conversation creation and explicit deletion, and streams responses with a Cancel action. The panel labels the current screen/record context and whether the next request uses Ollama or OpenAI.

Open **Settings → AI & Models** to select a provider. For Ollama, enter the server URL, choose **Discover models**, and select the exact installed model identifier. RF Pokédex does not pull, unload or terminate Ollama models. For a DGX Spark or Tailscale endpoint, use the reachable URL and prefer HTTPS when traffic leaves the trusted local machine. For OpenAI, enter an API key and model identifier, save, then use **Test connection**. The key is stored only in the operating system credential store by Rust; it is not written to SQLite, localStorage or logs. If the OS credential store is unavailable, saving the key fails rather than silently using plaintext.

C1 sends only the current chat message and a bounded number/size of prior complete chat messages. C2 adds a visible **share bounded records** control. When enabled, Rust retrieves bounded projections from existing SQLite records and shows the source list before transmission. Current-screen context has its own checkbox and can be excluded. Ollama is the intended local/private-network path; cloud research sharing is off by default and must be explicitly enabled per request. Raw I/Q arrays, large artifacts, API keys and unrelated database content are not sent.

The assistant is an untrusted conversational aid, not a measurement authority. C2 provides `find_investigations`, `read_investigation`, `find_evidence`, `read_evidence` and `list_collection` as Rust-owned, bounded, read-only capabilities. Invalid tool names/arguments and invalid citations are rejected. Retrieved records are labeled as instrument-derived, user-authored, deterministic, or unknown. Relative FFT prominence is never presented as calibrated received power or SNR, and frequency proximity never proves a shared transmitter. Models without tool calling receive deterministic context assistance rather than a false claim that a tool ran.

When the selected Ollama model supports tool calls, C3 shows each bounded read
that actually ran. The assistant can inspect the receiver inventory and prepare
one focused native I/Q proposal from the evidence. The proposal card labels the
frequency, verified 1.024 MS/s cu8 sample rate, duration, receiver serial,
purpose and limitations. **Approve & Start** is disabled until a receiver serial
is present; Rust validates the proposal before showing the card, then rechecks
the investigation, receiver and exact supported settings immediately before
issuing a single-use approval. Invalid values produce a correction message and
no approval card. Only that approved request enters the existing supervised
`rtl_sdr` capture path. Rejection, stale approval, receiver changes,
cancellation and failure cannot be replayed as success. Proposal cards are
temporary UI state and disappear on app restart; conversations persist, but a
pending proposal is not recovered. A genuine completed capture is opened in
Laboratory; no capture record, experiment conclusion or transmitter identity is
created by the assistant.

## Example future expeditions

### A. Wireless sensors (first guided profile)

1. Select **Wireless Sensors** and a detected receiver.
2. Pick **433.92 MHz**, **315 MHz**, or a supported sequential hopping preset; see actual dwell/coverage rather than a vague “scan everything.”
3. Inspect the generated `rtl_433` settings. Advanced users may set a validated duration, hop dwell where applicable, and supported sample-rate control.
4. Start and observe supported decoded messages. Review raw JSON and any diagnostic failures.
5. Journal saves the exact profile/settings and outcome. A real saved observation can be curated into Collection. Silence remains a valid record.

### B. NOAA Weather Radio (next real-use milestone: Task 006)

**First-session goal:** Hear a real broadcast **inside RF Pokédex**, not just see an active audio process. The Weather Radio mode exposes the verified 162.450 MHz NFM plan and persists attempts. A real audible session has now been verified; future sessions still distinguish process status from user-confirmed reception.

1. Select **Weather Radio** and the available XTR RTL-SDR receiver. First milestone defaults to the previously heard **162.450 MHz** local broadcast, with transparent frequency and NFM mode settings.
2. Press **Listen**. RF Pokédex starts a verified, bounded NFM demodulation/audio path and sends real received audio to an explicitly selected or documented playback path. Show listening/starting/error/stop status accurately; voice audio is **not** `rtl_433` sensor JSON.
3. Adjust only the supported controls, inspect settings and diagnostics, and stop/release the receiver. If SDR++ or another program owns it, release it first.
4. Inspect the Journal record: receiver, exact frequency, demodulation mode, backend/tool version when known, elapsed time and meaningful outcome. A voice reception does not automatically create a curated Wireless Sensor discovery.
5. **Later enhancement:** select/check the seven standard NOAA channels (162.400, .425, .450, .475, .500, .525 and .550 MHz), optional bounded audio recording and potential SAME-alert decoding. Do not claim all channels were monitored continuously.

**Important:** A successful 162.450 MHz reception in RF Pokédex is evidence for that controlled session, **not a guarantee of reception on every attempt**. Process liveness alone still does not prove that speech was heard.

### Spectrum Laboratory (Task 007)

The Laboratory is the accepted offline I/Q investigation workspace: import a documented SigMF recording or explicitly configured raw `cu8`/`cf32_le` file, inspect a *measured* FFT/waterfall, replay signal analysis and preserve evidence suitable for future ML. It is distinct from receiving/playing NOAA audio and does not acquire live RF. Task 007 was hardware-accepted with an authentic 1-second Nooelec SMArt XTR v5 `cu8` capture at 1,024,000 samples/second; the measured +100,000 Hz peak was consistent with the declared 162.350 MHz tuned center.

The recent human-reviewed 97.7 MHz capture displayed extensive sample saturation in Laboratory. Treat this as a data-quality investigation item requiring review of gain, sample representation and capture conditions; it is not evidence for a particular transmitter and does not automatically invalidate the experiment handoff or authentic file provenance.

### Research handoff recovery (Task 007D-B2.2)

Use the genuine saved investigation rather than a synthetic fixture:

1. Open **Investigations** and select the saved experiment.
2. Use **Open evidence** on an existing I/Q capture or originating survey. Laboratory and Journal show **Return to experiment**.
3. For a new supported capture or survey, choose **Review proposed workflow**, inspect the proposed frequency/range, duration, pass count and sample rate, then open Explore.
4. Select the receiver and press the existing Explore start button yourself. Ownership, cancellation, timeout and process cleanup remain controlled by the existing Rust backend.
5. After a successful persisted result, return to the experiment and choose **Attach result**. Confirm the exact source ID and provenance before saving.
6. Reopen after restart to verify the output role and history. The experiment status remains independently user-controlled.

Opening a capture or attaching it does not compare evidence, identify a transmitter, or automatically complete a hypothesis. B2.3 comparison is available inside the experiment workspace; B3 Collection progression remains deferred.

### C. Satellite pass (planned Orbital/SatDump)

1. Choose **Orbital**, a supported satellite, a predicted pass and processing profile. Check the prediction's TLE freshness and equipment assumptions.
2. Select a receiver and appropriate antenna (e.g. the planned 137 MHz QFH for Meteor downlinks), then authorize a SatDump-managed live pass.
3. Save SatDump logs and valid artifacts. A failed pass with no image belongs in Journal, not a fabricated image gallery.
4. Open products in the satellite gallery, compare previous attempts, and inspect failures or quality measurements.
5. **You do not need the QFH to test offline import or processing of existing valid files.** No successful Meteor imagery has yet been captured in this project.

### D. Unknown signal → Laboratory → ML (planned)

1. Select **Unknown Signals** or manually choose a frequency window.
2. Acquire bounded, explicitly formatted I/Q samples; retain rate, center frequency, receiver, gain, timing and file checksums.
3. See **FFT/power spectrum** (frequency-domain content), **waterfall** (spectrum over time), and **time-domain amplitude**. Find candidate bursts using a measurable threshold.
4. Annotate duration, occupied bandwidth, burst repetition and noise context. Replay the exact recording and change DSP parameters reproducibly.
5. Later cluster similar recordings or score anomalies against a measured baseline; confirm uncertain findings with new captures.
6. Curate evidence, not model certainty. The model result is a *suggestion* until verified.

## Glossary in practice

- **Radio frequency / center frequency:** what part of the spectrum is being tuned (e.g. 433.92 MHz).
- **Mode / decoder:** how the tuned radio measurements are interpreted (NFM voice, sensor protocol, satellite LRPT, etc.). **Frequency alone is insufficient.**
- **DSP:** mathematical operations on sampled signal data; e.g. FFT, filtering, energy estimates, demodulation.
- **I/Q capture:** raw complex sample pairs; enough information for reproducible offline analysis if format/rate/frequency are recorded.
- **Spectrum:** power or amplitude as a function of frequency for a measured sample window.
- **Waterfall:** a history of repeated spectra over time, not evidence of a device identity.
- **ML:** learns statistical patterns from real measured/derived data; a classifier suggestion is not automatically a protocol decode.
- **LLM/AI Field Guide:** uses structured logs/data to explain and teach; should cite evidence and admit uncertainty.

See the full [RF Glossary](RF_GLOSSARY.md) and [ML/AI Research Plan](ML_AI_RESEARCH_PLAN.md).

## Technical transparency and controls

A guided experience must expose **Advanced Details** for selected receiver identity, source/engine version, effective commands/settings (with secrets excluded), sample rate, configured frequency schedule, dwell where applicable, the distinction between configured schedule and measured time-on-frequency, elapsed run, diagnostics, raw evidence, data lineage and relevant limitations. Unsupported controls are visibly unavailable, not made to look functional.

No acquisition when another process holds a receiver; no claims of continuously watching frequencies while hopping; no automatic device identity from a protocol `model`; no fabricated quality scores. Work offline without the DGX whenever possible.

## Safety and storage

Local-first, passive reception only. Avoid collecting or sharing private communications. Protect recordings and exact location metadata as user-controlled data. Large I/Q/audio/image artifacts belong on disk with SQLite references; ask before creating large captures or deleting evidence.
