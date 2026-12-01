// The assistant panel's state (ADR-017 Amendment 2; plan step C7): the
// chat as the panel shows it, built from the shell's events. Nothing of it
// is kept: it lives in memory, as the shell's chat does.
import { createSlice, type PayloadAction } from '@reduxjs/toolkit'

import type {
  ApiError,
  AssistantEvent,
  AssistantSettings,
  AssistantStatus,
  LoomApi,
} from '../api/types'

/** One line of the chat, in order. */
export type ChatLine =
  | { kind: 'user'; text: string }
  /** Answer text, grown as it streams. */
  | { kind: 'answer'; text: string }
  /** A tool Claude used: running until `done`. */
  | {
      kind: 'tool'
      name: string
      done: boolean
      error: boolean
      cut?: { total: number; sent: number }
    }
  | { kind: 'fallback'; from: string; to: string }
  /** How the answer ended, when it is worth saying. */
  | {
      kind: 'end'
      outcome:
        'refused' | 'cut-off' | 'round-limit' | 'context-full' | 'cancelled'
    }
  | { kind: 'error'; error: ApiError; text: string }
  /** The answer's estimated cost. */
  | { kind: 'cost'; message: number; chat: number; partial: boolean }

export interface AssistantState {
  /** Whether the panel is open. */
  open: boolean
  status: AssistantStatus | null
  lines: ChatLine[]
  /** An answer is being written. */
  answering: boolean
  /** The model is thinking (no text yet since the last tool). */
  thinking: boolean
  /** The consent dialog is open, with the message waiting for it. */
  consent: string | null
  /** The chat's cost passed the warning, and the user did not dismiss it. */
  warned: boolean
  /** The user dismissed the warning for this chat. */
  warningDismissed: boolean
}

const initialState: AssistantState = {
  open: false,
  status: null,
  lines: [],
  answering: false,
  thinking: false,
  consent: null,
  warned: false,
  warningDismissed: false,
}

const slice = createSlice({
  name: 'assistant',
  initialState,
  reducers: {
    open(state, action: PayloadAction<boolean>) {
      state.open = action.payload
    },
    status(state, action: PayloadAction<AssistantStatus>) {
      state.status = action.payload
      if (!action.payload.answering) state.answering = false
    },
    consent(state, action: PayloadAction<string | null>) {
      state.consent = action.payload
    },
    asked(state, action: PayloadAction<string>) {
      state.lines.push({ kind: 'user', text: action.payload })
      state.answering = true
      state.thinking = true
    },
    failedToSend(
      state,
      action: PayloadAction<{ error: ApiError; text: string }>,
    ) {
      // Not sent: the message goes back to the box.
      const last = state.lines[state.lines.length - 1]
      if (last?.kind === 'user') state.lines.pop()
      state.lines.push({ kind: 'error', ...action.payload })
      state.answering = false
      state.thinking = false
    },
    cleared(state) {
      state.lines = []
      state.warned = false
      state.warningDismissed = false
    },
    dismissWarning(state) {
      state.warned = false
      state.warningDismissed = true
    },
    event(state, action: PayloadAction<AssistantEvent>) {
      const e = action.payload
      const last = state.lines[state.lines.length - 1]
      if (e === 'thinking') {
        state.thinking = true
      } else if ('text' in e) {
        state.thinking = false
        if (last?.kind === 'answer') last.text += e.text.text
        else state.lines.push({ kind: 'answer', text: e.text.text })
      } else if ('tool-started' in e) {
        state.thinking = true
        state.lines.push({
          kind: 'tool',
          name: e['tool-started'].name,
          done: false,
          error: false,
        })
      } else if ('tool-finished' in e) {
        const f = e['tool-finished']
        const tool = [...state.lines]
          .reverse()
          .find((l) => l.kind === 'tool' && l.name === f.name && !l.done)
        if (tool?.kind === 'tool') {
          tool.done = true
          tool.error = f.error
          if (f.cut != null) tool.cut = f.cut
        }
      } else if ('fallback' in e) {
        state.lines.push({ kind: 'fallback', ...e.fallback })
      } else if ('cost' in e) {
        // One cost line per answer: the latest replaces it.
        const at = state.lines.findLastIndex((l) => l.kind === 'user')
        const old = state.lines.findIndex((l, i) => i > at && l.kind === 'cost')
        const line: ChatLine = { kind: 'cost', ...e.cost }
        if (old >= 0) state.lines.splice(old, 1)
        state.lines.push(line)
        const limit = state.status?.['spend-warning']
        if (limit != null && e.cost.chat > limit && !state.warningDismissed) {
          state.warned = true
        }
        if (state.status !== null) {
          state.status.cost = e.cost.chat
          state.status['cost-partial'] = e.cost.partial
        }
      } else if ('done' in e) {
        state.answering = false
        state.thinking = false
        const outcome = e.done.outcome
        if (outcome !== 'answered') state.lines.push({ kind: 'end', outcome })
        // A refused message was taken back by the shell: so here.
        if (outcome === 'refused') {
          const at = state.lines.findLastIndex((l) => l.kind === 'user')
          if (at >= 0) {
            state.lines = [
              ...state.lines.slice(0, at),
              ...state.lines.slice(at + 1).filter((l) => l.kind === 'end'),
            ]
          }
        }
      } else if ('failed' in e) {
        state.answering = false
        state.thinking = false
        state.lines.push({ kind: 'error', error: e.failed.error, text: '' })
      }
    },
  },
})

export const assistantReducer = slice.reducer
export const assistantActions = slice.actions

type Dispatch = (action: unknown) => unknown

/** Reads the assistant's state. */
export async function loadAssistant(dispatch: Dispatch, api: LoomApi) {
  const status = await api.assistantStatus().catch(() => null)
  if (status !== null) dispatch(assistantActions.status(status))
}

/** Follows the answers (`onAssistant`): its events, and the state once an
 * answer ends. */
export async function followAssistant(
  dispatch: Dispatch,
  api: LoomApi,
  ended: () => void,
) {
  return api.onAssistant((event) => {
    dispatch(assistantActions.event(event))
    if (typeof event === 'object' && ('done' in event || 'failed' in event)) {
      void loadAssistant(dispatch, api)
      ended()
    }
  })
}

export type { AssistantSettings }
