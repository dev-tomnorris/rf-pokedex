# Task 007D-B — Guided Research and Learning

**Status:** B1, B2.1 and B2.2 complete and human-accepted on Omarchy. B2.3 is implemented pending its separate human acceptance gate; B3 remains deferred.

**Depends on:** accepted Task 007D-A, Task 007C bounded discovery, Task 007B
native I/Q capture, Task 007 Laboratory, and the existing SQLite Journal and
Collection contracts.

## Purpose

Task 007D-A makes an investigation durable. Task 007D-B should make it
understandable and actionable without turning RF Pokédex into an automatic
classifier. The user should be able to answer, from one investigation:

- What did the saved records actually measure?
- Which interpretations are application-derived suggestions, and which are my
  own notes or conclusions?
- What remains unknown or contradictory?
- What bounded next measurement would reduce a specific uncertainty?
- What changed after that measurement, without claiming that two observations
  came from the same physical transmitter?

The milestone is a guided learning layer over authentic evidence already
supported by the application. It does not add a decoder, a new receiver
backend, a classifier, an LLM, or a general experiment scheduler.

## Existing baseline

The accepted 007D-A implementation provides:

- `investigations`, timestamped `research_entries`, and typed
  `investigation_evidence` links in SQLite schema v13, extended by B2.1's
  non-destructive schema v14 experiment tables.
- Authentic source references for Journal sessions, live decoder observations,
  live survey candidates, and verified non-synthetic Laboratory captures.
- Versioned deterministic `field-guide-2` cards with measured, may-suggest,
  unknown, and next-experiment sections.
- Human-curated unidentified or tentative Collection specimens linked to an
  investigation and authentic source IDs.
- Exact source navigation to Journal, Explore survey evidence, and Laboratory.

The B1 summary now synthesizes linked measurements into one investigation view.
B2.1 adds durable reviewed experiment plans, explicit lifecycle history and
user-reported outcomes inside the investigation view. B2.2 adds reviewed,
user-started handoffs and explicit authentic output attachment without changing
experiment status. Evidence comparison, recommendation ranking and a
specimen's complete research history remains B3 work; B2.3 comparison and learning are implemented below.

## B1 completion

The B1 implementation adds a deterministic, read-only `research-summary-1`
projection to the existing v13 investigation detail. It provides structured
measured facts with values, units, fields and stable source citations;
application-derived interpretations; explicit unknowns and limitations;
contract-level metadata conflicts; and suggested next steps. The Investigation
workspace presents an accessible **Investigation at a glance** view above the
expandable technical findings. Human-authored entries remain attributed and are
not promoted into software-confirmed findings.

B1 was accepted against the genuine persisted 97.7 MHz investigation evidence
on Omarchy. The existing 433.92 MHz repeated-survey pattern remains supported
as an unidentified, bounded investigation; no transmitter, station, protocol,
modulation or continuous-transmission claim is made. No schema migration was
required; existing v13 records and source links remain unchanged.

## B2.1 completion — durable guided experiment planning

B2.1 was implemented and human-accepted on Omarchy. From an existing
investigation, the user can review an application suggestion or create a manual
plan, edit the question, purpose, proposed method, expected observations,
limitations, notes and planned settings, then save the plan for later review.
The interface shows existing related plans so repeated work is visible without
introducing a recommendation-ranking engine.

SQLite schema v14 adds these normalized tables:

- `research_experiments`: investigation link, reviewed template/version,
  question and plan text, planned settings, lifecycle status and timestamps.
- `experiment_evidence`: role-based references to allowlisted authentic source
  IDs; raw recordings and source facts are not copied.
- `experiment_history`: append-only status and review events with timestamps.
- `experiment_outcomes`: user-reported outcome text and explicit evidence state.

The supported B2.1 lifecycle is `planned` → `in_progress` → one of
`completed`, `inconclusive`, `canceled` or `failed`; a planned experiment may
also be canceled. A completed status is not a measurement and does not prove
that the intended RF signal was observed. Authentic measurements remain in
their existing Journal, survey or verified Laboratory records. Synthetic
fixtures are ineligible as experiment evidence.

