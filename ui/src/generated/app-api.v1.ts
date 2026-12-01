// Generated from schemas/app-api.v1.schema.json by pnpm generate:schema; do not edit.

/**
 * One line operation of an item edit.
 */
export type LineOp =
  | {
      replace: {
        /**
         * The line's index.
         */
        line: number
        /**
         * The new text.
         */
        text: string
      }
    }
  | {
      remove: {
        /**
         * The line's index.
         */
        line: number
      }
    }
  | {
      'set-range': {
        /**
         * The line's index.
         */
        line: number
        /**
         * The roll, from 0 to 1.
         */
        value: number
      }
    }
  | {
      'select-variant': {
        /**
         * The variant.
         */
        variant: number
      }
    }
  | {
      add: {
        /**
         * The text.
         */
        text: string
      }
    }
/**
 * What a variant of an item is.
 */
export type VariantEra = 'legacy' | 'current' | 'choice'
/**
 * A skill or configuration change a client asks for: the commands of
 * the same names, on the active skill or config set.
 */
export type BuildChange =
  | {
      'edit-gem': {
        /**
         * Enables or disables the gem.
         */
        enabled?: boolean | null
        /**
         * The gem's index in the group.
         */
        gem: number
        /**
         * The socket group's index in the active skill set.
         */
        group: number
        /**
         * A new level.
         */
        level?: number | null
        /**
         * A new quality.
         */
        quality?: number | null
      }
    }
  | {
      'edit-socket-group': {
        /**
         * Enables or disables the group.
         */
        enabled?: boolean | null
        /**
         * The group's index in the active skill set.
         */
        group: number
        /**
         * Renames the group; empty for no label.
         */
        label?: string | null
        /**
         * Makes it the main skill group (`true` only).
         */
        main?: boolean | null
        /**
         * Makes this gem (by index in the group) the group's main
         * active skill.
         */
        'main-gem'?: number | null
        /**
         * Moves the group to this equipment slot (empty: no slot).
         */
        slot?: string | null
      }
    }
  | {
      'add-gem': {
        /**
         * Its place in the group (by index); the end when absent.
         */
        at?: number | null
        /**
         * The gem, by its gem effect ID.
         */
        gem: string
        /**
         * The group's index in the active skill set.
         */
        group: number
      }
    }
  | {
      'remove-gem': {
        /**
         * The gem's index in the group.
         */
        gem: number
        /**
         * The group's index in the active skill set.
         */
        group: number
      }
    }
  | {
      'add-socket-group': {
        /**
         * Its label, if any.
         */
        label?: string | null
        /**
         * The equipment slot it is socketed in, if any.
         */
        slot?: string | null
      }
    }
  | {
      'remove-socket-group': {
        /**
         * The group's index in the active skill set.
         */
        group: number
      }
    }
  | {
      'set-config-input': {
        /**
         * The name (PoB's option key).
         */
        name: string
        /**
         * The value.
         */
        value:
          | {
              boolean: boolean
            }
          | {
              number: number
            }
          | {
              text: string
            }
      }
    }
  | {
      'remove-config-input': {
        /**
         * The name.
         */
        name: string
      }
    }
/**
 * A passive tree change an MCP client asks for: the tree commands
 * of the same names.
 */
export type TreeChange =
  | {
      'allocate-node': {
        /**
         * The node.
         */
        node: number
        /**
         * The spec's ID.
         */
        spec: number
      }
    }
  | {
      'deallocate-node': {
        /**
         * The node.
         */
        node: number
        /**
         * The spec's ID.
         */
        spec: number
      }
    }
  | {
      'set-mastery-effect': {
        /**
         * The effect.
         */
        effect: number
        /**
         * The mastery node.
         */
        node: number
        /**
         * The spec's ID.
         */
        spec: number
      }
    }

/**
 * Every top-level type of the API, so one schema names them all. Never
 * sent.
 */
