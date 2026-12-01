// The assistant (ADR-017 Amendment 2; plan step C7), to the mockups the
// maintainer approved on 2026-11-30: the side panel, the consent dialog,
// and the settings on the AI connection page.
//
// Claude's words are untrusted: they are shown as text, with paragraphs,
// lists, and bold only ([`RichText`]). No HTML, no images, no links: a URL
// stays text the user can copy.
import { Dialog } from 'radix-ui'
import {
  Fragment,
  useEffect,
  useId,
  useRef,
  useState,
  type KeyboardEvent,
  type ReactNode,
} from 'react'

import type { AssistantStatus, ChangeRequest } from '../api/types'
import { Badge, ErrorCode, Icon } from '../components'
import { errorText, t, tDynamic, tOr } from '../i18n'
import {
  actions,
  answerConsent,
  askClaude,
  assistantActions,
  assistantCall,
  newChat,
  refreshAssistant,
  saveAssistantSettings,
  stopClaude,
  turnClaudeOff,
} from '../store'
import type { ChatLine } from '../store/assistant'
import { useAppDispatch, useAppSelector } from '../util'
import { Request } from './Other'

/** A cost in dollars, as the panel says it. */
function dollars(n: number): string {
  if (n > 0 && n < 0.01) return '<$0.01'
  return `$${n.toFixed(2)}`
}

/** Bold runs (`**text**`) in a line, as text. */
function inline(text: string): ReactNode[] {
  return text
    .split(/(\*\*[^*]+\*\*)/g)
    .map((part, i) =>
      part.startsWith('**') && part.endsWith('**') && part.length > 4 ? (
        <strong key={i}>{part.slice(2, -2)}</strong>
      ) : (
        <Fragment key={i}>{part}</Fragment>
      ),
    )
}

/** Claude's answer as text: paragraphs, `-`/`*`/`1.` lists, and bold.
 * Everything else (HTML, images, links) stays literal text. */
export function RichText({ text }: { text: string }) {
  const blocks = text.split(/\n{2,}/)
  return (
    <>
      {blocks.map((block, b) => {
        const lines = block.split('\n')
        const bullet = /^\s*(?:[-*]|\d+\.)\s+/
        if (lines.every((l) => bullet.test(l) || l.trim() === '')) {
          const ordered = /^\s*\d+\./.test(lines[0] ?? '')
          const items = lines
            .filter((l) => l.trim() !== '')
            .map((l, i) => <li key={i}>{inline(l.replace(bullet, ''))}</li>)
          return ordered ? <ol key={b}>{items}</ol> : <ul key={b}>{items}</ul>
        }
        return (
          <p key={b}>
            {lines.map((l, i) => (
              <Fragment key={i}>
                {i > 0 && <br />}
                {inline(l)}
              </Fragment>
            ))}
          </p>
        )
      })}
    </>
  )
}

function toolText(line: Extract<ChatLine, { kind: 'tool' }>): string {
  const what = tDynamic(`assistant.tool.${line.name}`, 'assistant.tool.other', {
    name: line.name,
  })
  if (line.error) return t('assistant.toolFailed', { what })
  if (line.cut != null) {
    return t('assistant.toolCut', {
      what,
      sent: line.cut.sent,
      total: line.cut.total,
    })
  }
  return what
}

function modelName(status: AssistantStatus): string {
  const m = status.models.find((x) => x.id === status.model)
  return (m?.name ?? status.model).replace(/^Claude /, '')
}

/** The tools of one stretch, as quiet lines. */
function ToolLines({
  tools,
}: {
  tools: Extract<ChatLine, { kind: 'tool' }>[]
}) {
  return (
    <ul className="assistant-tools" aria-label={t('assistant.looked')}>
      {tools.map((l, i) => (
        <li key={i} className={l.error ? 'failed' : undefined}>
          <span aria-hidden="true">{l.done ? (l.error ? '×' : '✓') : '…'}</span>{' '}
          {toolText(l)}
        </li>
      ))}
    </ul>
  )
}