The v14 migration preserves existing investigations, entries, evidence,
Journal history, captures and Collection specimens. It validates compatible
experiment tables when a historical database has a stale version marker,
rejects partial/incompatible schemas, checks foreign-key/integrity state and
advances the version only after successful validation. Failed migration work
remains transactional.

## B2.2 completion — guided acquisition and evidence handoffs

B2.2 is implemented over the existing SQLite v14, Explore, native I/Q capture,
Journal and Laboratory contracts. Saved experiments now expose bounded planned
settings, exact source navigation and an experiment return context. Opening a
workflow does not start the receiver; the user must explicitly authorize the
existing Explore acquisition.

New output attachment is explicit and separate from motivation/input evidence.
The backend validates source existence, terminal acquisition outcome,
non-synthetic provenance and verified Laboratory integrity in a transaction. It
rejects missing, incomplete, failed, canceled, synthetic and duplicate output
links. Attaching an output writes the v14 `output` role and append-only history;
it does not change experiment lifecycle status or overwrite prior links.

The genuine 97.7 MHz investigation was human-tested on Omarchy. A native I/Q
capture centered at 97,700,000 Hz opened in Laboratory with authentic sample
data and remained distinct from experiment completion. Laboratory review also
reported extensive sample saturation in the recent capture. This is a
data-quality investigation item, not evidence of a transmitter identity and not
an automatic B2.2 failure.

Cancellation, receiver ownership conflicts, process failures, incomplete
outputs and interrupted navigation remain truthful acquisition or Journal
outcomes; they cannot be attached as completed RF output.

## B2.3 implementation

The B2.3 slice now provides:

- a comparison workspace inside the existing experiment interface;
- baseline/follow-up selection restricted to available authentic stored evidence;
- deterministic property-specific assessment (`comparable`, `limited`, `not_comparable`, or `insufficient_information`);
- stored metadata differences for frequency, Laboratory sample rate/duration, and survey-relative prominence where both values exist;
- explicit quality, provenance, processing-parameter and missing-durable-analysis limitations;
- deterministic next-investigation recommendations with rationale; and
- additive v17 persistence for comparison provenance and a separate human-authored learning record.

Recommendation prioritization/suppression after repeated attempts remains future work. B2.3 never changes experiment lifecycle status or infers a shared transmitter.

## Scope and non-goals

### In scope

1. **B1 — Evidence-driven explanations:** one coherent, citation-backed
   investigation summary assembled from available linked evidence and reviewed
   deterministic rules.
2. **B2 — Guided experiments:** bounded recommendations and user-started
   handoffs into the existing Explore survey, native I/Q capture, or Laboratory
   workflows, with durable experiment history and explicit before/after
   comparison.
3. **B3 — Collection and learning progression:** richer specimen detail,
   separate source-identity and signal-family presentation, investigation
   history, provenance, and updates as research progresses.

### Explicitly out of scope

- Automatic signal, station, device, protocol, modulation, location, or
  transmitter identity.
- Automatic Collection promotion, automatic confidence scores, probabilities,
  rankings presented as confidence, or identity inferred from frequency/model
  similarity.
- New acquisition engines, continuous monitoring, arbitrary receiver control,
  parallel receiver ownership, or unbounded experiment scheduling.
- SatDump, SDR++, audio recording, decoder-plugin work, ML models, clustering,
  anomaly detection, or RF-specific ML goals.
- Local LLM inference or remote AI services. The structured contracts produced
  here are inputs to the proposed 007D-C milestone, not an implementation of
  it.
- Claims that repeated observations share a physical transmitter. Repeated
  frequency, time, shape, or decoder output is recurrence evidence only.

## Intended user experience

### Investigation landing

Selecting an investigation opens a research workspace with four visible
sections:

1. **Investigation summary:** a short evidence-backed narrative and a compact
   state strip showing linked source counts, available/unavailable sources,
   data-quality limitations, and identity state.