export interface ApplicationAPIV1 {
  assistant: AssistantStatus
  /**
   * What the assistant panel hears.
   */
  'assistant-event':
    | {
        text: {
          /**
           * The text.
           */
          text: string
        }
      }
    | 'thinking'
    | {
        'tool-started': {
          /**
           * Its name.
           */
          name: string
        }
      }
    | {
        'tool-finished': {
          /**
           * How much of its answer was sent, when it was cut.
           */
          cut?: AssistantCut | null
          /**
           * Whether it answered with an error.
           */
          error: boolean
          /**
           * Its name.
           */
          name: string
        }
      }
    | {
        fallback: {
          /**
           * The model that declined.
           */
          from: string
          /**
           * The model that continued.
           */
          to: string
        }
      }
    | {
        cost: {
          /**
           * The chat's.
           */
          chat: number
          /**
           * This message's.
           */
          message: number
          /**
           * Whether some answer had no price.
           */
          partial: boolean
        }
      }
    | {
        done: {
          /**
           * How.
           */
          outcome:
            | 'answered'
            | 'refused'
            | 'cut-off'
            | 'round-limit'
            | 'context-full'
            | 'cancelled'
          /**
           * How many tools ran.
           */
          tools: number
        }
      }
    | {
        failed: {
          error: ApiError
        }
      }
  'assistant-settings': AssistantSettings
  'build-fields': BuildFields
  /**
   * A command.
   */
  command:
    | 'new-build'
    | {
        'use-bundle': {
          /**
           * The bundle's ID ([`InstalledBundle`]).
           */
          id: string
        }
      }
    | {
        'accept-bundle': {
          /**
           * The bundle's ID ([`QuarantinedBundle`]).
           */
          id: string
          /**
           * The manifest SHA-256 the user was shown.
           */
          'manifest-sha256': string
        }
      }
    | {
        'verify-bundle': {
          /**
           * The bundle's ID.
           */
          id: string
        }
      }
    | {
        'import-text': {
          /**
           * The text.
           */
          text: string
        }
      }
    | {
        'edit-item': ItemEdit
      }
    | {
        'add-item': {
          /**
           * A slot of the active item set (`Helmet`, `Weapon 1`,
           * `Ring 2`, `Flask 3`, ...), if the item goes in one.
           */
          slot?: string | null
          /**
           * The copied text.
           */
          text: string
        }
      }
    | {
        'use-item-set': {
          /**
           * The set's ID.
           */
          id: number
        }
      }
    | {
        'use-loadout': {
          /**
           * The passive spec's ID.
           */
          spec: number
        }
      }
    | {
        'use-skill-set': {
          /**
           * The set's ID.
           */
          id: number
        }
      }
    | {
        'edit-gem': {
          /**
           * Enables or disables the gem.
           */
          enabled?: boolean | null
          /**
           * The gem's index in the group.
           */
          gem: number
          /**
           * The socket group's index in the active skill set.
           */
          group: number
          /**
           * A new level.
           */
          level?: number | null
          /**
           * A new quality.
           */
          quality?: number | null
        }
      }
    | {
        'edit-socket-group': {
          /**
           * Enables or disables the group.
           */
          enabled?: boolean | null
          /**
           * The group's index in the active skill set.
           */
          group: number
          /**
           * Renames the group; empty for no label.
           */
          label?: string | null
          /**
           * Makes it the main skill group (`true` only).
           */
          main?: boolean | null
          /**
           * Makes this gem (by index in the group) the group's main active
           * skill; with `main`, the build's main skill.
           */
          'main-gem'?: number | null
          /**
           * Moves the group to this equipment slot (empty: no slot).
           */
          slot?: string | null
        }
      }
    | {
        'add-gem': {
          /**
           * Its place in the group (by index); the end when absent.
           */
          at?: number | null
          /**
           * The gem, by its gem effect ID (a [`GemCatalogEntry`]'s `id`).
           */
          gem: string
          /**
           * The group's index in the active skill set.
           */
          group: number
        }
      }
    | {
        'remove-gem': {
          /**
           * The gem's index in the group.
           */
          gem: number
          /**
           * The group's index in the active skill set.
           */
          group: number
        }
      }
    | {
        'add-socket-group': {
          /**
           * Its label, if any.
           */
          label?: string | null
          /**
           * The equipment slot it is socketed in, if any.
           */
          slot?: string | null
        }
      }
    | {
        'remove-socket-group': {
          /**
           * The group's index in the active skill set.
           */
          group: number
        }
      }
    | {
        'use-config-set': {
          /**
           * The set's ID.
           */
          id: number
        }
      }
    | {
        'set-config-input': {
          /**
           * The name (PoB's option key).
           */
          name: string
          /**
           * The value.
           */
          value:
            | {
                boolean: boolean
              }
            | {
                number: number
              }
            | {
                text: string
              }
        }
      }
    | {
        'remove-config-input': {
          /**
           * The name.
           */
          name: string
        }
      }
    | {
        'edit-custom-block': {
          /**
           * The block's index.
           */
          block: number
          /**
           * Whether it applies, if changed.
           */
          enabled?: boolean | null
          /**
           * The new text, if changed.
           */
          text?: string | null
        }
      }
    | {
        'add-custom-block': {
          /**
           * The text.
           */
          text: string
        }
      }
    | {
        'remove-custom-block': {
          /**
           * The block's index.
           */
          block: number
        }
      }
    | {
        'use-weapon-set': {
          /**
           * The second weapon set (`II`) when set.
           */
          second: boolean
        }
      }
    | {
        'set-league': {
          /**
           * The league.
           */
          league: 'challenge' | 'standard'
        }
      }
    | {
        'set-dashboards': {
          /**
           * The dashboards; absent or null to clear them.
           */
          dashboards?: Dashboards | null
        }
      }
    | {
        'allocate-node': {
          /**
           * The node.
           */
          node: number
          /**
           * The spec's ID.
           */
          spec: number
        }
      }
    | {
        'deallocate-node': {
          /**
           * The node.
           */
          node: number
          /**
           * The spec's ID.
           */
          spec: number
        }
      }
    | {
        'set-mastery-effect': {
          /**
           * The effect's hash.
           */
          effect: number
          /**
           * The mastery node.
           */
          node: number
          /**
           * The spec's ID.
           */
          spec: number
        }
      }
    | {
        'select-class': {
          /**
           * The class's number.
           */
          class: number
          /**
           * The spec's ID.
           */
          spec: number
        }
      }
    | {
        'select-ascendancy': {
          /**
           * The ascendancy's number within the class.
           */
          ascendancy: number
          /**
           * The spec's ID.
           */
          spec: number
        }
      }
    | {
        'reset-tree': {
          /**
           * The spec's ID.
           */
          spec: number
        }
      }
    | {
        'socket-jewel': {
          /**
           * The item's ID; absent to empty the socket.
           */
          item?: number | null
          /**
           * The socket node.
           */
          node: number
          /**
           * The spec's ID.
           */
          spec: number
        }
      }
    | {
        'convert-tree-version': {
          /**
           * The spec's ID.
           */
          spec: number
        }
      }
    | {
        'new-spec': {
          /**
           * The spec it copies, if any.
           */
          copy?: number | null
          /**
           * Its name.
           */
          title: string
        }
      }
    | {
        'rename-spec': {
          /**
           * The spec's ID.
           */
          spec: number
          /**
           * Its new name.
           */
          title: string
        }
      }
    | {
        'delete-spec': {
          /**
           * The spec's ID.
           */
          spec: number
        }
      }
    | 'undo'
    | 'redo'
    | 'save'
    | {
        'open-recent': {
          /**
           * The ID.
           */
          id: string
        }
      }
    | {
        'forget-recent': {
          /**
           * The ID.
           */
          id: string
        }
      }
    | {
        restore: {
          /**
           * The snapshot's ID.
           */
          id: string
        }
      }
    | {
        discard: {
          /**
           * The snapshot's ID.
           */
          id: string
        }
      }
    | {
        approve: {
          /**
           * The request's ID.
           */
          id: number
        }
      }
    | {
        decline: {
          /**
           * The request's ID.
           */
          id: number
        }
      }
    | 'export-share-code'
    | 'close'
  /**
   * Crash records (Phase 5, P-f).
   */
  crashes: CrashRecord[]
  'data-auto': DataAutoStatus
  'data-feed': DataFeedStatus
  /**
   * The diagnostic package's preview (Phase 5, P-f).
   */
  diagnostics: DiagnosticFile[]
  error: ApiError2
  event: Event
  /**
   * The gems the game data offers.
   */
  gems: GemCatalogEntry[]
  item: ItemView
  mcp: McpStatus
  /**
   * A command's answer.
   */
  outcome:
    | {
        done: {
          /**
           * The version.
           */
          version: number
        }
      }
    | {
        text: {
          /**
           * The text.
           */
          text: string
          /**
           * The version.
           */
          version: number
        }
      }
    | 'nothing'
  /**
   * Passives' lines with their stats (the `passive_lines` query;
   * additive, 2026-11-25).
   */
  'passive-lines': PassiveLines[]
  preview: ItemEditPreview1
  /**
   * Recent builds.
   */
  recent: RecentEntry[]
  /**
   * Recovery snapshots found at start.
   */
  recovery: RecoveryEntry[]
  snapshot: Snapshot
  'stage-view': StageView
  'tree-layout': TreeLayout
  'tree-preview': TreePreview1
  'tree-sprites': TreeSprites
  updates: UpdateStatus
  'what-if': WhatIfRequest
  'what-if-series': WhatIfSeries
}
/**
 * The assistant's state (additive, 2026-11-30).
 */
export interface AssistantStatus {
  /**
   * Whether an answer is being written.
   */
  answering: boolean
  /**
   * Whether the chat has messages.
   */
  chatting: boolean
  /**
   * Whether the user agreed to what the assistant sends.
   */
  consented: boolean
  /**
   * When, in seconds since 1970 (UTC).
   */
  'consented-at'?: number | null
  /**
   * The chat's estimated cost, in dollars.
   */
  cost: number
  /**
   * Whether some answer had no price, so the estimate is low.
   */
  'cost-partial': boolean
  /**
   * How much the model thinks.
   */
  effort: 'quick' | 'balanced' | 'thorough'
  /**
   * How the application reaches Claude.
   */
  engine: 'api-key' | 'claude-code'
  /**
   * The saved key's hint (`sk-ant-…4f2a`).
   */
  'key-hint'?: string | null
  /**
   * Whether an API key is saved.
   */
  'key-saved': boolean
  /**
   * Whether the OS keeps the key only until a restart (Linux's
   * kernel keyring).
   */
  'key-until-restart': boolean
  /**
   * The model's ID.
   */
  model: string
  /**
   * The models the settings offer.
   */
  models: AssistantModel[]
  /**
   * Whether the strict-offline mode keeps the assistant off.
   */
  offline: boolean
  /**
   * The cost of one chat, in dollars, past which the panel warns;
   * `null` for no warning.
   */
  'spend-warning'?: number | null
}
/**
 * A model the settings offer.
 */
export interface AssistantModel {
  /**
   * The API's model ID.
   */
  id: string
  /**
   * Its name.
   */
  name: string
}
/**
 * How much of a tool's answer was sent.
 */
export interface AssistantCut {
  /**
   * The characters sent.
   */
  sent: number
  /**
   * Its characters.
   */
  total: number
}
/**
 * Why.
 */
export interface ApiError {
  /**
   * The code of the layer that failed (`IMPORT_*`, `PERSIST_*`,
   * `APP_*`, ...).
   */
  code: string
  /**
   * Detail in English, for diagnostics.
   */
  message: string
}
/**
 * The assistant's settings, as the user sets them.
 */
export interface AssistantSettings {
  /**
   * How much the model thinks.
   */
  effort: 'quick' | 'balanced' | 'thorough'
  /**
   * How the application reaches Claude.
   */
  engine: 'api-key' | 'claude-code'
  /**
   * The model's ID (one of the offered models).
   */
  model: string
  /**
   * The warning's amount in dollars, or `null` for none.
   */
  'spend-warning'?: number | null
}
/**
 * The numbers of another build file (the `compare_file` query).
 */
export interface BuildFields {
  /**
   * Each slice field, as a what-if point gives them.
   */
  fields: WhatIfField[]
  /**
   * The file's name without its extension.
   */
  name: string
}
/**
 * One field at a what-if point.
 */
export interface WhatIfField {
  /**
   * The field's name.
   */
  field: string
  /**
   * Its state.
   */
  state: string
  /**
   * Its value, when computed and finite.
   */
  value?: number | null
}
/**
 * An item edit: line operations on one item. It is refused as stale
 * (`APP_STALE_EDIT`) when the item's lines it names are not the ones
 * it expects.
 */
export interface ItemEdit {
  /**
   * The text each line the operations name had when the edit was
   * made, by line index.
   */
  expect: ExpectedLine[]
  /**
   * The item's ID.
   */
  item: number
  /**
   * The operations, in order; line indices are the item's before
   * the edit.
   */
  ops: LineOp[]
}
/**
 * A line's text an edit expects.
 */
