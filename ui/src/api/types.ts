// The API's types, from the generated bindings (ADR-002): the app API v1
// and the calc result document v1. Named here for the rest of the UI.
import type {
  ApiError,
  ApplicationAPIV1,
  BuildChange,
  BuildFields,
  BuildView,
  CalcStatus,
  ChangeRequest,
  ConfigInputView,
  ConfigView,
  CrashRecord,
  DataFeedStatus,
  UpdateOffer,
  DataAutoStatus,
  UpdateStatus,
  QuarantinedBundle,
  CustomBlockView,
  CustomLineView,
  DataVersionView,
  DiagnosticFile,
  FieldDelta,
  GemCatalogEntry,
  GemView,
  HistoryEntry,
  ItemCard,
  ItemEdit,
  ItemEditPreview,
  ItemSummary,
  ItemView,
  LineOp,
  LineView,
  LoadoutView,
  McpPermissions,
  McpStatus,
  PassiveLines,
  RecentEntry,
  RecoveryEntry,
  SetView,
  SkillGroupView,
  Snapshot,
  StageView,
  TreeClassView,
  TreeLayout,
  TreeNodeView,
  TreeChange,
  TreePreview,
  TreeSprites,
  TreeView,
  WarningView,
  WhatIfPoint,
  WhatIfRequest,
  WhatIfSeries,
} from '../generated/app-api.v1'
import type {
  CalcResultDocumentV1,
  FieldResult,
  Node,
} from '../generated/calc-result.v1'

// The generator inlines the schema's `RequestOrigin` as a union, so the
// name is made here from the field that carries it.
export type RequestOrigin = NonNullable<ChangeRequest['origin']>

export type {
  ApiError,
  BuildChange,
  BuildFields,
  BuildView,
  CalcResultDocumentV1,
  CalcStatus,
  ChangeRequest,
  ConfigInputView,
  ConfigView,
  CrashRecord,
  CustomBlockView,
  CustomLineView,
  DataVersionView,
  DiagnosticFile,
  FieldDelta,
  FieldResult,
  GemCatalogEntry,
  GemView,
  HistoryEntry,
  ItemCard,
  ItemEdit,
  ItemEditPreview,
  ItemSummary,
  ItemView,
  LineOp,
  LineView,
  LoadoutView,
  McpPermissions,
  McpStatus,
  Node,
  PassiveLines,
  RecentEntry,
  RecoveryEntry,
  SetView,
  SkillGroupView,
  Snapshot,
  StageView,
  TreeClassView,
  TreeLayout,
  TreeNodeView,
  TreeChange,
  TreePreview,
  TreeSprites,
  TreeView,
  UpdateOffer,
  DataAutoStatus,
  UpdateStatus,
  WarningView,
  WhatIfPoint,
  WhatIfRequest,
  WhatIfSeries,
  QuarantinedBundle,
  DataFeedStatus,
}

export type Command = ApplicationAPIV1['command']
export type UpdateMode = UpdateStatus['mode']
export type Outcome = ApplicationAPIV1['outcome']
export type ApiEvent = ApplicationAPIV1['event']
/** The assistant's state (ADR-017 Amendment 2). */
export type AssistantStatus = ApplicationAPIV1['assistant']
/** The assistant's settings, as the user sets them. */
export type AssistantSettings = ApplicationAPIV1['assistant-settings']
/** What the assistant panel hears while an answer is written. */
export type AssistantEvent = ApplicationAPIV1['assistant-event']

/** A failed call: the error's stable code (ADR-014). */
export class ApiFailure extends Error {
  readonly code: string
  constructor(error: ApiError) {
    super(`${error.code}: ${error.message}`)
    this.code = error.code
  }
}

/** A file over the window or dropped on it (the shell keeps its path;
 * `openDropped` opens it). */
export type DropNotice =
  | { state: 'over' }
  | { state: 'left' }
  | { state: 'dropped'; kind: 'pob' | 'build' | 'other'; name: string }