2. **What is measured:** facts grouped by source and time, each with a source
   citation and an `Open source` action.
3. **What it may suggest / what remains unknown:** derived interpretations and
   limitations are visibly separate from human entries. Contradictions are
   called out rather than averaged away.
4. **Next experiments:** reviewed recommendations, why each is relevant, what
   it could reveal, its bounded plan, and an action to continue in Explore or
   Laboratory.

The existing chronological notebook remains available as the human research
record. The summary is a view derived from linked evidence and versioned rules;
it does not rewrite or reorder human entries.

### Experiment handoff

The user chooses a recommended experiment, reviews:

- the question it addresses;
- the exact existing workflow it will open;
- requested and effective settings once the backend resolves them;
- estimated bounded duration/resources;
- receiver ownership implications;
- the evidence that motivated it; and
- what a result would and would not establish.

The user must explicitly start the existing workflow. A recommendation alone is
not a measurement. If the receiver is unavailable, ownership is uncertain, or
the workflow fails, the experiment history records that outcome without
claiming evidence was collected.

After completion, the user may attach the new authentic result to the
investigation and compare it with selected earlier evidence. The comparison
must use language such as “the selected observations differ in...” and never
“the transmitter changed” or “this is the same transmitter.”

### Specimen detail

Opening a Collection research specimen shows:

- the user-authored specimen name and notes;
- **source identity state**: unknown or tentative, with any user-authored basis;
- **signal-family label**: optional human-authored label, explicitly not an
  automatic classification;
- linked investigation and current research status;
- evidence timeline with source type, exact IDs, provenance, availability and
  source navigation;
- derived summaries and comparisons with citations;
- human hypotheses, observations, questions and conclusions; and
- the latest recommended next experiment.

Unknown identity remains a useful and prominent state. A specimen can gain
evidence and learning history without changing identity status.

## B1 — Evidence-driven explanations

### Summary contract

Add an investigation summary projection, returned alongside the existing
`fieldGuideVersion`, `fieldGuide`, entries, and evidence. The projection should
contain typed sections rather than one unstructured paragraph:

- `measuredFacts`: statements derived directly from linked source fields;
- `interpretations`: deterministic application-derived suggestions;
- `unknowns`: explicit missing, unsupported, or unresolved claims;
- `contradictions`: incompatible or non-comparable observations;
- `recommendations`: experiment IDs with rationale and citations;
- `citations`: stable source type/ID and, where available, source field or
  derived-record reference; and
- `summaryVersion` and `generatedAt`/source revision information sufficient to
  explain why the projection changed.

Each statement has a stable local ID, a statement kind, display text, and one
or more citations. A statement without an eligible citation is not emitted as
an evidence-derived fact. Human research entries are not citations for
measured RF facts unless the UI labels them as human-authored notes.

The UI may render a readable narrative from these typed rows, but the typed
rows remain the authority for testing, source navigation, and future 007D-C
grounding.

### Rule behavior

- Reuse and version the accepted `field-guide-2` rules; do not silently change
  their meaning.
- Add rule outputs only when required fields are present and source provenance
  is eligible.
- Deduplicate repeated rules by stable `ruleId` and merge citations into one
  explanation group. Do not print one identical card per candidate/capture.
- Keep distinct observations as separate cited facts inside the merged group.
- Preserve source order by recorded time, then stable source ID when time is
  unknown or tied.
- Prefer a qualified limitation over a blank, inferred value, or fabricated
  conclusion.
- Use explicit wording for relative, uncalibrated survey values; sample
  metadata; capture quality warnings; decoder output; coverage gaps; and
  unknown center frequency or timing.

### Missing and contradictory data

The summary must visibly distinguish:

- **Unavailable source:** a linked source row no longer exists. Keep the link
  and show that no replacement was created.
- **Missing field:** the source exists but does not report a needed value.
- **Low-quality/limited source:** the source reports a warning, partial window,
  failed/stopped outcome, saturation, invalid samples, or other limitation.