export interface ExpectedLine {
  /**
   * The line's index.
   */
  line: number
  /**
   * Its text.
   */
  text: string
}
/**
 * A build's dashboards and which one is shown.
 */
export interface Dashboards {
  /**
   * The ID of the dashboard shown: one of `list`.
   */
  active: string
  /**
   * The dashboards, in order: 1 to 8.
   */
  list: Dashboard[]
}
/**
 * One dashboard: a named list of components.
 */
export interface Dashboard {
  /**
   * The components, in order: at most 24.
   */
  components: DashboardComponent[]
  /**
   * The dashboard's ID, unique among the build's dashboards.
   */
  id: string
  /**
   * The name its author gave it: 1 to 40 characters.
   */
  name: string
}
/**
 * One component of a dashboard: what it shows, never the numbers.
 * Every text here is 1 to 64 characters.
 */
export interface DashboardComponent {
  /**
   * Whether a row break comes before the component: it starts a new
   * row, whatever room the row before it has left. `break`, one
   * word, so the build document and the app API write it alike;
   * left out when false.
   */
  break?: boolean
  /**
   * The calc result field a stat, history, or curve component
   * shows.
   */
  field?: string | null
  /**
   * The calc result fields a progression component charts: at most
   * 6.
   */
  fields?: string[]
  /**
   * The component's ID, unique among the build's dashboards.
   */
  id: string
  /**
   * The config input a scaling curve varies.
   */
  input?: string | null
  /**
   * The component's kind (`stat`, `progression`, `timeline`, ...):
   * open text, so the UI adds kinds without a schema change and an
   * older application still opens the build.
   */
  kind: string
  /**
   * Whether the component is two rows tall: the cards after it
   * stack beside it, one under another, when the row has room
   * left (a tall table beside two short cards). Left out when
   * false.
   */
  tall?: boolean
  /**
   * The life a fight timeline deals damage to.
   */
  target?: number | null
  /**
   * What a scaling curve varies (`gem-level`, `character-level`,
   * `config-number`): open text, as `kind`.
   */
  vary?: string | null
  /**
   * The component's width (`third`, `half`, `full`, ...): open
   * text, as `kind`.
   */
  width: string
}
/**
 * A panic the application recorded (ADR-014; Phase 5, P-f), redacted.
 */
export interface CrashRecord {
  /**
   * When, in seconds since 1970 (UTC).
   */
  at: number
  /**
   * Its ID.
   */
  id: string
  /**
   * Where it panicked (`file:line:column`).
   */
  location?: string | null
  /**
   * The panic's message.
   */
  message: string
  /**
   * The thread's name.
   */
  thread: string
  /**
   * The application's version.
   */
  version: string
}
/**
 * The automatic game data's state (additive, 2026-11-25).
 */
export interface DataAutoStatus {
  /**
   * Why the last run failed, in `failed`.
   */
  error?: ApiError1 | null
  /**
   * The pack downloading, in `downloading`.
   */
  id?: string | null
  /**
   * Where it is.
   */
  state: 'idle' | 'checking' | 'downloading' | 'done' | 'failed'
}
/**
 * An error: a stable code (ADR-014) and a message for logs. The UI
 * shows text for the code, not the message.
 */
export interface ApiError1 {
  /**
   * The code of the layer that failed (`IMPORT_*`, `PERSIST_*`,
   * `APP_*`, ...).
   */
  code: string
  /**
   * Detail in English, for diagnostics.
   */
  message: string
}
/**
 * The data feed's answer (Phase 5, P-e).
 */
export interface DataFeedStatus {
  /**
   * The packs it lists, newest first.
   */
  offers: DataOffer[]
  /**
   * The feed's sequence number.
   */
  sequence: number
}
/**
 * A pack the data feed lists.
 */
export interface DataOffer {
  /**
   * Its download size in bytes.
   */
  bytes: number
  /**
   * Its bundle ID: `<game>/<steam build>-s<data schema>`.
   */
  id: string
  /**
   * Whether a bundle with this ID is installed (loaded or not).
   */
  installed: boolean
}
/**
 * One file of the diagnostic package, as the user previews it and the
 * zip holds it.
 */
export interface DiagnosticFile {
  /**
   * Its size in bytes.
   */
  bytes: number
  /**
   * Its name in the package (`about.json`, `logs/loom.log`, ...).
   */
  name: string
  /**
   * Its text, redacted.
   */
  text: string
}
/**
 * An error: a stable code (ADR-014) and a message for logs. The UI
 * shows text for the code, not the message.
 */
export interface ApiError2 {
  /**
   * The code of the layer that failed (`IMPORT_*`, `PERSIST_*`,
   * `APP_*`, ...).
   */
  code: string
  /**
   * Detail in English, for diagnostics.
   */
  message: string
}
/**
 * An event.
 */
export interface Event {
  /**
   * The command that caused it, if any.
   */
  correlation?: number | null
  /**
   * What happened.
   */
  kind:
    | 'build-changed'
    | {
        saved: {
          /**
           * Where.
           */
          path: string
        }
      }
    | 'calc-started'
    | {
        'calc-finished': {
          /**
           * The result's overall state.
           */
          state: string
        }
      }
    | {
        'calc-failed': {
          error: ApiError3
        }
      }
    | 'mcp-changed'
    | {
        failed: {
          error: ApiError4
        }
      }
  /**
   * The snapshot version after the event.
   */
  version: number
}
/**
 * An error: a stable code (ADR-014) and a message for logs. The UI
 * shows text for the code, not the message.
 */
export interface ApiError3 {
  /**
   * The code of the layer that failed (`IMPORT_*`, `PERSIST_*`,
   * `APP_*`, ...).
   */
  code: string
  /**
   * Detail in English, for diagnostics.
   */
  message: string
}
/**
 * An error: a stable code (ADR-014) and a message for logs. The UI
 * shows text for the code, not the message.
 */
export interface ApiError4 {
  /**
   * The code of the layer that failed (`IMPORT_*`, `PERSIST_*`,
   * `APP_*`, ...).
   */
  code: string
  /**
   * Detail in English, for diagnostics.
   */
  message: string
}
/**
 * A gem the game data offers, for a gem picker.
 */
export interface GemCatalogEntry {
  /**
   * Its colour (red, green, blue, or white), if known.
   */
  colour?: string | null
  /**
   * For a support, when a group was named: whether it would support
   * an active gem of that group.
   */
  fits?: boolean | null
  /**
   * The gem effect ID (the `gem` of [`Command::AddGem`]).
   */
  id: string
  /**
   * The name.
   */
  name: string
  /**
   * Whether it is a support gem.
   */
  support: boolean
  /**
   * Its tag names (Spell, Area, Cold, ...).
   */
  tags: string[]
}
/**
 * One item.
 */
export interface ItemView {
  /**
   * The base, if written.
   */
  base?: string | null
  card: ItemCard
  /**
   * The item's ID.
   */
  id: number
  /**
   * Every source line, in order.
   */
  lines: LineView[]
  /**
   * The name, if any.
   */
  name?: string | null
  /**
   * The rarity, if read.
   */
  rarity?: string | null
  /**
   * The slot it is in, if any.
   */
  slot?: string | null
}
/**
 * What an item card shows (UX walkthrough, UX-08).
 */
export interface ItemCard {
  /**
   * The item's mods and the lines each made, implicits first, then
   * prefixes and suffixes, crafted last in each (the tooltip's Alt
   * view headers): the mods PoB names, and those the lines allow
   * one reading of; lines no mod is found for are in none.
   */
  affixes: AffixView[]
  /**
   * When the selected variant is a legacy version: the variant the
   * current game makes instead, if one matches.
   */
  'current-variant'?: number | null
  /**
   * Flag lines (`Corrupted`, `Mirrored`), as written.
   */
  flags: string[]
  /**
   * A unique's flavour text, line by line, as the game prints it
   * under the mods (B-2): empty when the game data has none for the
   * unique's name, or several (a unique whose variants each have
   * their own text).
   */
  flavour?: FlavourLine[]
  /**
   * The influences, by name.
   */
  influences: string[]
  /**
   * The item class, if written.
   */
  'item-class'?: string | null
  /**
   * The item level, as written.
   */
  'item-level'?: string | null
  /**
   * The level the item requires, as written.
   */
  'level-req'?: string | null
  /**
   * The most sockets the item's base rolls at its item level (the
   * game data's item types; B-2 item evidence). None when the data
   * has no caps for the base. More sockets than this is shown on the
   * card, never a calculation state.
   */
  'max-sockets'?: number | null
  /**
   * The defences and other base values written on the item
   * (`Energy Shield: 276`), in order.
   */
  properties: CardProperty[]
  /**
   * The quality, as written (`20`).
   */
  quality?: string | null
  /**
   * What the item requires, when known.
   */
  requirements?: Requirements | null
  /**
   * The selected variant (1-based), if the item names one.
   */
  'selected-variant'?: number | null
  /**
   * The sockets, one string of colour letters per link group.
   */
  sockets: string[]
  /**
   * The item's own values as the calculation computes them (B-2
   * item evidence): an armour piece's defences, a shield's block, a
   * weapon's damage, rate, and critical strike chance. None for an
   * item without such values, or when the data or the base is
   * missing.
   */
  values?: CardValues | null
  /**
   * What each variant is, in the order of `variants`.
   */
  'variant-eras': VariantEra[]
  /**
   * The variants' names, in order (variant 1 first).
   */
  variants: string[]
}
/**
 * One mod of an item, as the tooltip's Alt view heads its lines
 * (`Prefix Modifier "Urchin's" (Tier: 2) — Life, Defences`).
 */