/** The calls the UI makes (ADR-004: commands and queries; events). */
export interface LoomApi {
  snapshot(): Promise<Snapshot>
  calcDocument(): Promise<[number, CalcResultDocumentV1] | null>
  item(id: number): Promise<ItemView>
  /** The gems the game data offers; for supports, whether each fits
   * socket group `group` of the active skill set. */
  gems(group?: number): Promise<GemCatalogEntry[]>
  preview(edit: ItemEdit): Promise<ItemEditPreview>
  execute(command: Command): Promise<Outcome>
  recent(): Promise<RecentEntry[]>
  recovery(): Promise<RecoveryEntry[]>
  /** Crash records, newest first (Phase 5, P-f). */
  crashes(): Promise<CrashRecord[]>
  /** Deletes a crash record the user has seen. */
  dismissCrash(id: string): Promise<void>
  /** The diagnostic package for the user to preview. */
  diagnostics(): Promise<DiagnosticFile[]>
  /** Writes the previewed package where the user picks; `nothing` when
   * the user cancels. */
  exportDiagnostics(): Promise<Outcome>
  mcpStatus(): Promise<McpStatus>
  setPermissions(permissions: McpPermissions): Promise<McpStatus>
  mcpStart(): Promise<McpStatus>
  mcpStop(): Promise<McpStatus>
  /** A new MCP token, kept; a running server takes it at once. */
  mcpRotate(): Promise<McpStatus>
  importFile(): Promise<Outcome>
  openFile(): Promise<Outcome>
  saveAs(): Promise<Outcome>
  exportXml(): Promise<Outcome>
  chooseBundle(): Promise<Outcome>
  /** Installs a data bundle pack (`.loombundle`) the user picks (Phase
   * 5, P-e); `nothing` when cancelled or already installed. */
  installBundle(): Promise<Outcome>
  /** Checks the project's signed data feed (`UPDATE_OFFLINE` in strict
   * offline mode; `FEED_*`). */
  checkDataFeed(): Promise<DataFeedStatus>
  /** Downloads a pack the last feed lists and installs it. */
  downloadData(id: string): Promise<Outcome>
  /** Opens the last dropped file: imports a PoB build, opens a build
   * document; `UI_DROP` for anything else. */
  openDropped(): Promise<Outcome>
  /** The loaded data's passive tree (static while the data is loaded). */
  treeLayout(): Promise<TreeLayout>
  /** The loaded data's tree sprites (static while the data is loaded);
   * `APP_NO_DATA` when the bundle has none. */
  treeSprites(): Promise<TreeSprites>
  /** What clicking node `node` of spec `spec` would do: allocate it and
   * its path, or deallocate it and its orphans; never committed. With
   * `fields` false, the path and removals only (no calculation, so at
   * once); a newer preview with fields cancels an older one's. */
  previewTree(
    spec: number,
    node: number,
    fields?: boolean,
  ): Promise<TreePreview>
  /** The calculated fields at each stage, or with one input swept; never
   * a change to the build (`APP_WHAT_IF` for a range it refuses). */
  whatIf(request: WhatIfRequest): Promise<WhatIfSeries>
  /** The calculated fields of a build file the user picks (a saved
   * build or PoB XML), to compare with; the open build is untouched.
   * `null` when the user cancels. */
  compareFile(): Promise<BuildFields | null>
  /** Another stage's allocated nodes and equipped items, to compare
   * with the active one; never a change (`APP_LOADOUT` for no such
   * stage). */
  stageView(spec: number): Promise<StageView>
  /** The lines of the passives named, each with the stats it prints: a
   * calculation names a passive's stat by its ID, and this says which
   * line that is. A node the game data lacks is left out. */
  passiveLines(nodes: number[]): Promise<PassiveLines[]>
  /** The UI's own preferences document (the user's dashboards), `null`
   * before one is saved. */
  uiPrefs(): Promise<string | null>
  /** Saves the UI's preferences (`UI_PREFS` when not JSON or too big). */
  setUiPrefs(text: string): Promise<void>
  /** The first screen has rendered (a packaged smoke run quits on it;
   * otherwise nothing happens). */
  ready(): Promise<void>
  /** Application updates: mode, package, last check (Phase 5, P-d). */
  updateStatus(): Promise<UpdateStatus>
  setUpdateMode(mode: UpdateMode): Promise<UpdateStatus>
  /** Checks now (`UPDATE_OFFLINE`, `UPDATE_UNAVAILABLE`, `UPDATE_BUSY`). */
  checkUpdates(): Promise<UpdateStatus>
  /** Installs the offered update and restarts; the user approved it.
   * Refused for a package that only notifies (`UPDATE_NOTIFY_ONLY`). */
  installUpdate(): Promise<void>
  /** The check at start reports here. */
  onUpdates(listener: (status: UpdateStatus) => void): Promise<() => void>
  /** The automatic game data's state (the shell gets the data this
   * computer lacks at start, and when asked). */
  dataAutoStatus(): Promise<DataAutoStatus>
  /** Gets the game data this computer lacks, now (the user asked); the
   * answer is the state it ended in, a failure included. */
  fetchData(): Promise<DataAutoStatus>
  /** The automatic game data reports here. */
  onDataAuto(listener: (status: DataAutoStatus) => void): Promise<() => void>
  /** The assistant's state (ADR-017 Amendment 2). */
  assistantStatus(): Promise<AssistantStatus>
  /** Records or withdraws the user's consent. */
  assistantConsent(agree: boolean): Promise<AssistantStatus>
  /** Saves the assistant's settings (`ASSISTANT_SETTINGS`). */
  assistantSettings(settings: AssistantSettings): Promise<AssistantStatus>
  /** Saves the API key in the system's store (`ASSISTANT_KEY`). */
  assistantSetKey(key: string): Promise<AssistantStatus>
  /** Forgets the API key. */
  assistantClearKey(): Promise<AssistantStatus>
  /** Starts a new chat (`ASSISTANT_BUSY`). */
  assistantNewChat(): Promise<AssistantStatus>
  /** Sends a message from a screen; the answer comes on `onAssistant`
   * (`ASSISTANT_OFFLINE`, `ASSISTANT_CONSENT`, `ASSISTANT_NO_KEY`,
   * `ASSISTANT_ENGINE`, `ASSISTANT_BUSY`, `ASSISTANT_MESSAGE`). */
  assistantSend(screen: string, text: string): Promise<void>
  /** Stops the answer being written. */
  assistantCancel(): Promise<void>
  /** The answer being written reports here. */
  onAssistant(listener: (event: AssistantEvent) => void): Promise<() => void>
  onEvent(listener: (event: ApiEvent) => void): Promise<() => void>
  onDrop(listener: (notice: DropNotice) => void): Promise<() => void>
}

/** A config input's value: on or off, a number, or text. */
export type ConfigValueView = ConfigInputView['value']
/** The league a build is planned for. */
export type League = BuildView['league']