/** The chat's lines, tools grouped. */
function Lines({ lines }: { lines: ChatLine[] }) {
  const dispatch = useAppDispatch()
  const out: ReactNode[] = []
  let tools: Extract<ChatLine, { kind: 'tool' }>[] = []
  const flush = (key: string) => {
    if (tools.length > 0) out.push(<ToolLines key={key} tools={tools} />)
    tools = []
  }
  lines.forEach((line, i) => {
    if (line.kind === 'tool') {
      tools.push(line)
      return
    }
    flush(`tools-${i}`)
    switch (line.kind) {
      case 'user':
        out.push(
          <div key={i} className="assistant-user">
            <span className="visually-hidden">{t('assistant.you')}: </span>
            {line.text}
          </div>,
        )
        break
      case 'answer':
        out.push(
          <div key={i} className="assistant-answer">
            <RichText text={line.text} />
          </div>,
        )
        break
      case 'fallback':
        out.push(
          <p key={i} className="muted small-text">
            {t('assistant.fallback', { from: line.from, to: line.to })}
          </p>,
        )
        break
      case 'cost':
        out.push(
          <p key={i} className="assistant-cost">
            {t('assistant.cost', {
              message: dollars(line.message),
              chat: dollars(line.chat),
            })}
            {line.partial && <> {t('assistant.costPartial')}</>}
          </p>,
        )
        break
      case 'end':
        out.push(
          line.outcome === 'refused' ? (
            <div key={i} className="assistant-note" role="status">
              <strong>{t('assistant.refusedTitle')}</strong>
              <span>{t('assistant.refusedHelp')}</span>
            </div>
          ) : (
            <p key={i} className="muted small-text" role="status">
              {t(`assistant.end.${line.outcome}`)}
            </p>
          ),
        )
        break
      case 'error':
        out.push(
          <div key={i} className="assistant-error" role="alert">
            <strong>{t('assistant.errorTitle')}</strong>
            <span>
              {errorText(line.error.code)}
              {line.text !== '' && <> {t('assistant.kept')}</>}
            </span>
            {line.text !== '' && (
              <div className="row">
                <button
                  type="button"
                  className="primary"
                  onClick={() => void dispatch(askClaude(line.text))}
                >
                  {t('assistant.tryAgain')}
                </button>
              </div>
            )}
            <ErrorCode code={line.error.code} />
            {['CLAUDE_AUTH', 'CLAUDE_PERMISSION', 'ASSISTANT_NO_KEY'].includes(
              line.error.code,
            ) && (
              <span className="small-text muted">
                {t('assistant.wrongKey')}{' '}
                <button
                  type="button"
                  className="link"
                  onClick={() => dispatch(actions.go('ai'))}
                >
                  {t('assistant.openSettings')}
                </button>
              </span>
            )}
          </div>,
        )
        break
    }
  })
  flush('tools-end')
  return <>{out}</>
}

const NO_REQUESTS: ChangeRequest[] = []