export interface AffixView {
  /**
   * Whether it is crafted (`Master Crafted Prefix Modifier`).
   */
  crafted: boolean
  /**
   * Whether it was inferred from the lines (the only reading the
   * game data allows) rather than named by the item.
   */
  inferred: boolean
  /**
   * Prefix or suffix.
   */
  kind: 'implicit' | 'prefix' | 'suffix'
  /**
   * The line indices it made, in item order.
   */
  lines: number[]
  /**
   * The affix name, when the game data has one.
   */
  name?: string | null
  /**
   * Its tags as the game prints them (`Life`, `Defences`).
   */
  tags: string[]
  /**
   * Its tier on the item's base (1 is the best), when known.
   */
  tier?: number | null
}
/**
 * One line of a unique's flavour text. An empty line is the gap the
 * game leaves between parts.
 */
export interface FlavourLine {
  /**
   * The game prints it in the default text colour (`<default>{...}`:
   * a note such as "This item can be transformed on the Altar of
   * Sacrifice"), not the flavour colour.
   */
  'default-colour': boolean
  /**
   * The text, the game's markup removed.
   */
  text: string
}
/**
 * One base value on an item card.
 */
export interface CardProperty {
  /**
   * The name (`Energy Shield`).
   */
  name: string
  /**
   * The value, as written.
   */
  value: string
}
/**
 * An item's requirements: the level, and attributes above 0.
 */
export interface Requirements {
  /**
   * Dexterity (0: none).
   */
  dexterity: number
  /**
   * Intelligence (0: none).
   */
  intelligence: number
  /**
   * The level: as written on the item, else the base's (its drop
   * level for a weapon, armour, or flask, its implicits' levels; PoB's
   * rule, `loom_data::bundle::required_level`).
   */
  level?: number | null
  /**
   * Strength (0: none).
   */
  strength: number
}
/**
 * An item's own values ([`ItemCard::values`]), each as the game's
 * tooltip shows it before rounding for display.
 */
export interface CardValues {
  /**
   * A weapon's attacks per second.
   */
  'attack-rate'?: number | null
  /**
   * A shield's chance to block, percent.
   */
  block?: number | null
  /**
   * A weapon's critical strike chance, percent.
   */
  'crit-chance'?: number | null
  /**
   * A weapon's damage per type, physical first.
   */
  damage: CardDamage[]
  /**
   * The defences above 0, in the game's order (armour, evasion,
   * energy shield).
   */
  defences: CardDefence[]
  /**
   * The values leave out something the engine does not model on
   * this item (an unmodelled line or base, missing data).
   */
  partial: boolean
}
/**
 * One damage type's range on an item card.
 */
export interface CardDamage {
  /**
   * `physical`, `fire`, `cold`, `lightning`, or `chaos`.
   */
  'damage-type': string
  /**
   * The maximum.
   */
  max: number
  /**
   * The minimum.
   */
  min: number
}
/**
 * One defence on an item card.
 */
export interface CardDefence {
  /**
   * `armour`, `evasion`, or `energy-shield`.
   */
  defence: string
  /**
   * The value.
   */
  value: number
}
/**
 * One source line of an item.
 */
export interface LineView {
  /**
   * The tolerance it needed (`case-folded`, `split-section`,
   * `reworded`, `sign-added`).
   */
  adapted?: string | null
  /**
   * The warning's code (`LINE_NO_TEMPLATE`, ...), when the status is
   * `warning`.
   */
  code?: string | null
  /**
   * The line's index among the item's lines.
   */
  index: number
  /**
   * What it is: the domain's line kind name (`modifier`, `spec`,
   * `name`, ...).
   */
  kind: string
  /**
   * The modifier's marks from its prefixes: `crafted`,
   * `fractured`, `crucible`, `scourge`, `synthesis`, `mutated`.
   */
  marks: string[]
  /**
   * The numbers in the text, in order, for roll edits.
   */
  numbers: NumberSpan[]
  /**
   * The line as the game prints it with Alt held: each roll followed
   * by its range (`+28(24-28) to maximum Life`); `None` when the
   * line has no range.
   */
  ranged?: string | null
  /**
   * The modifier list it belongs to (`implicit`, `explicit`, ...);
   * modifier lines only.
   */
  section?: string | null
  /**
   * A modifier line as the game prints it, its roll applied (no
   * markup); `None` when it is shown as written.
   */
  shown?: string | null
  /**
   * What the line resolved to: game stats, or a typed kind.
   */
  stats: StatView[]
  /**
   * Its status.
   */
  status: 'matched' | 'adapted' | 'warning' | 'excluded' | 'continues' | 'other'
  /**
   * The line as written.
   */
  text: string
  /**
   * The typed kind (`granted-skill`, ...), if it resolved to one.
   */
  typed?: string | null
  /**
   * The variants (1-based) a modifier line belongs to; empty for
   * every variant.
   */
  variants: number[]
}
/**
 * A number in a line's text: where it is, as character offsets.
 */
export interface NumberSpan {
  /**
   * The offset after the last character.
   */
  end: number
  /**
   * The first character's offset.
   */
  start: number
  /**
   * The number as written.
   */
  text: string
}
/**
 * One stat a line resolved to.
 */
export interface StatView {
  /**
   * The game's stat ID.
   */
  id: string
  /**
   * The value as text (`15`, `10 to 20`, `hidden`).
   */
  value: string
}
/**
 * The MCP server's state.
 */
export interface McpStatus {
  permissions: McpPermissions
  /**
   * Change requests, newest last.
   */
  requests: ChangeRequest[]
  /**
   * Whether it runs.
   */
  running: boolean
  /**
   * The bearer token, while it runs.
   */
  token?: string | null
  /**
   * Whether the token is kept between starts in the OS's protected
   * store (ADR-017 Amendment 1); `false` when it is made at each
   * start.
   */
  'token-kept'?: boolean
  /**
   * Its address, while it runs (`http://127.0.0.1:<port>/mcp`).
   */
  url?: string | null
}
/**
 * What clients may do.
 */
export interface McpPermissions {
  /**
   * Clients may request changes (off by default: read-only).
   */
  requests: boolean
  /**
   * Requests apply without asking (a standing grant the user can
   * revoke).
   */
  'standing-grant': boolean
}
/**
 * A change an MCP client asked for.
 */
export interface ChangeRequest {
  /**
   * The skill or configuration change, for such a request.
   */
  change?: BuildChange | null
  /**
   * The skill or configuration change's effect, calculated when it
   * arrived.
   */
  'change-preview'?: BuildChangePreview | null
  /**
   * The client's name, as it gave it.
   */
  client: string
  /**
   * The item edit, for an item request; `null` for a tree request.
   */
  edit?: ItemEdit | null
  /**
   * Why it failed, if it did.
   */
  error?: ApiError1 | null
  /**
   * Its ID, unique in the session.
   */
  id: number
  /**
   * The client's note, if any.
   */
  note?: string | null
  /**
   * Who asked (ADR-017 Amendment 2): an MCP client, or the in-app
   * assistant, whose requests never take the standing grant.
   */
  origin?: 'mcp' | 'assistant'
  /**
   * The item edit's effect, calculated when it arrived.
   */
  preview?: ItemEditPreview | null
  /**
   * Where it is.
   */
  status: 'pending' | 'applied' | 'declined' | 'failed'
  /**
   * The passive tree change, for a tree request.
   */
  tree?: TreeChange | null
  /**
   * The tree change's effect, calculated when it arrived.
   */
  'tree-preview'?: TreePreview | null
}
/**
 * A skill or configuration change's effect.
 */