- **Contradictory observations:** two selected records disagree on a comparable
  field, or their metadata makes comparison unsafe. Show both values and the
  reason they are not reconciled.
- **No evidence:** no linked authentic evidence exists; show no generated
  summary and direct the user to attach eligible evidence.

Contradiction detection is limited to explicitly comparable stored fields and
must not infer a contradiction merely because two records have different
frequencies or times. A changed capture parameter correction remains an audit
history, not permission to rewrite the original measurement.

### Human-authored versus derived claims

The UI must use distinct labels, icons/text, and actions for:

- measured source fact;
- application-derived interpretation;
- limitation/unknown;
- comparison result;
- human entry; and
- human-curated specimen label or conclusion.

The application may suggest a hypothesis or question, but only the user can
create or update a human conclusion or hypothesis status. Recomputing the
summary never changes `research_entries`, specimen identity status, notes, or
classification.

## B2 — Guided experiments

### Reviewed initial template set

The first implementation should ship a small static, versioned template
catalog. Templates are reviewed product rules, not arbitrary persisted CLI
commands. Each has an ID, version, question, required evidence, eligible source
types, bounded parameters, destination workflow, expected observations, and
limitations.

Initial templates:

1. **Repeat bounded survey:** repeat the same supported Explore range and pass
   count to examine recurrence within the new coverage. It must show actual
   windows and gaps and may reveal repeatability or a changed measured
   candidate, not absence or emitter identity.
2. **Overlapping-window survey:** use the existing bounded survey with a
   deliberate overlap around a candidate to test whether a feature moves with
   tuner position. It may reveal a possible center/edge artifact or a stable
   measured region; it cannot prove the cause.
3. **Focused I/Q capture:** prefill the existing native capture flow from a
   selected candidate or frequency. It may preserve samples for Laboratory
   inspection; it does not prove modulation, protocol, station, or identity.
4. **Laboratory replay comparison:** analyze an existing verified capture at a
   different selected time window or validated FFT/window setting. It may show
   whether a measured feature recurs within that file; it does not add RF
   evidence or establish physical recurrence across files.
5. **Before/after evidence comparison:** compare user-selected existing survey,
   capture, or analysis records using only fields with explicit comparable
   metadata. This is a derived comparison, not acquisition and not a claim of
   shared source.

The exact supported parameter ranges and destination request shapes must be
confirmed against the existing Rust commands before implementation. The
frontend must not construct arbitrary command arguments.

### Durable experiment records

Add a versioned experiment history linked to an investigation. A proposed
shape is:

- `research_experiments`: experiment ID, investigation ID, template ID/version,
  question, status, requested plan, effective plan when known, created/started/
  ended times, outcome, receiver ownership/result state, and limitations;
- `experiment_evidence`: role (`motivation`, `input`, `output`, `comparison`
  or `limitation`) and stable typed source/derived-result ID; and
- `experiment_comparisons`: exact left/right source IDs, comparable fields,
  observed differences, unknown fields, comparison algorithm/version, and
  explicit statement that physical transmitter identity is not established.

The final schema name and normalized columns may differ, but the contract must
preserve requested versus effective settings, lifecycle failures, source
provenance, and user attachment decisions. A result is not marked successful
unless the existing workflow persisted the authentic result it claims to have
produced.

Comparison records are derived artifacts. They cite their inputs, algorithm
version and limitations, and never replace or mutate input evidence.

### Workflow and receiver boundaries

- A handoff opens Explore or Laboratory with a typed, validated prefill.
- Starting acquisition remains an explicit user action.
- Existing Rust ownership checks remain authoritative. No experiment may start
  a second live receiver owner or bypass uncertain cleanup state.
- Experiment limits inherit the destination workflow's bounded windows, dwell,
  duration, sample, memory, disk, and output limits.
- A stopped, failed, canceled, partial, empty, or ownership-conflict run is a
  durable research outcome, not a successful experiment.