/** The side panel. */
export function AssistantPanel() {
  const dispatch = useAppDispatch()
  const state = useAppSelector((s) => s.assistant)
  const screen = useAppSelector((s) => s.ui.screen)
  const items = useAppSelector((s) => s.session.snapshot?.build?.items ?? [])
  const offline = useAppSelector(
    (s) =>
      s.lists.updates?.mode === 'strict-offline' ||
      s.assistant.status?.offline === true,
  )
  const requests = useAppSelector(
    (s) => s.lists.mcp?.requests ?? NO_REQUESTS,
  ).filter((r) => r.origin === 'assistant' && r.status === 'pending')
  const [draft, setDraft] = useState('')
  const box = useRef<HTMLTextAreaElement>(null)
  const end = useRef<HTMLDivElement>(null)
  const inputId = useId()
  useEffect(() => {
    end.current?.scrollIntoView?.({ block: 'end' })
  }, [state.lines.length, requests.length])
  useEffect(() => {
    box.current?.focus()
    void dispatch(refreshAssistant())
  }, [dispatch])
  const status = state.status
  const send = (text: string) => {
    if (text.trim() === '' || state.answering) return
    setDraft('')
    void dispatch(askClaude(text.trim()))
  }
  const onKey = (e: KeyboardEvent<HTMLTextAreaElement>) => {
    if (e.key === 'Enter' && !e.shiftKey && !e.nativeEvent.isComposing) {
      e.preventDefault()
      send(draft)
    }
  }
  const screenName = tOr(`nav.${screen}`, t('nav.dashboard'))
  return (
    <aside className="assistant-panel" aria-label={t('assistant.chat')}>
      <div className="assistant-head">
        <strong>{t('assistant.title')}</strong>
        {offline ? (
          <Badge tone="neutral">{t('assistant.off')}</Badge>
        ) : (
          status !== null && (
            <span className="muted small-text">
              {t('assistant.via', {
                model: modelName(status),
                engine: t(`assistant.engine.${status.engine}`),
              })}
            </span>
          )
        )}
        <span className="spacer" />
        {!offline && state.lines.length > 0 && (
          <button
            type="button"
            className="small"
            disabled={state.answering}
            onClick={() => void dispatch(newChat())}
          >
            {t('assistant.newChat')}
          </button>
        )}
        <button
          type="button"
          className="icon"
          aria-label={t('assistant.close')}
          title={t('assistant.close')}
          onClick={() => dispatch(assistantActions.open(false))}
        >
          <Icon name="close" size={16} />
        </button>
      </div>
      {offline ? (
        <div className="assistant-body">
          <h3>{t('assistant.offlineTitle')}</h3>
          <p className="soft">{t('assistant.offlineHelp')}</p>
          <button
            type="button"
            className="link"
            onClick={() => dispatch(actions.go('about'))}
          >
            {t('assistant.offlineLink')}
          </button>
        </div>
      ) : (
        <>
          <div className="assistant-body" role="log" aria-live="polite">
            {state.lines.length === 0 ? (
              <>
                <p className="soft">{t('assistant.intro')}</p>
                <p className="muted small-text">{t('assistant.try')}</p>
                {(['example1', 'example2', 'example3'] as const).map((k) => (
                  <button
                    key={k}
                    type="button"
                    className="assistant-example"
                    onClick={() => send(t(`assistant.${k}`))}
                  >
                    {t(`assistant.${k}`)}
                  </button>
                ))}
              </>
            ) : (
              <Lines lines={state.lines} />
            )}
            {state.answering && state.thinking && (
              <p className="muted small-text">{t('assistant.thinking')}</p>
            )}
            {requests.length > 0 && (
              <section
                className="assistant-requests"
                aria-label={t('assistant.requests')}
              >
                {requests.map((r) => (
                  <Request key={r.id} r={r} items={items} />
                ))}
              </section>
            )}
            {state.warned && status?.['spend-warning'] != null && (
              <div className="assistant-warning" role="status">
                <strong>
                  {t('assistant.warnTitle', { cost: dollars(status.cost) })}
                </strong>
                <span>
                  {t('assistant.warnHelp', {
                    limit: dollars(status['spend-warning']),
                  })}
                </span>
                <div className="row">
                  <button
                    type="button"
                    disabled={state.answering}
                    onClick={() => void dispatch(newChat())}
                  >
                    {t('assistant.newChat')}
                  </button>
                  <button
                    type="button"
                    onClick={() => dispatch(assistantActions.dismissWarning())}
                  >
                    {t('assistant.dismiss')}
                  </button>
                  <button
                    type="button"
                    className="link"
                    onClick={() => dispatch(actions.go('ai'))}
                  >
                    {t('assistant.changeAmount')}
                  </button>
                </div>
              </div>
            )}
            <div ref={end} />
          </div>
          {state.answering ? (
            <div className="assistant-foot row">
              <span className="soft">{t('assistant.answering')}</span>
              <span className="spacer" />
              <button type="button" onClick={() => void dispatch(stopClaude())}>
                {t('assistant.stop')}
              </button>
            </div>
          ) : (
            <form
              className="assistant-foot"
              onSubmit={(e) => {
                e.preventDefault()
                send(draft)
              }}
            >
              <label htmlFor={inputId} className="muted small-text">
                {t('assistant.askLabel', { screen: screenName })}
              </label>
              <textarea
                id={inputId}
                ref={box}
                rows={3}
                maxLength={20000}
                value={draft}
                onChange={(e) => setDraft(e.target.value)}
                onKeyDown={onKey}
              />
              <div className="row">
                <span className="muted small-text">{t('assistant.keys')}</span>
                <span className="spacer" />
                <button
                  type="submit"
                  className="primary"
                  disabled={draft.trim() === ''}
                >
                  {t('assistant.send')}
                </button>
              </div>
            </form>
          )}
        </>
      )}
    </aside>
  )
}