export interface BuildChangePreview {
  /**
   * Each slice field before and after.
   */
  fields: FieldDelta[]
}
/**
 * One field before and after an edit.
 */
export interface FieldDelta {
  /**
   * Its value after, when computed and finite.
   */
  after?: number | null
  /**
   * Its value before, when computed and finite.
   */
  before?: number | null
  /**
   * The field's name.
   */
  field: string
  /**
   * Its state after.
   */
  'state-after': string
  /**
   * Its state before.
   */
  'state-before': string
}
/**
 * An item edit's effect, calculated by the application (never by the
 * requester).
 */
export interface ItemEditPreview {
  /**
   * Each slice field before and after.
   */
  fields: FieldDelta[]
  item: ItemView1
}
/**
 * The item as edited, with its lines' new statuses.
 */
export interface ItemView1 {
  /**
   * The base, if written.
   */
  base?: string | null
  card: ItemCard
  /**
   * The item's ID.
   */
  id: number
  /**
   * Every source line, in order.
   */
  lines: LineView[]
  /**
   * The name, if any.
   */
  name?: string | null
  /**
   * The rarity, if read.
   */
  rarity?: string | null
  /**
   * The slot it is in, if any.
   */
  slot?: string | null
}
/**
 * What clicking a node would do: allocate the path to it, or
 * deallocate it and what it leaves unconnected; with each slice
 * field before and after, when the build calculates.
 */
export interface TreePreview {
  /**
   * Each slice field before and after (empty without a
   * calculation).
   */
  fields: FieldDelta[]
  /**
   * The node.
   */
  node: number
  /**
   * Nodes allocated, from the allocated ones to the node.
   */
  path: number[]
  /**
   * Nodes deallocated, ascending.
   */
  removed: number[]
}
/**
 * A passive node's lines as the game prints them, each with the
 * stats it prints (the `passive_lines` query): a calc result names a
 * passive's stat by its ID, and this says which line that is.
 */
export interface PassiveLines {
  /**
   * Its lines, in the game's order.
   */
  lines: PassiveLine[]
  /**
   * Its name in the game data.
   */
  name: string
  /**
   * The node number.
   */
  node: number
}
/**
 * One line of a passive node.
 */
export interface PassiveLine {
  /**
   * The IDs of the stats the line prints.
   */
  stats: string[]
  /**
   * The line as the game prints it; a stat the descriptions cannot
   * print is its ID and value.
   */
  text: string
}
/**
 * An item edit's effect, calculated by the application (never by the
 * requester).
 */
export interface ItemEditPreview1 {
  /**
   * Each slice field before and after.
   */
  fields: FieldDelta[]
  item: ItemView1
}
/**
 * A recent build.
 */
export interface RecentEntry {
  /**
   * The ascendancy, if known.
   */
  ascendancy?: string | null
  /**
   * When it was last opened or saved, in seconds since the Unix
   * epoch.
   */
  at: number
  /**
   * The class, if known (UX-20; lists written before it have none).
   */
  class?: string | null
  /**
   * The ID the application issued for it (the UI opens a recent
   * build by it and never sends a path).
   */
  id: string
  /**
   * The character level, if known.
   */
  level?: number | null
  /**
   * The main skill, if known.
   */
  'main-skill'?: string | null
  /**
   * The display name.
   */
  name: string
  /**
   * The build document's path.
   */
  path: string
}
/**
 * A recovery snapshot (autosave) found at start.
 */
export interface RecoveryEntry {
  /**
   * The ascendancy, if known.
   */
  ascendancy?: string | null
  /**
   * The class, if known (a snapshot written before 2026-11-25 has
   * none of these four).
   */
  class?: string | null
  /**
   * Its ID (the file's stem).
   */
  id: string
  /**
   * The character level, if known.
   */
  level?: number | null
  /**
   * The main skill, if known.
   */
  'main-skill'?: string | null
  /**
   * The build's display name.
   */
  name: string
  /**
   * The file it was imported from, if any.
   */
  origin?: string | null
  /**
   * Where the build was saved, if it was.
   */
  path?: string | null
  /**
   * When it was written, in seconds since the Unix epoch.
   */
  'saved-at': number
}
/**
 * The snapshot query's answer.
 */
export interface Snapshot {
  /**
   * The open build, if any.
   */
  build?: BuildView | null
  calc: CalcStatus
  data: DataStatus
  /**
   * Whether the build changed since it was last saved or opened.
   */
  dirty: boolean
  history: HistoryView
  /**
   * Notices about the open build that are not errors (for example
   * `APP_RESOLUTION_CHANGED`: the build's stored resolutions differ
   * from this bundle's, so they stand and rolled values stay
   * unsettled).
   */
  notices: ApiError1[]
  /**
   * The file the build was imported from, if any; never written.
   */
  origin?: string | null
  /**
   * Where the build is saved (a build document), if it is.
   */
  path?: string | null
  /**
   * Increases with every change of the build (import, open, edit,
   * undo, redo); 0 before any build.
   */
  version: number
}
/**
 * The open build.
 */
export interface BuildView {
  /**
   * The ascendancy, if set.
   */
  ascendancy?: string | null
  /**
   * The class, if set.
   */
  class?: string | null
  /**
   * `complete` or `partial`: whether anything was not read.
   */
  completeness: string
  /**
   * The active config set's inputs and custom modifier blocks, if
   * the build has a config set.
   */
  config?: ConfigView | null
  /**
   * The config sets, in build order.
   */
  'config-sets': SetView[]
  /**
   * The build's dashboards, if it has any: the layout its author
   * chose to show it with (which components, which fields), never
   * calculated numbers; kept in the build file
   * (`set-dashboards`).
   */
  dashboards?: Dashboards | null
  /**
   * The data version the build is pinned to.
   */
  'data-version'?: DataVersionView | null
  /**
   * `poe1` or `poe2`.
   */
  game: string
  /**
   * `complete` or `partial` counting only what the calculation
   * reads: lines of items in use ([`ItemSummary::in_use`]) and the
   * custom modifier lines. A warning on an item of another item set
   * leaves it `complete` (UX walkthrough, UX-03).
   */
  'in-use-completeness': string
  /**
   * The item sets, in build order.
   */
  'item-sets': SetView[]
  /**
   * The items, in build order.
   */
  items: ItemSummary[]
  /**
   * The league the build is planned for (`challenge` when not
   * chosen).
   */
  league: 'challenge' | 'standard'
  /**
   * The character level, if set.
   */
  level?: number | null
  lines: LineCounts
  /**
   * The build's stages (PoB's loadouts: one per passive spec, with
   * the item, skill, and config sets linked to it), in spec order.
   */
  loadouts: LoadoutView[]
  /**
   * The main skill's gem names, if the build has a main group.
   */
  'main-skill'?: string | null
  /**
   * A display name: the file's stem, else "imported build" in the
   * UI's language (empty here).
   */
  name: string
  /**
   * The names of the active passive spec's allocated nodes, when the
   * loaded game data has them: a calc result's `passive` source
   * names its node by number.
   */
  'passive-names': NodeName[]
  /**
   * Whether the active item set uses its second weapon set (the
   * game's weapon swap, `II`).
   */
  'second-weapon-set': boolean
  /**
   * The active skill set's socket groups, in order: a calc result's
   * `gem` source names a group and a gem by their index here.
   */
  'skill-groups': SkillGroupView[]
  /**
   * The skill sets, in build order.
   */
  'skill-sets': SetView[]
  /**
   * The passive tree specs, in build order.
   */
  specs: SetView[]
  /**
   * The active passive spec as the tree editor sees it, when the
   * loaded data has a passive tree (passive tree plan, T5a).
   */
  tree?: TreeView | null
  /**
   * Lines with warnings: kept, shown, not calculated (ADR-015).
   */
  warnings: WarningView[]
}
/**
 * The active config set: its inputs and custom modifier blocks.
 */
export interface ConfigView {
  /**
   * Its custom modifier blocks, in order (the index is the key).
   */
  blocks: CustomBlockView[]
  /**
   * Its inputs, in build order (the name is the key).
   */
  inputs: ConfigInputView[]
  /**
   * The set's ID.
   */
  set: number
}
/**
 * One custom modifier block.
 */
export interface CustomBlockView {
  /**
   * Whether it applies.
   */
  enabled: boolean
  /**
   * The modifier lines read from the text, in order.
   */
  lines: CustomLineView[]
  /**
   * The text as written.
   */
  text: string
  /**
   * The title, if any.
   */
  title?: string | null
}
/**
 * One line of a custom modifier block.
 */