- No experiment template may claim continuous observation of untuned gaps.

## B3 — Collection and learning progression

### Specimen contract

Retain existing specimen identity states and make their meaning explicit:

- `unidentified`: no user-confirmed identity claim;
- `tentative`: a user-authored working identity or label exists, but it is not
  application-verified; and
- the existing investigation identity state remains separate from the
  specimen's state.

Keep the existing `classification` value for migration compatibility, but
project it as a **human-authored signal-family label**. If a schema extension
is needed, add an explicit provenance/basis field rather than treating the
label as a model output. Do not infer or populate a family from frequency,
decoder model, field-guide rules, or repeated measurements.

If a future contract adds a source-identity note, it must be user-authored and
must not be called a verified source identity. Existing rows with null values
remain null/unknown.

### Research history projection

The specimen detail response should expose a stable, ordered history assembled
from the linked investigation and specimen evidence:

- specimen creation and edits;
- evidence links and availability changes;
- experiment proposals, handoffs, outcomes and attached outputs;
- derived summaries/comparisons and their input citations; and
- human entries and curation changes.

History rows retain actor/source kind (`application_derived` versus
`human_authored`), source IDs, timestamps, and version where applicable. The
history is explanatory; it does not duplicate I/Q bytes or raw source JSON.

### Updates as an investigation progresses

When new evidence is attached or an experiment completes:

- refresh the summary and recommendations deterministically;
- show what is newly supported, unchanged, contradicted, or still unknown;
- retain prior summaries/comparisons or enough source/version information to
  reproduce them; and
- never silently change a human conclusion or specimen label.

An investigation with repeated 433.92 MHz survey visits and no decoder result
must remain a useful unidentified specimen/investigation. The absence of a
decode is a bounded result, not evidence that a protocol or device was absent.

## Data-contract and migration boundary

### Proposed additions

The implementation may require a non-destructive schema v14 migration for:

1. experiment templates/runs and role-based experiment evidence links;
2. derived comparison records with algorithm/version and explicit unknowns;
3. summary statement/citation projections if recomputation alone cannot retain
   reproducible prior versions; and
4. specimen learning-history/provenance fields if the existing timestamps and
   links cannot provide the required projection.

Prefer normalized rows and stable IDs over JSON-only blobs for searchable
source links and foreign-key validation. Large capture bytes remain external
artifacts. No migration may rewrite existing source facts, synthetic labels,
I/Q bytes, Journal outcomes, human entries, or legacy Collection discoveries.

### Source identity model

Do not add a generic “confidence” column. A field is allowed only if its
semantics, provenance, and user-visible wording are specified. In particular:

- measured relative prominence is not confidence;
- repeated passes are not confidence;
- a user tentative label is not verified identity; and
- an application suggestion is not a user conclusion.

All new source types must be explicitly allowlisted and validated in one
SQLite transaction, as in 007D-A. Missing linked rows remain unavailable
references, never recreated substitutes.

## Scientific provenance and explanation requirements

- Every measured statement cites exact source type and stable ID; where the
  statement is derived from a field, retain the field/algorithm reference.
- Every interpretation cites the rule/template version that produced it.
- Every unknown states whether it is missing, unavailable, unsupported,
  low-quality, non-comparable, or unresolved.
- Every comparison identifies both inputs, comparable fields, algorithm
  version, and omitted/unknown fields.
- Human notes, hypotheses, statuses, conclusions, specimen names and family
  labels remain separately authored and timestamped.
- Source provenance is visible before a user acts on a recommendation.
- Synthetic fixtures remain ineligible for investigation evidence, experiment
  outputs, and Collection specimens; deterministic tests must label fixtures as
  synthetic and must not describe them as historical RF.
- The summary never upgrades `unknown` because a rule fired.
- No UI wording may imply calibrated power, SNR, modulation, protocol, station,
  location, or unique transmitter identity unless a future separately reviewed
  contract establishes that fact.

## UI interaction flows

### Flow 1: FM activity near 97.7 MHz