/** Asks for consent before the first message is sent. */
export function ConsentDialog() {
  const dispatch = useAppDispatch()
  const open = useAppSelector((s) => s.assistant.consent !== null)
  return (
    <Dialog.Root
      open={open}
      onOpenChange={(o) => {
        if (!o) void dispatch(answerConsent(false))
      }}
    >
      <Dialog.Portal>
        <Dialog.Content className="dialog-content consent">
          <Dialog.Title>{t('assistant.consent.title')}</Dialog.Title>
          <Dialog.Description className="soft">
            {t('assistant.consent.intro')}
          </Dialog.Description>
          <ul>
            <li>{t('assistant.consent.message')}</li>
            <li>{t('assistant.consent.build')}</li>
            <li>{t('assistant.consent.data')}</li>
          </ul>
          <p className="soft">{t('assistant.consent.never')}</p>
          <p className="soft">{t('assistant.consent.billing')}</p>
          <div className="row end">
            <Dialog.Close asChild>
              <button type="button">{t('assistant.consent.notNow')}</button>
            </Dialog.Close>
            <button
              type="button"
              className="primary"
              onClick={() => void dispatch(answerConsent(true))}
            >
              {t('assistant.consent.agree')}
            </button>
          </div>
          <p className="muted small-text">{t('assistant.consent.offAgain')}</p>
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  )
}