export interface CustomLineView {
  /**
   * Its status: `warning` when it did not resolve (kept, not
   * calculated, ADR-015).
   */
  status: 'matched' | 'adapted' | 'warning' | 'excluded' | 'continues' | 'other'
  /**
   * The text.
   */
  text: string
  /**
   * The typed kind it resolved to, if any (`custom-note`: a label or
   * comment with no effect; `custom-pattern`: read as PoB reads it).
   */
  typed?: string | null
}
/**
 * One config input.
 */
export interface ConfigInputView {
  /**
   * What it does to the computed fields.
   */
  effect: 'applied' | 'no-effect' | 'unmodelled'
  /**
   * The name, as the build's format writes it (PoB's option key).
   */
  name: string
  /**
   * Whether the value is a placeholder: the value a planner shows
   * for an input left unset.
   */
  placeholder: boolean
  /**
   * The value.
   */
  value:
    | {
        boolean: boolean
      }
    | {
        number: number
      }
    | {
        text: string
      }
}
/**
 * One item set, skill set, passive spec, or config set.
 */
export interface SetView {
  /**
   * Whether the calculation uses it.
   */
  active: boolean
  /**
   * The set's ID.
   */
  id: number
  /**
   * The title as written, if any (PoB's colour codes and `{1,2}`
   * loadout links included).
   */
  title?: string | null
}
/**
 * A data version.
 */
export interface DataVersionView {
  /**
   * `poe1` or `poe2`.
   */
  game: string
  /**
   * The bundle's data schema version.
   */
  'schema-version': number
  /**
   * The Steam build it was extracted from, if known.
   */
  'steam-build'?: number | null
}
/**
 * One item in a list.
 */
export interface ItemSummary {
  /**
   * The base, if written.
   */
  base?: string | null
  /**
   * The item's ID.
   */
  id: number
  /**
   * Whether the calculation reads it: in a slot of the active item
   * set that is in use, or in an allocated jewel socket of the
   * active passive spec.
   */
  'in-use': boolean
  /**
   * Its base's item class in the game data (`Bow`, `Quiver`, `Two
   * Hand Sword`, `LifeFlask`, ...), when the base is known.
   */
  'item-class'?: string | null
  /**
   * Whether its selected variant is a legacy version of a unique
   * (`Pre 3.7.0`): only Standard has such items.
   */
  legacy: boolean
  /**
   * The name, if any.
   */
  name?: string | null
  /**
   * `normal`, `magic`, `rare`, `unique`, `relic`, if read.
   */
  rarity?: string | null
  /**
   * Its requirements (level, attributes), as on its card (B-2:
   * the equipment panel checks them against the character).
   */
  requirements?: Requirements | null
  /**
   * The item sets that hold it, by ID.
   */
  sets: number[]
  /**
   * The slot it is in, in the active item set, if any.
   */
  slot?: string | null
  /**
   * Its sockets as linked groups, each a string of colours (`R`,
   * `G`, `B`, `W`, `A` abyssal) in socket order: `R-R-G B` is
   * `["RRG", "B"]`. Empty without a `Sockets` line.
   */
  sockets: string[]
  /**
   * The allocated jewel socket of the active spec it is in, by node
   * number, if any.
   */
  'tree-socket'?: number | null
  /**
   * Its lines with warnings.
   */
  warnings: number
}
/**
 * The import's counts.
 */
export interface LineCounts {
  /**
   * Resolved after an import tolerance.
   */
  adapted: number
  /**
   * Excluded by the item (another variant, a custom line, a
   * section without effect).
   */
  excluded: number
  /**
   * Resolved to game stats exactly.
   */
  matched: number
  /**
   * Modifier lines.
   */
  modifiers: number
  /**
   * With a warning.
   */
  warnings: number
}
/**
 * A stage of the build (PoB's loadout): a passive spec and the sets
 * linked to it, switched together.
 */
export interface LoadoutView {
  /**
   * Whether the build uses this spec and every linked set.
   */
  active: boolean
  /**
   * The linked config set, if one is.
   */
  'config-set'?: number | null
  /**
   * The linked item set, if one is.
   */
  'item-set'?: number | null
  /**
   * The linked skill set, if one is.
   */
  'skill-set'?: number | null
  /**
   * The passive spec's ID (the stage's key).
   */
  spec: number
  /**
   * The title, without colour codes and links.
   */
  title: string
}
/**
 * A passive node's name.
 */
export interface NodeName {
  /**
   * Its name in the game data.
   */
  name: string
  /**
   * The node number.
   */
  node: number
}
/**
 * One socket group of the active skill set.
 */
export interface SkillGroupView {
  /**
   * Whether the group is enabled.
   */
  enabled: boolean
  /**
   * Its gems, in order.
   */
  gems: GemView[]
  /**
   * The label, if any.
   */
  label?: string | null
  /**
   * Whether it is the build's main skill group.
   */
  main: boolean
  /**
   * The slot it is socketed in, if any.
   */
  slot?: string | null
}
/**
 * One gem of a socket group.
 */
export interface GemView {
  /**
   * Its colour, when the game data knows it: `red`, `green`,
   * `blue`, or `white`.
   */
  colour?: string | null
  /**
   * Whether the gem is enabled.
   */
  enabled: boolean
  /**
   * The level.
   */
  level: number
  /**
   * Whether it is the build's main skill (in the main group, the
   * active skill the group's main skill names).
   */
  main: boolean
  /**
   * The name as written, if any.
   */
  name?: string | null
  /**
   * The quality.
   */
  quality: number
  /**
   * The socket it sits in, by index in its slot's item (PoB fills a
   * slot's sockets with its groups' gems in order); `None` when the
   * group has no slot or the item has no socket left for it.
   */
  socket?: number | null
  /**
   * Whether it is a support, when the game data knows the gem.
   */
  support?: boolean | null
  /**
   * For a support: the gems of the group (by index) it can support,
   * as the calculation matches supports to a skill.
   */
  supports: number[]
}
/**
 * The active passive spec as the tree editor sees it.
 */
export interface TreeView {
  /**
   * The ascendancy's number within the class, 0 for none.
   */
  ascendancy: number
  /**
   * Ascendancy points spent.
   */
  'ascendancy-points': number
  /**
   * The class's number (PoB's `classId`).
   */
  class: number
  /**
   * The nodes the spec's socketed cluster jewels add, placed, and
   * the nested sockets they change (passive tree plan, T5b): drawn
   * over the layout's node of the same ID, ascending.
   */
  'cluster-nodes'?: TreeNodeView[]
  /**
   * The cluster jewel sockets the spec's tree has (the layout's and
   * the added ones), with the largest cluster jewel each takes.
   */
  'cluster-sockets'?: TreeClusterSocket[]
  /**
   * What converting the spec to the loaded data's tree version
   * would do, when it is locked for its version
   * (`convert-tree-version`, T5b): the preview the screen confirms.
   */
  convert?: TreeConversion | null
  /**
   * The jewels socketed in the spec's sockets.
   */
  jewels?: TreeJewel[]
  /**
   * Allocated nodes the editor keeps but does not edit: ones the
   * tree lacks or does not model (bloodline passives, cluster
   * jewels' nodes), ascending.
   */
  kept: number[]
  /**
   * Why the spec cannot be edited, when it cannot: its tree version
   * differs from the loaded data's, or its class is not known. The
   * tree is then shown, not edited.
   */
  locked?: string | null
  /**
   * The chosen mastery effects.
   */
  masteries: MasteryChoice[]
  /**
   * The allocated nodes, ascending (starts included).
   */
  nodes: number[]
  /**
   * Passive points spent (PoB's count, never enforced).
   */
  points: number
  /**
   * The passive points a character of the build's level has: one a
   * level after the first, and the quests' by the act that level
   * is expected in (a quest's choice that gives a point counted
   * from the act after it). An estimate while the character is
   * still in the acts (it may be ahead of its quests or behind
   * them). Absent when the build names no level.
   */
  'points-available'?: number | null
  /**
   * The spec's ID.
   */
  spec: number
}
/**
 * One node of the tree.
 */