Use the genuine accepted historical investigation containing survey candidates,
verified I/Q capture(s), and the user's listening notes. The user opens the
investigation and sees:

1. measured candidate frequency/region, relative detector values, actual survey
   passes/windows/gaps, and capture metadata with citations;
2. a merged explanation that recurrence and saved samples justify a closer
   investigation, while station, modulation, transmission source, and
   calibrated level remain unknown;
3. the human listening note clearly marked as a user observation, not a decoded
   measurement;
4. focused capture, overlapping survey, and Laboratory replay recommendations;
5. exact Open Journal/Explore/Laboratory actions; and
6. an optional user action to attach a resulting record, compare it, and write a
   new hypothesis or conclusion.

The flow must not rename the activity as a station or promote it automatically.

### Flow 2: unidentified activity near 433.92 MHz

Use the genuine accepted historical investigation with repeated survey visits
and no confirmed protocol decoding. The user sees:

1. each visit and its actual coverage/outcome separately;
2. recurrence language qualified by the observed windows and gaps;
3. an explicit “no confirmed protocol decode in the linked records” limitation,
   not a claim that no protocol exists;
4. repeat-survey and focused-capture recommendations where the source evidence
   supports them; and
5. an unidentified Collection state that can gain history without becoming a
   device or protocol classification.

No additional recording, measurement, or decoder result may be invented for
this acceptance case.

### Flow 3: before/after comparison

The user selects two or more existing evidence records, reviews the fields that
can be compared, sees unavailable/non-comparable fields, and confirms a derived
comparison. The UI states that the records may be from different physical
sources. It offers “add to investigation” and “write a human note,” but never
creates a conclusion automatically.

## Concrete acceptance criteria

### B1 acceptance

1. Given the historical 97.7 MHz investigation, the detail view renders one
   coherent summary from linked survey/capture evidence and cites every
   measured statement by exact source ID.
2. The summary visibly separates measured facts, application-derived
   interpretations, unknowns/limitations, contradictions, and human-authored
   entries.
3. Repeated candidate/capture triggers with the same rule ID render as one
   deduplicated explanation group with all applicable citations.
4. Removing or making a linked source unavailable produces an unavailable
   citation and limitation; it does not create replacement evidence.
5. Missing capture metadata, partial survey coverage, failed/stopped outcomes,
   and incompatible comparison fields are shown as explicit limitations.
6. Contradictory comparable values show both source values and the conflict;
   the summary does not select one silently.
7. Recomputing the summary never changes a human research entry, hypothesis
   status, specimen name, identity state, notes, or family label.

### B2 acceptance

8. The 97.7 MHz investigation offers at least one supported survey/capture/Lab
   follow-up with a question, motivation citation, expected learning, and
   explicit unknowns.
9. The 433.92 MHz repeated-visit investigation offers a meaningful follow-up
   without requiring a decoder result or pretending that repeated visits prove
   one transmitter.
10. Starting a recommendation opens only an existing supported Explore or
    Laboratory workflow with a typed prefill; it never starts acquisition
    implicitly or accepts arbitrary CLI arguments.
11. Receiver ownership conflict, cancellation, process failure, empty result,
    partial coverage, and uncertain cleanup are persisted as truthful experiment
    outcomes and do not attach a successful output.
12. A completed authentic output can be explicitly attached to the investigation
    and compared with earlier evidence after restart; source bytes and original
    records remain unchanged.
13. A comparison displays both input IDs, algorithm/version, comparable fields,
    differences, unknowns, and the non-identity disclaimer.

### B3 acceptance

14. A Collection specimen detail page exposes its investigation, evidence
    timeline, source navigation, experiment history, summary version, and human
    research history.
15. Source identity state and signal-family label are separate, visibly named,
    and neither is populated automatically.
16. An unidentified specimen remains unidentified after additional evidence is
    attached unless the user explicitly changes the allowed human state.
17. The two historical investigations remain distinguishable and explain what
    was learned and what remains unknown after reopening the app.