/** The assistant's settings, on the AI connection page. */
export function AssistantSettings() {
  const dispatch = useAppDispatch()
  const status = useAppSelector((s) => s.assistant.status)
  const [key, setKey] = useState('')
  const [replacing, setReplacing] = useState(false)
  const [amount, setAmount] = useState<string | null>(null)
  useEffect(() => {
    void dispatch(refreshAssistant())
  }, [dispatch])
  if (status === null) return null
  const settings = {
    engine: status.engine,
    model: status.model,
    effort: status.effort,
    'spend-warning': status['spend-warning'] ?? null,
  }
  const save = (patch: Partial<typeof settings>) =>
    void dispatch(saveAssistantSettings({ ...settings, ...patch }))
  const saveKey = async () => {
    const ok = await dispatch(assistantCall((api) => api.assistantSetKey(key)))
    if (ok) {
      setKey('')
      setReplacing(false)
    }
  }
  const warning = status['spend-warning']
  const agreed =
    status['consented-at'] != null
      ? new Date(status['consented-at'] * 1000).toLocaleDateString()
      : null
  return (
    <section
      className="panel stack assistant-settings"
      aria-labelledby="assistant-h"
    >
      <h2 id="assistant-h">{t('assistant.settings.title')}</h2>
      <p className="soft">
        {t('assistant.settings.help')}{' '}
        {agreed !== null && t('assistant.settings.agreedOn', { date: agreed })}
      </p>

      <fieldset className="mode-list">
        <legend>{t('assistant.settings.engine')}</legend>
        {(
          [
            ['api-key', 'apiKey'],
            ['claude-code', 'claudeCode'],
          ] as const
        ).map(([engine, k]) => (
          <div
            key={engine}
            className={`mode-row${status.engine === engine ? ' chosen' : ''}`}
          >
            <input
              type="radio"
              id={`assistant-engine-${engine}`}
              name="assistant-engine"
              checked={status.engine === engine}
              // Claude Code waits for plan step C5.
              disabled={engine === 'claude-code'}
              aria-describedby={`assistant-engine-${engine}-help`}
              onChange={() => save({ engine })}
            />
            <label htmlFor={`assistant-engine-${engine}`}>
              <span>{t(`assistant.settings.${k}`)}</span>
              <span className="sub" id={`assistant-engine-${engine}-help`}>
                {t(`assistant.settings.${k}Help`)}
              </span>
            </label>
          </div>
        ))}
      </fieldset>

      <div className="stack tight">
        <h3>{t('assistant.settings.key')}</h3>
        {status['key-saved'] && !replacing ? (
          <div className="row">
            <Badge tone="ok">{t('assistant.settings.keySaved')}</Badge>
            <span className="mono soft">{status['key-hint']}</span>
            <span className="spacer" />
            <button type="button" onClick={() => setReplacing(true)}>
              {t('assistant.settings.replace')}
            </button>
            <button
              type="button"
              className="danger-text"
              onClick={() =>
                void dispatch(assistantCall((api) => api.assistantClearKey()))
              }
            >
              {t('assistant.settings.remove')}
            </button>
          </div>
        ) : (
          <form
            className="row"
            onSubmit={(e) => {
              e.preventDefault()
              void saveKey()
            }}
          >
            <label className="visually-hidden" htmlFor="assistant-key">
              {t('assistant.settings.keyInput')}
            </label>
            <input
              id="assistant-key"
              type="password"
              autoComplete="off"
              spellCheck={false}
              placeholder="sk-ant-…"
              value={key}
              onChange={(e) => setKey(e.target.value)}
            />
            <button
              type="submit"
              className="primary"
              disabled={key.trim() === ''}
            >
              {t('assistant.settings.saveKey')}
            </button>
          </form>
        )}
        <p className="muted small-text">
          {t('assistant.settings.keyHelp')}
          {status['key-until-restart'] && (
            <> {t('assistant.settings.keyLinux')}</>
          )}
        </p>
      </div>

      <div className="assistant-model">
        <h3>{t('assistant.settings.model')}</h3>
        <label>
          <span className="soft">{t('assistant.settings.model')}</span>
          <select
            value={status.model}
            onChange={(e) => save({ model: e.target.value })}
          >
            {status.models.map((m) => (
              <option key={m.id} value={m.id}>
                {tOr(`assistant.settings.model.${m.id}`, m.name)}
              </option>
            ))}
          </select>
        </label>
        <label>
          <span className="soft">{t('assistant.settings.thinking')}</span>
          <select
            value={status.effort}
            onChange={(e) =>
              save({ effort: e.target.value as AssistantStatus['effort'] })
            }
          >
            {(['quick', 'balanced', 'thorough'] as const).map((e) => (
              <option key={e} value={e}>
                {t(`assistant.settings.effort.${e}`)}
              </option>
            ))}
          </select>
        </label>
        <p className="muted small-text">
          {t('assistant.settings.prices')}{' '}
          {status.chatting && t('assistant.settings.nextChat')}
        </p>
      </div>

      <div className="stack tight">
        <h3>{t('assistant.settings.spend')}</h3>
        <div className="row">
          <input
            type="checkbox"
            id="assistant-warn"
            checked={warning != null}
            onChange={(e) =>
              save({ 'spend-warning': e.target.checked ? 2 : null })
            }
          />
          <label htmlFor="assistant-warn">{t('assistant.settings.warn')}</label>
          <span className="row tight">
            $
            <input
              type="number"
              className="mono assistant-amount"
              aria-label={t('assistant.settings.amount')}
              min={0.5}
              step={0.5}
              disabled={warning == null}
              value={amount ?? (warning ?? 2).toFixed(2)}
              onChange={(e) => setAmount(e.target.value)}
              onBlur={() => {
                const n = Number(amount)
                if (amount !== null && Number.isFinite(n) && n >= 0.01) {
                  save({ 'spend-warning': n })
                }
                setAmount(null)
              }}
            />
          </span>
        </div>
        <p className="muted small-text">{t('assistant.settings.spendHelp')}</p>
      </div>

      <div className="row">
        <span className="spacer" />
        {status.consented ? (
          <button type="button" onClick={() => void dispatch(turnClaudeOff())}>
            {t('assistant.settings.turnOff')}
          </button>
        ) : (
          <button
            type="button"
            // The consent dialog says what is sent before the user agrees.
            onClick={() => dispatch(assistantActions.consent(''))}
          >
            {t('assistant.settings.turnOn')}
          </button>
        )}
      </div>
    </section>
  )
}