export interface TreeNodeView {
  /**
   * Whether only an anointment grants it (the passives table's
   * `anoint_only`: Blight's notables): drawn where the tree data
   * places it, as PoB does, never allocated on the tree (additive,
   * 2026-11-24).
   */
  'anoint-only'?: boolean
  /**
   * The ascendancy it belongs to (its ID), if any.
   */
  ascendancy?: string | null
  /**
   * Whether it exists only once a cluster jewel is socketed (a
   * nested socket or position proxy): not drawn, as PoB does not.
   */
  'cluster-area'?: boolean
  /**
   * Its flavour text, as the game shows it under a keystone's lines
   * (the game data's; B-2 item evidence), lines split by `\n`.
   */
  flavour?: string | null
  /**
   * Its group's index.
   */
  group: number
  /**
   * Its number.
   */
  id: number
  /**
   * What it is.
   */
  kind:
    | 'normal'
    | 'notable'
    | 'keystone'
    | 'mastery'
    | 'jewel-socket'
    | 'cluster-socket'
    | 'class-start'
    | 'ascendancy-start'
  /**
   * Its stat lines as the game prints them.
   */
  lines: string[]
  /**
   * The nodes it links to with a higher number (each link once).
   */
  links: number[]
  /**
   * For a mastery: its mastery group's ID.
   */
  'mastery-group'?: string | null
  /**
   * Whether the editor allocates it.
   */
  modelled: boolean
  /**
   * Its name.
   */
  name: string
  /**
   * Its orbit.
   */
  orbit: number
  /**
   * Where it is drawn, when the tree is placed.
   */
  position?: TreePoint | null
}
/**
 * A point on the tree.
 */
export interface TreePoint {
  /**
   * x.
   */
  x: number
  /**
   * y (down is positive).
   */
  y: number
}
/**
 * A cluster jewel socket of a spec's tree.
 */
export interface TreeClusterSocket {
  /**
   * The socket node.
   */
  node: number
  /**
   * The largest cluster jewel it takes: `small`, `medium`, or
   * `large` (any jewel takes a socket too).
   */
  size: 'small' | 'medium' | 'large'
}
/**
 * A spec's conversion to the loaded data's tree version.
 */
export interface TreeConversion {
  /**
   * The allocated nodes the conversion deallocates (the version
   * lacks them, or they no longer connect), ascending.
   */
  dropped: number[]
  /**
   * The version it converts to.
   */
  version: string
}
/**
 * A jewel in a tree socket.
 */
export interface TreeJewel {
  /**
   * The item's ID.
   */
  item: number
  /**
   * The socket node.
   */
  node: number
}
/**
 * A mastery and its chosen effect.
 */
export interface MasteryChoice {
  /**
   * The effect (its hash, as builds name it).
   */
  effect: number
  /**
   * The mastery node.
   */
  node: number
}
/**
 * A line with a warning.
 */
export interface WarningView {
  /**
   * The stable code.
   */
  code: string
  /**
   * Whether the line's item is in use ([`ItemSummary::in_use`]): a
   * warning on an item not in use does not touch the calculation.
   */
  'in-use': boolean
  /**
   * The item's ID.
   */
  item: number
  /**
   * The item's name, if any.
   */
  'item-name'?: string | null
  /**
   * The line's index.
   */
  line: number
  /**
   * A modifier line as the game prints it, its roll applied and
   * its prefixes left out ([`LineView::shown`]); `None` when the
   * line is shown as written (additive, 2026-11-25).
   */
  shown?: string | null
  /**
   * The line as written.
   */
  text: string
  /**
   * The variants (1-based) the line belongs to
   * ([`LineView::variants`]); empty for every variant (additive,
   * 2026-11-25).
   */
  variants?: number[]
}
/**
 * The calculation of the latest version.
 */
export interface CalcStatus {
  /**
   * Why the latest calculation failed, if it did.
   */
  error?: ApiError1 | null
  /**
   * The result's overall state (`complete`, `partial`,
   * `unsupported`, `indeterminate`), when there is one.
   */
  'result-state'?: string | null
  /**
   * Where it is.
   */
  state: 'idle' | 'running' | 'done' | 'failed'
  /**
   * The version of the result held (`result` is of it); may be
   * older than the snapshot's while a calculation runs.
   */
  version: number
}
/**
 * The game data the application calculates with.
 */
export interface DataStatus {
  /**
   * The loaded bundle's ID, when it is an installed one (a folder
   * picked for development, or `LOOM_BUNDLE_DIR`, has none: it is
   * unsigned and not installed).
   */
  active?: string | null
  /**
   * The bundle folder, if one is set.
   */
  bundle?: string | null
  /**
   * The bundle's data version, when it loaded.
   */
  'data-version'?: DataVersionView | null
  /**
   * Why the bundle did not load, if it did not (a stable code).
   */
  error?: ApiError1 | null
  /**
   * The bundles installed in the application's `bundles/` folder,
   * newest first (B-1). The UI switches between them by ID with
   * [`Command::UseBundle`]; paths never reach the webview.
   */
  installed?: InstalledBundle[]
  /**
   * The game data is still loading at start (Phase 5, P7): the
   * first screen comes before it. Its version, or why it did not
   * load, follows in a later snapshot.
   */
  loading?: boolean
  /**
   * Something to tell the user about the choice of data that is not
   * an error: `APP_BUNDLE_FALLBACK` when the remembered bundle did
   * not load and the newest installed one was taken instead.
   */
  notice?: ApiError1 | null
  /**
   * The installed bundle the open build was made with, when it is not
   * the loaded one (ADR-010: never switched silently; the UI offers
   * it).
   */
  pinned?: string | null
  /**
   * Installed bundles that do not load (Phase 5, P-e): unsigned or
   * signed by an unknown key until the user accepts them; for good
   * when the signature fails, the key is revoked, or files are
   * damaged.
   */
  quarantined?: QuarantinedBundle[]
  /**
   * The passive tree version the application gives the engine for
   * this bundle, if known; it names the game's patch (`3_29` is
   * patch 3.29), which the UI shows (UX-14).
   */
  'tree-version'?: string | null
}
/**
 * A bundle installed in the application's `bundles/` folder.
 */
export interface InstalledBundle {
  /**
   * Whether the user accepted it from quarantine (unsigned, or an
   * unknown key).
   */
  accepted?: boolean
  'data-version': DataVersionView1
  /**
   * Its ID: `<game>/<steam build>-s<data schema>`.
   */
  id: string
  /**
   * The key that signed it, when a trusted one did (Phase 5, P-e).
   */
  'signed-by'?: string | null
  /**
   * The passive tree version the application knows for it, if any:
   * the game's patch (`3_29` is patch 3.29; UX-14).
   */
  'tree-version'?: string | null
}
/**
 * A data version.
 */
export interface DataVersionView1 {
  /**
   * `poe1` or `poe2`.
   */
  game: string
  /**
   * The bundle's data schema version.
   */
  'schema-version': number
  /**
   * The Steam build it was extracted from, if known.
   */
  'steam-build'?: number | null
}
/**
 * An installed bundle that does not load (Phase 5, P-e).
 */
export interface QuarantinedBundle {
  /**
   * Whether the user may accept it ([`Command::AcceptBundle`]):
   * `unsigned` and `unknown-key` only.
   */
  acceptable: boolean
  /**
   * Its size in bytes.
   */
  bytes: number
  'data-version': DataVersionView2
  /**
   * Its number of files.
   */
  files: number
  /**
   * Its ID: `<game>/<steam build>-s<data schema>`.
   */
  id: string
  /**
   * The signing key's ID, when signed.
   */
  'key-id'?: string | null
  /**
   * The SHA-256 of its manifest (`bundle.json`), shown to the user,
   * who accepts exactly it.
   */
  'manifest-sha256': string
  /**
   * Why: `unsigned`, `unknown-key`, `bad-signature`, `revoked`,
   * `damaged`.
   */
  reason: string
}
/**
 * A data version.
 */
export interface DataVersionView2 {
  /**
   * `poe1` or `poe2`.
   */
  game: string
  /**
   * The bundle's data schema version.
   */
  'schema-version': number
  /**
   * The Steam build it was extracted from, if known.
   */
  'steam-build'?: number | null
}
/**
 * Undo and redo.
 */
export interface HistoryView {
  /**
   * Whether there is a change to redo.
   */
  'can-redo': boolean
  /**
   * Whether there is a change to undo.
   */
  'can-undo': boolean
  /**
   * What redo would apply again.
   */
  redo?: HistoryEntry | null
  /**
   * What undo would revert.
   */
  undo?: HistoryEntry | null
}
/**
 * One change in the history (ADR-017: an addon's change is recorded
 * like the user's).
 */