18. Existing legacy `rtl_433` discoveries, synthetic gallery behavior, Journal
    links, and 007D-A evidence eligibility remain unchanged.

### General acceptance

19. All new SQLite writes validate allowlisted sources and foreign keys in one
    transaction, with migration/reopen/integrity tests from schema v13.
20. The UI is keyboard accessible and does not rely on color alone for source,
    claim, unknown, contradiction, failure, or synthetic/real distinctions.
21. No test or demo presents newly fabricated RF recordings or measurements as
    either historical acceptance case. Synthetic test records are explicitly
    labeled and ineligible for real evidence paths.

## Tests and verification strategy

### Deterministic fixture and contract tests

- Summary rule tests for the exact accepted 97.7 MHz and 433.92 MHz evidence
  shapes already represented by repository tests/records.
- Rule deduplication, citation ordering, missing-source, missing-field,
  low-quality, contradiction, empty-evidence, and non-comparable-field tests.
- Experiment template validation tests: allowlisted IDs/versions, bounded
  parameters, destination mapping, no arbitrary command fields, and no
  synthetic eligibility.
- Experiment lifecycle tests for proposed, handed-off, completed, empty,
  partial, canceled, failed, ownership-conflict, and uncertain-cleanup states.
- Comparison tests for equal fields, changed fields, absent fields, unknown
  metadata, different source sessions, and repeated frequencies without
  identity inference.
- Migration/reopen/foreign-key/integrity tests from schema v13, including
  existing investigation entries, specimen evidence, legacy discoveries, and
  synthetic rejection.

### Frontend tests

- Render each claim category with non-color labels and source citations.
- Keyboard-open every source and workflow handoff.
- Verify duplicate rules collapse while distinct citations remain visible.
- Verify unavailable and contradictory records cannot appear as successful
  evidence.
- Exercise both historical investigation flows and specimen detail/history.
- Verify a recommendation requires explicit user start and that failed handoffs
  do not show a successful result.

### Offline integrated checks

- Use the repository's existing persisted investigation/Laboratory/survey
  records or clearly synthetic contract fixtures. Do not add fabricated user
  recordings or claim a synthetic fixture is either historical case.
- Reopen after process restart and confirm summary, experiment history,
  comparison records, and source navigation remain stable.
- Run the standard project checks: `npm run typecheck`, `npm test -- --run`,
  `npm run build`, `cargo fmt --manifest-path src-tauri/Cargo.toml --check`,
  `cargo check --manifest-path src-tauri/Cargo.toml`,
  `cargo test --manifest-path src-tauri/Cargo.toml`, and `git diff --check`.

### Hardware validation

Hardware validation is a separate gate from offline correctness. If performed,
use the verified Nooelec receiver only after other SDR owners are closed, record
the exact observed receiver identity and effective backend plan, and preserve
empty/partial/failure outcomes. B2 must be useful and testable without
hardware. No hardware run may be used to fill missing historical acceptance
records or establish signal identity.

## Dependencies and implementation boundaries

### Dependencies

- Existing Tauri commands and React navigation to Explore and Laboratory.
- Existing Rust receiver ownership and bounded survey/capture contracts.
- SQLite schema v13/v14, source validation, stable evidence IDs, and migration
  integrity checks.
- Laboratory analysis metadata and parameter-correction audit records.
- Existing field-guide-2 rules and RF glossary wording.

### Recommended implementation order

1. B1 typed summary projection, citations, deduplication, contradiction and
   limitation handling, with no experiment persistence yet.
2. B3 specimen detail/history projection using the B1 summary and existing
   source links.
3. B2.1 reviewed experiment templates, durable plans and user-reported
   lifecycle outcomes.
4. B2.2 handoffs and authentic output attachment.
5. B2.3 derived before/after comparison.

This order produces learning value before adding acquisition lifecycle risk and
lets the human reviewer validate the explanation vocabulary against both
historical investigations first.

## Open technical questions

1. Should a summary be recomputed on every detail read, or should versioned
   statement rows be persisted for historical reproducibility? The first slice
   should prefer deterministic recomputation plus a source/rule version unless
   UI history requires snapshots.
2. Which Laboratory analysis outputs are durable enough to be experiment inputs?
   Current `analyze_lab_capture` returns measurements, while the capture catalog
   primarily persists capture metadata and notes. B2 must not imply that a
   transient analysis is durable until this is decided.
3. Should a user be able to edit a family label in place, or should B3 add a
   typed human-label entry/history while preserving the legacy `classification`
   column?
4. What exact comparison fields are scientifically comparable across survey
   runs with different detector versions, sample rates, ranges, or coverage?
5. Should a handoff create an experiment record before the destination workflow
   starts, or only after the user confirms the reviewed plan? Both states must
   be represented if the UI allows a saved plan.
6. Which source types should be permitted as experiment motivation versus
   authentic output? Human notes can motivate an experiment but cannot satisfy
   an authentic measurement-output requirement.
7. How should a source deletion/unavailable state be simulated in tests without
   weakening the existing foreign-key/source validation rules?

## Risks

- A readable narrative can accidentally sound more certain than the cited
  measurements. Typed claim categories and review of every string are required.
- Comparison UI can imply common physical identity even with a disclaimer. The
  non-identity statement must be adjacent to the comparison result, not buried
  in help text.
- Persisting experiment plans can drift from backend-effective settings. The
  backend must own effective plans and the UI must show requested versus
  effective values.
- Adding too many templates would create a generic workflow framework before
  the evidence contract is proven. Keep the initial catalog static and small.
- Collection history may duplicate notebook content or become a second source
  of truth. Store references and projections, not copied raw evidence.
- Existing historical records may lack metadata needed for a richer summary.
  The correct result is an explicit limitation, not a retroactive inference.
- A future 007D-C local LLM could blur derived and human claims if its input
  contract is not strict. B must produce explicit structured grounding records
  and retain refusal/unknown states for that future work.

## Deferred to 007D-C or later

- Optional local LLM explanation generation, retrieval, model/runtime selection,
  prompt/input redaction, citation enforcement, refusal testing, and model
  provenance.
- Natural-language question answering over the notebook.
- Any automatic extraction of user conclusions from prose.
- Learned signal-family or modulation suggestions; these belong to the later
  ML roadmap only after conventional baselines and evaluation exist.
- Cross-investigation clustering, anomaly detection, transmitter grouping, and
  identity tracking.
- General-purpose experiment scheduling, unattended recurring acquisition,
  multi-receiver orchestration, remote capture, and cloud sync.
- Rich waveform/audio annotation, geolocation, propagation modeling, and
  calibrated RF power/SNR workflows.

## Review gate

B1's claim vocabulary, deterministic summary semantics, migration impact and
historical acceptance flows were reviewed and accepted on Omarchy. B2.1's
claim vocabulary, initial template catalog, v14 migration shape and
user-authored lifecycle were separately validated and accepted on Omarchy.
B2.2 controlled handoffs and authentic output attachment were human-tested on
Omarchy against the genuine 97.7 MHz investigation. B2.3 comparison semantics
are implemented and remain subject to their own human review gate.

## Remaining B2.3 follow-up

B2.3's remaining bounded follow-up work is:

- context-aware experiment prioritization based on the current evidence and
  unresolved question, rather than a static list that treats every suggestion
  as equally useful;
- suppressing or explaining recommendations for experiments already completed,
  including repeat attempts whose outcome was empty, partial, failed or
  inconclusive;
- further context-aware prioritization/suppression of already attempted
  recommendations. Comparison and learning persistence are implemented using
  only comparable stored fields, with no physical-transmitter implication.

B2.3 must continue to use the existing bounded Explore, native I/Q capture and
Laboratory workflows. It must not add automatic acquisition, identity,
confidence scoring, or conclusions. B3 Collection progression remains deferred
until that boundary is separately reviewed. No LLM or satellite integration is
part of B2.2.