export interface HistoryEntry {
  /**
   * The item it changed (for `item-set`: the item set it made
   * active).
   */
  item: number
  /**
   * What it was.
   */
  kind:
    | 'item-edit'
    | 'request-applied'
    | 'item-set'
    | 'loadout'
    | 'skill-set'
    | 'skill-edit'
    | 'config'
    | 'league'
    | 'weapon-set'
    | 'tree'
    | 'tree-specs'
    | 'tree-request-applied'
    | 'item-added'
    | 'dashboards'
  /**
   * The change request it applied, when an MCP client asked for it.
   */
  request?: number | null
}
/**
 * A stage's tree and equipment (the `stage_view` query).
 */
export interface StageView {
  /**
   * The spec's allocated nodes, ascending: the IDs
   * [`TreeView::nodes`] gives when the stage is the active one.
   */
  nodes: number[]
  /**
   * The items in the slots of the stage's item set (the linked one,
   * else the one the build keeps when the stage is chosen), in
   * build order.
   */
  slots: StageSlot[]
  /**
   * The passive spec's ID (the stage's key, as [`LoadoutView`]'s).
   */
  spec: number
  /**
   * The title, without colour codes and links.
   */
  title: string
}
/**
 * An item in a slot of a stage's item set.
 */
export interface StageSlot {
  /**
   * The item's ID ([`ItemSummary::id`]).
   */
  item: number
  /**
   * The slot, as [`ItemSummary::slot`] names it.
   */
  slot: string
}
/**
 * The loaded data's passive tree.
 */
export interface TreeLayout {
  /**
   * The classes, by number.
   */
  classes: TreeClassView[]
  /**
   * The groups' centres, by group index.
   */
  groups: TreePoint[]
  /**
   * Each mastery group's effects.
   */
  masteries: MasteryGroupView[]
  /**
   * The nodes, ascending.
   */
  nodes: TreeNodeView[]
  /**
   * Each orbit's radius.
   */
  'orbit-radii': number[]
  /**
   * Whether nodes have positions (the bundle has the layout
   * constants); without them the tree is listed, not drawn.
   */
  placed: boolean
  /**
   * The tree version, when known.
   */
  'tree-version'?: string | null
}
/**
 * A class on the tree.
 */
export interface TreeClassView {
  /**
   * Its ascendancies.
   */
  ascendancies: TreeAscendancyView[]
  /**
   * Its name.
   */
  name: string
  /**
   * Its number (PoB's `classId`).
   */
  number: number
  /**
   * Its start node.
   */
  start: number
}
/**
 * An ascendancy on the tree.
 */
export interface TreeAscendancyView {
  /**
   * Its quote, as the game shows it in the ascendancy's circle (the
   * game data's; B-2 item evidence), lines split by `\n`.
   */
  flavour?: string | null
  /**
   * The quote's colour (`r,g,b`), when the data gives one.
   */
  'flavour-colour'?: string | null
  /**
   * Its ID (what nodes name).
   */
  id: string
  /**
   * Its name.
   */
  name: string
  /**
   * Its number within the class (PoB's `ascendClassId`).
   */
  number: number
  /**
   * Its start node, if any.
   */
  start?: number | null
}
/**
 * A mastery group's effects.
 */
export interface MasteryGroupView {
  /**
   * Its effects.
   */
  effects: MasteryEffectView[]
  /**
   * Its ID.
   */
  id: string
}
/**
 * A mastery effect.
 */
export interface MasteryEffectView {
  /**
   * Its hash (what builds name).
   */
  effect: number
  /**
   * Its stat lines as the game prints them.
   */
  lines: string[]
}
/**
 * What clicking a node would do: allocate the path to it, or
 * deallocate it and what it leaves unconnected; with each slice
 * field before and after, when the build calculates.
 */
export interface TreePreview1 {
  /**
   * Each slice field before and after (empty without a
   * calculation).
   */
  fields: FieldDelta[]
  /**
   * The node.
   */
  node: number
  /**
   * Nodes allocated, from the allocated ones to the node.
   */
  path: number[]
  /**
   * Nodes deallocated, ascending.
   */
  removed: number[]
}
/**
 * The loaded data's passive tree sprites, when its bundle has
 * them.
 */
export interface TreeSprites {
  /**
   * The export's categories (`normalActive`, `frame`, ...).
   */
  categories: TreeSpriteCategory[]
  /**
   * The nodes' art, by node.
   */
  nodes: TreeNodeArt[]
  /**
   * The sheets, each once.
   */
  sheets: TreeSpriteSheet[]
  /**
   * The export's zoom level the sheets are for.
   */
  zoom: number
}
/**
 * One export category's sprites.
 */
export interface TreeSpriteCategory {
  /**
   * Its sheet's file name.
   */
  file: string
  /**
   * Its name.
   */
  name: string
  /**
   * Its sprites, by name.
   */
  sprites: TreeSprite[]
}
/**
 * One sprite on a sheet, in pixels.
 */
export interface TreeSprite {
  /**
   * Height.
   */
  h: number
  /**
   * Its name (an icon path, or a frame's name).
   */
  name: string
  /**
   * Width.
   */
  w: number
  /**
   * Left.
   */
  x: number
  /**
   * Top.
   */
  y: number
}
/**
 * A node's art, as the export names it.
 */
export interface TreeNodeArt {
  /**
   * A mastery's icon once it is chosen.
   */
  'active-icon'?: string | null
  /**
   * Its icon (a passive's).
   */
  icon?: string | null
  /**
   * A mastery's icon until it is chosen.
   */
  'inactive-icon'?: string | null
  /**
   * The node.
   */
  node: number
}
/**
 * A sheet's image.
 */
export interface TreeSpriteSheet {
  /**
   * Its file name, as the categories name it.
   */
  file: string
  /**
   * The image as a `data:` URL (the bundle's bytes, unmodified).
   */
  image: string
}
/**
 * Application updates (Phase 5, P-d).
 */
export interface UpdateStatus {
  /**
   * The package this build came from: `nsis`, `msi`, `app-image`,
   * `deb`, or `plain` (the portable zip, or a development build).
   */
  artifact: string
  /**
   * Whether this build can check at all (it carries an update key).
   */
  available: boolean
  /**
   * Whether a check has answered since the application started.
   */
  checked: boolean
  /**
   * A check runs.
   */
  checking: boolean
  /**
   * The running version.
   */
  current: string
  /**
   * Why the last check or install failed, if it did.
   */
  error?: ApiError1 | null
  /**
   * Whether this package installs an update itself (`nsis`, `msi`,
   * `app-image`); the others only link to the release.
   */
  installs: boolean
  /**
   * The mode.
   */
  mode: 'automatic-check' | 'manual' | 'strict-offline'
  /**
   * The last check's newer version, if it found one.
   */
  offer?: UpdateOffer | null
}
/**
 * A newer version the update feed offers (lower or equal versions are
 * never offered).
 */
export interface UpdateOffer {
  /**
   * When it was published (RFC 3339), if the feed says.
   */
  date?: string | null
  /**
   * Its release notes.
   */
  notes?: string | null
  /**
   * Its release page.
   */
  url: string
  /**
   * Its version.
   */
  version: string
}
/**
 * A what-if query.
 */
export interface WhatIfRequest {
  /**
   * What varies from point to point.
   */
  vary:
    | 'stages'
    | {
        'gem-level': {
          /**
           * The first level, at least 1.
           */
          from: number
          /**
           * The gem's index in the group.
           */
          gem: number
          /**
           * The socket group's index in the active skill set.
           */
          group: number
          /**
           * The last level.
           */
          to: number
        }
      }
    | {
        'character-level': {
          /**
           * The first level, at least 1.
           */
          from: number
          /**
           * The distance between two points, at least 1.
           */
          step: number
          /**
           * The last level, at most 100.
           */
          to: number
        }
      }
    | {
        'config-number': {
          /**
           * The first value.
           */
          from: number
          /**
           * The input's name.
           */
          name: string
          /**
           * How many points, at least 2.
           */
          steps: number
          /**
           * The last value, above `from`.
           */
          to: number
        }
      }
}
/**
 * A what-if query's answer.
 */
export interface WhatIfSeries {
  /**
   * The points.
   */
  points: WhatIfPoint[]
}
/**
 * One point of a what-if series: the build with one stage chosen or
 * one value set, calculated.
 */
export interface WhatIfPoint {
  /**
   * Whether this point is the build as it is now: the active stage,
   * or the value the build has.
   */
  current: boolean
  /**
   * Each slice field at this point.
   */
  fields: WhatIfField[]
  /**
   * The stage's title, without colour codes and links (as
   * [`LoadoutView`]'s), or the swept value as text.
   */
  label: string
  /**
   * The swept value; for stages, the stage's index from 0.
   */
  x: number
}
