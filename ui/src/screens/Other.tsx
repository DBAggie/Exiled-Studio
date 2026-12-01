// Warnings, AI connection (screen 6, docs/ui AiApproval), and About.
import { useState } from 'react'

import type {
  ChangeRequest,
  DataFeedStatus,
  DiagnosticFile,
  FieldDelta,
  ItemSummary,
  LineOp,
  SkillGroupView,
  TreeLayout,
} from '../api/types'
import {
  Badge,
  ErrorCode,
  Hint,
  Icon,
  ScreenHeading,
  type Tone,
} from '../components'
import {
  errorText,
  fieldLabel,
  formatNumber,
  t,
  tDynamic,
  type MessageKey,
} from '../i18n'
import { ReviewList } from '../ReviewLines'
import { actions, attempt, query, run, setPermissions } from '../store'
import {
  dataName,
  itemName,
  splitWarnings,
  useAppDispatch,
  useAppSelector,
  withUnit,
  warningRows,
} from '../util'
import { useTreeLayout } from './treeLayout'
import { UpdateSettings } from './Updates'
import { AssistantSettings } from './Assistant'

export function Warnings() {
  const build = useAppSelector((s) => s.session.snapshot?.build)
  if (build == null) return null
  const { used, unused } = splitWarnings(build)
  return (
    <>
      <div className="page-head">
        <ScreenHeading>{t('warnings.title')}</ScreenHeading>
        <Hint>{t('warnings.help')}</Hint>
        {used.length > 0 && (
          <span className="muted">
            {warningRows(used).length === 1
              ? t('warnings.usedCount1')
              : t('warnings.usedCount', { n: warningRows(used).length })}
          </span>
        )}
      </div>
      {build.warnings.length === 0 ? (
        <p>{t('warnings.none')}</p>
      ) : (
        <>
          {used.length === 0 ? (
            <p>{t('warnings.usedNone')}</p>
          ) : (
            <section
              className="panel table-panel"
              aria-label={t('warnings.used')}
            >
              <ReviewList warnings={used} />
            </section>
          )}
          {/* They change no number: folded to one row until asked for. */}
          {unused.length > 0 && (
            <details className="panel review-fold">
              <summary>
                <span>
                  {warningRows(unused).length === 1
                    ? t('warnings.unusedSummary1')
                    : t('warnings.unusedSummary', {
                        n: warningRows(unused).length,
                      })}
                </span>
                <span className="sub">{t('warnings.unusedHelp')}</span>
              </summary>
              <section aria-label={t('warnings.unused')}>
                <ReviewList warnings={unused} />
              </section>
            </details>
          )}
        </>
      )}
    </>
  )
}

/** A request's edit as what it removes and what it adds, in words: the
 * lines the AI saw (`expect`) and the text it asks for. */
function changeBlocks(r: ChangeRequest): { remove: string[]; add: string[] } {
  const edit = r.edit
  const remove: string[] = []
  const add: string[] = []
  if (edit == null) return { remove, add }
  const seen = (line: number) =>
    edit.expect.find((e) => e.line === line)?.text ??
    t('ai.lineN', { n: line + 1 })
  for (const op of edit.ops as LineOp[]) {
    if ('replace' in op) {
      remove.push(seen(op.replace.line))
      add.push(op.replace.text)
    } else if ('remove' in op) {
      remove.push(seen(op.remove.line))
    } else if ('add' in op) {
      add.push(op.add.text)
    } else if ('set-range' in op) {
      remove.push(seen(op['set-range'].line))
      add.push(
        t('ai.setRange', {
          line: seen(op['set-range'].line),
          roll: formatNumber(op['set-range'].value * 100),
        }),
      )
    }
  }
  return { remove, add }
}

/** A tree request's change as the nodes it removes and adds, by name:
 * the path an allocation takes, the nodes a removal drops, a mastery's
 * effect. */
function treeBlocks(
  r: ChangeRequest,
  layout: TreeLayout | null,
): { remove: string[]; add: string[] } {
  const name = (id: number) =>
    layout?.nodes.find((n) => n.id === id)?.name ?? t('ai.nodeN', { n: id })
  const preview = r['tree-preview']
  const change = r.tree
  if (change == null) return { remove: [], add: [] }
  if ('allocate-node' in change) {
    const path = preview?.path ?? [change['allocate-node'].node]
    return { remove: [], add: path.map(name) }
  }
  if ('deallocate-node' in change) {
    const node = change['deallocate-node'].node
    const removed = preview?.removed ?? []
    return {
      remove: [node, ...removed.filter((n) => n !== node)].map(name),
      add: [],
    }
  }
  const { node, effect } = change['set-mastery-effect']
  const group = layout?.nodes.find((n) => n.id === node)?.['mastery-group']
  const lines =
    layout?.masteries
      .find((g) => g.id === group)
      ?.effects.find((e) => e.effect === effect)?.lines ?? []
  return {
    remove: [],
    add: [
      t('ai.masteryEffect', {
        node: name(node),
        effect: lines.length > 0 ? lines.join(' · ') : `#${effect}`,
      }),
    ],
  }
}

/** A skill or configuration request's change in words: the gems, groups,
 * and options it removes, and what it sets or adds. */
function buildBlocks(
  r: ChangeRequest,
  groups: SkillGroupView[],
): { remove: string[]; add: string[] } {
  const change = r.change
  if (change == null) return { remove: [], add: [] }
  const groupName = (g: number) => {
    const group = groups[g]
    const label = group?.label
    if (label != null && label !== '') return label
    const first = group?.gems[0]?.name
    return first != null && first !== ''
      ? `${t('ai.groupN', { n: g + 1 })} (${first})`
      : t('ai.groupN', { n: g + 1 })
  }
  const gemName = (g: number, i: number) =>
    groups[g]?.gems[i]?.name ?? t('ai.gemN', { n: i + 1 })
  const said = (what: string, hows: (string | null)[]) => {
    const how = hows.filter((h): h is string => h != null)
    return how.length === 0
      ? what
      : t('ai.changeTo', { what, how: how.join(', ') })
  }
  const onOff = (v: boolean | null | undefined) =>
    v == null ? null : v ? t('ai.turnOn') : t('ai.turnOff')
  if ('edit-gem' in change) {
    const c = change['edit-gem']
    return {
      remove: [],
      add: [
        said(gemName(c.group, c.gem), [
          c.level == null ? null : t('ai.gemLevel', { n: c.level }),
          c.quality == null ? null : t('ai.gemQuality', { n: c.quality }),
          onOff(c.enabled),
        ]),
      ],
    }
  }
  if ('edit-socket-group' in change) {
    const c = change['edit-socket-group']
    const slot =
      c.slot == null
        ? null
        : c.slot === ''
          ? t('ai.noSlot')
          : t('ai.socketIn', { slot: c.slot })
    return {
      remove: [],
      add: [
        said(groupName(c.group), [
          onOff(c.enabled),
          c.main === true ? t('ai.makeMain') : null,
          c['main-gem'] == null
            ? null
            : t('ai.mainGemIs', { gem: gemName(c.group, c['main-gem']) }),
          slot,
          c.label == null ? null : t('ai.namedAs', { label: c.label }),
        ]),
      ],
    }
  }
  if ('add-gem' in change) {
    const c = change['add-gem']
    return { remove: [], add: [`${c.gem} → ${groupName(c.group)}`] }
  }
  if ('remove-gem' in change) {
    const c = change['remove-gem']
    return { remove: [gemName(c.group, c.gem)], add: [] }
  }
  if ('add-socket-group' in change) {
    const c = change['add-socket-group']
    return {
      remove: [],
      add: [
        said(t('ai.newGroup'), [
          c.slot == null || c.slot === ''
            ? null
            : t('ai.socketIn', { slot: c.slot }),
          c.label == null || c.label === ''
            ? null
            : t('ai.namedAs', { label: c.label }),
        ]),
      ],
    }
  }
  if ('remove-socket-group' in change) {
    return { remove: [groupName(change['remove-socket-group'].group)], add: [] }
  }
  if ('set-config-input' in change) {
    const { name, value } = change['set-config-input']
    const shown =
      'boolean' in value
        ? onOff(value.boolean)
        : 'number' in value
          ? formatNumber(value.number)
          : value.text
    return {
      remove: [],
      add: [t('ai.configValue', { name, value: shown ?? '' })],
    }
  }
  return { remove: [change['remove-config-input'].name], add: [] }
}

function effectChip(f: FieldDelta): { tone: Tone; text: string } {
  const show = (v: number | null | undefined) =>
    v == null ? '—' : withUnit(f.field, v)
  const tone: Tone =
    f.before != null && f.after != null
      ? f.after > f.before
        ? 'ok'
        : 'warn'
      : 'neutral'
  return {
    tone,
    text: `${fieldLabel(f.field)} ${show(f.before)} → ${show(f.after)}`,
  }
}

/** A stable empty list, so the selector's answer does not change. */
const NO_GROUPS: SkillGroupView[] = []

const STATUS_TONE: Record<ChangeRequest['status'], Tone> = {
  pending: 'info',
  applied: 'ok',
  declined: 'neutral',
  failed: 'danger',
}

export function Request({
  r,
  items,
}: {
  r: ChangeRequest
  items: ItemSummary[]
}) {
  const dispatch = useAppDispatch()
  const layout = useTreeLayout()
  const groups = useAppSelector(
    (s) => s.session.snapshot?.build?.['skill-groups'] ?? NO_GROUPS,
  )
  const item = items.find((i) => i.id === r.edit?.item)
  const change = r.change
  const name =
    r.tree != null
      ? t('ai.passiveTree')
      : change != null
        ? 'set-config-input' in change || 'remove-config-input' in change
          ? t('ai.configuration')
          : t('ai.skills')
        : item === undefined
          ? `#${r.edit?.item ?? 0}`
          : itemName(item)
  const { remove, add } =
    r.tree != null
      ? treeBlocks(r, typeof layout === 'object' ? layout : null)
      : change != null
        ? buildBlocks(r, groups)
        : changeBlocks(r)
  const preview = r.preview ?? r['tree-preview'] ?? r['change-preview']
  const effects = (preview?.fields ?? []).filter((f) => f.before !== f.after)
  const headingId = `request-${r.id}`
  return (
    <article
      className={`panel request${r.status === 'pending' ? ' pending' : ''}`}
      aria-labelledby={headingId}
    >
      <section>
        <div className="row">
          <Badge tone="info">{t('ai.request')}</Badge>
          <Badge tone={STATUS_TONE[r.status]}>
            {t(`ai.status.${r.status}` as MessageKey)}
          </Badge>
        </div>
        <h3 id={headingId}>
          {t('ai.wants', { client: r.client, item: name })}
        </h3>
        {r.note != null && r.note !== '' && <p className="note">“{r.note}”</p>}
      </section>
      <section className="stack">
        <div className="blocks">
          {remove.length > 0 && (
            <div className="block remove">
              <p className="title">{t('ai.removeFrom', { item: name })}</p>
              <ul>
                {remove.map((l, i) => (
                  <li key={i}>{l}</li>
                ))}
              </ul>
            </div>
          )}
          {add.length > 0 && (
            <div className="block add">
              <p className="title">{t('ai.addTo', { item: name })}</p>
              <ul>
                {add.map((l, i) => (
                  <li key={i}>{l}</li>
                ))}
              </ul>
            </div>
          )}
        </div>
        {preview != null && (
          <div className="stack tight">
            <p className="muted small-text">{t('ai.calculatedBy')}</p>
            <ul className="chips" aria-label={t('ai.effect')}>
              {effects.length === 0 ? (
                <li>
                  <Badge tone="neutral">{t('ai.noEffect')}</Badge>
                </li>
              ) : (
                effects.map((f) => {
                  const chip = effectChip(f)
                  return (
                    <li key={f.field}>
                      <Badge tone={chip.tone}>{chip.text}</Badge>
                    </li>
                  )
                })
              )}
            </ul>
          </div>
        )}
        {r.error != null && (
          <>
            <p className="error">{errorText(r.error.code)}</p>
            <ErrorCode code={r.error.code} />
          </>
        )}
      </section>
      {r.status === 'pending' && (
        <section className="stack">
          <div className="row">
            <button
              type="button"
              className="primary"
              aria-label={t('ai.approveRequest', { id: r.id })}
              onClick={() => void dispatch(run({ approve: { id: r.id } }))}
            >
              {t('ai.approve')}
            </button>
            <button
              type="button"
              aria-label={t('ai.declineRequest', { id: r.id })}
              onClick={() => void dispatch(run({ decline: { id: r.id } }))}
            >
              {t('ai.decline')}
            </button>
          </div>
          <p className="muted small-text">{t('ai.undoable')}</p>
        </section>
      )}
    </article>
  )
}

export function AiConnection() {
  const dispatch = useAppDispatch()
  const mcp = useAppSelector((s) => s.lists.mcp)
  const items = useAppSelector((s) => s.session.snapshot?.build?.items ?? [])
  const [showToken, setShowToken] = useState(false)
  const [copied, setCopied] = useState(false)
  const [rotated, setRotated] = useState(false)
  if (mcp === null) return null
  const p = mcp.permissions
  // `--scope user`: Claude Code keys a project's servers by its folder's
  // spelling (D:/ and d:/ differ), so a server added for one may not show
  // for the other; a user server shows everywhere.
  const command = (token: string) =>
    mcp.url == null
      ? ''
      : `claude mcp add --scope user --transport http exiled-studio ${mcp.url} --header "Authorization: Bearer ${token}"`
  return (
    <>
      <div className="page-head">
        <ScreenHeading>{t('ai.title')}</ScreenHeading>
        <Hint>{t('ai.help')}</Hint>
      </div>
      {/* The in-app assistant's settings (ADR-017 Amendment 2). */}
      <AssistantSettings />
      <div className="ai-grid">
        <section className="panel client" aria-labelledby="ai-server">
          <div className="panel-head">
            <h2 id="ai-server">{t('ai.server')}</h2>
            {/* States as quiet text, the server's with a dot (RV-06). */}
            <span className="ai-state">
              <span
                className={`ai-dot${mcp.running ? ' on' : ''}`}
                aria-hidden="true"
              />
              {mcp.running ? t('ai.on') : t('ai.off')}
            </span>
          </div>
          <p className="muted small-text">
            {mcp.running
              ? t('ai.running', { url: mcp.url ?? '' })
              : t('ai.stopped')}
          </p>

          <fieldset className="perms">
            <legend className="visually-hidden">{t('ai.permissions')}</legend>
            <div className="perm">
              <span className="text">
                <span>{t('ai.read')}</span>
                <span className="sub">{t('ai.readHelp')}</span>
              </span>
              <span className="ai-state">{t('ai.allowed')}</span>
            </div>
            <div className="perm">
              <span className="check">
                <input
                  type="checkbox"
                  id="ai-requests"
                  aria-describedby="ai-requests-help"
                  checked={p.requests}
                  onChange={(e) =>
                    void dispatch(
                      setPermissions({
                        requests: e.target.checked,
                        'standing-grant':
                          e.target.checked && p['standing-grant'],
                      }),
                    )
                  }
                />
                <span className="text">
                  <label htmlFor="ai-requests">{t('ai.requests')}</label>
                  <span className="sub" id="ai-requests-help">
                    {t('ai.requestsHelp')}
                  </span>
                </span>
              </span>
              <span className="ai-state">
                {p.requests ? t('ai.allowed') : t('ai.notAllowed')}
              </span>
            </div>
            <div className="perm">
              <span className="check">
                <input
                  type="checkbox"
                  id="ai-grant"
                  aria-describedby="ai-grant-help"
                  checked={p['standing-grant']}
                  disabled={!p.requests}
                  onChange={(e) =>
                    void dispatch(
                      setPermissions({
                        requests: p.requests,
                        'standing-grant': e.target.checked,
                      }),
                    )
                  }
                />
                <span className="text">
                  <label htmlFor="ai-grant">{t('ai.grant')}</label>
                  <span className="sub" id="ai-grant-help">
                    {t('ai.grantHelp')}
                  </span>
                </span>
              </span>
              <span
                className={`ai-state${p['standing-grant'] ? ' tone-warn' : ''}`}
              >
                {p['standing-grant'] ? t('ai.withoutAsking') : t('ai.askEach')}
              </span>
            </div>
          </fieldset>

          {mcp.running ? (
            <div className="stack tight top-gap">
              <h3>{t('ai.connect')}</h3>
              <p className="muted small-text">
                {t('ai.connectHelp')}{' '}
                {mcp['token-kept'] ? t('ai.tokenKept') : t('ai.tokenSession')}
              </p>
              <code className="command">
                {command(showToken ? (mcp.token ?? '') : '<token>')}
              </code>
              <div className="row">
                <button
                  type="button"
                  className="primary"
                  onClick={() => {
                    void navigator.clipboard
                      ?.writeText(command(mcp.token ?? ''))
                      .then(() => setCopied(true))
                  }}
                >
                  <Icon name="copy" />
                  {copied ? t('ai.copied') : t('ai.copyCommand')}
                </button>
                <button
                  type="button"
                  aria-pressed={showToken}
                  onClick={() => setShowToken(!showToken)}
                >
                  {showToken ? t('ai.hideToken') : t('ai.showToken')}
                </button>
                <button
                  type="button"
                  onClick={() =>
                    void dispatch(attempt((api) => api.mcpRotate())).then(
                      (s) => {
                        if (!s) return
                        dispatch(actions.mcp(s))
                        setCopied(false)
                        setRotated(true)
                      },
                    )
                  }
                >
                  {t('ai.rotate')}
                </button>
              </div>
              {rotated && (
                <p className="small-text" role="status">
                  {t('ai.rotated')}
                </p>
              )}
              <div>
                <button
                  type="button"
                  onClick={() =>
                    void dispatch(attempt((api) => api.mcpStop())).then(
                      (s) => s && dispatch(actions.mcp(s)),
                    )
                  }
                >
                  {t('ai.stop')}
                </button>
              </div>
            </div>
          ) : (
            <div className="top-gap">
              <button
                type="button"
                className="primary"
                onClick={() =>
                  void dispatch(attempt((api) => api.mcpStart())).then(
                    (s) => s && dispatch(actions.mcp(s)),
                  )
                }
              >
                {t('ai.start')}
              </button>
            </div>
          )}
        </section>

        <section className="requests" aria-labelledby="ai-requests-h">
          <h2 id="ai-requests-h" className="visually-hidden">
            {t('ai.requestsTitle')}
          </h2>
          {mcp.requests.length === 0 ? (
            <p className="panel muted">{t('ai.requestsNone')}</p>
          ) : (
            [...mcp.requests]
              .reverse()
              .map((r) => <Request key={r.id} r={r} items={items} />)
          )}
        </section>
      </div>
    </>
  )
}

/** The fonts' license texts, bundled with the UI (public/licenses). */
const LICENSES = [
  { name: 'Inter', file: 'inter-OFL-1.1.txt' },
  { name: 'Space Grotesk', file: 'space-grotesk-OFL-1.1.txt' },
  { name: 'JetBrains Mono', file: 'jetbrains-mono-OFL-1.1.txt' },
]

/** A license text, read from the app's own files when opened. */
function LicenseText({ name, file }: { name: string; file: string }) {
  const [text, setText] = useState<string | null>(null)
  return (
    <details
      className="license"
      onToggle={(e) => {
        if (!e.currentTarget.open || text !== null) return
        fetch(`licenses/${file}`)
          .then((r) => (r.ok ? r.text() : Promise.reject(new Error(file))))
          .then(setText, () => setText(t('about.licenseMissing', { file })))
      }}
    >
      <summary>{t('about.licenseOf', { name })}</summary>
      <pre>{text ?? t('about.loading')}</pre>
    </details>
  )
}

/** The installed game data, with the one in use marked and the others
 * offered (B-1); a folder for development, labelled unsigned. */
/** The diagnostic package (Phase 5, P-f): previewed file by file, then
 * saved where the user picks; nothing is sent anywhere. */
function Diagnostics() {
  const dispatch = useAppDispatch()
  const [files, setFiles] = useState<DiagnosticFile[] | null>(null)
  const [saved, setSaved] = useState(false)
  const preview = () => {
    setSaved(false)
    void dispatch(query((api) => api.diagnostics())).then((f) => {
      setFiles(f ?? [])
    })
  }
  const save = () => {
    void dispatch(attempt((api) => api.exportDiagnostics())).then((o) => {
      if (o !== null && o !== 'nothing') setSaved(true)
    })
  }
  return (
    <section className="panel stack" aria-labelledby="diag-h">
      <h2 id="diag-h">{t('diag.title')}</h2>
      <p>{t('diag.intro')}</p>
      <div className="row">
        <button type="button" onClick={preview}>
          {t('diag.preview')}
        </button>
        {files !== null && (
          <button type="button" className="primary" onClick={save}>
            {t('diag.save')}
          </button>
        )}
      </div>
      {saved && (
        <p role="status" className="muted">
          {t('diag.saved')}
        </p>
      )}
      {files !== null && (
        <ul className="diag-files" aria-label={t('diag.files')}>
          {files.map((f) => (
            <li key={f.name}>
              <DiagnosticFileView file={f} />
            </li>
          ))}
        </ul>
      )}
    </section>
  )
}

/** One file of the package; its text is rendered only while open, so a
 * package of several megabytes stays light. */
function DiagnosticFileView({ file }: { file: DiagnosticFile }) {
  const [open, setOpen] = useState(false)
  return (
    <details
      onToggle={(e) => {
        setOpen(e.currentTarget.open)
      }}
    >
      <summary>
        <span className="mono">{file.name}</span>{' '}
        <span className="muted small-text">
          {t('diag.size', { n: file.bytes })}
        </span>
      </summary>
      {open && <pre className="diag-text">{file.text}</pre>}
    </details>
  )
}

function GameData() {
  const dispatch = useAppDispatch()
  const data = useAppSelector((s) => s.session.snapshot?.data)
  const [status, setStatus] = useState<string | null>(null)
  const installed = data?.installed ?? []
  const quarantined = data?.quarantined ?? []
  const offline = useAppSelector(
    (s) => s.lists.updates?.mode === 'strict-offline',
  )
  const [feed, setFeed] = useState<DataFeedStatus | null>(null)
  const checkFeed = () => {
    setStatus(null)
    void dispatch(attempt((api) => api.checkDataFeed())).then((f) => {
      if (f !== null) setFeed(f)
    })
  }
  const download = (id: string) => {
    setStatus(null)
    void dispatch(attempt((api) => api.downloadData(id))).then((o) => {
      if (o === null) return
      setStatus(t('data.installed'))
      setFeed((f) =>
        f === null
          ? f
          : {
              ...f,
              offers: f.offers.map((x) =>
                x.id === id ? { ...x, installed: true } : x,
              ),
            },
      )
    })
  }
  const install = () => {
    setStatus(null)
    void dispatch(attempt((api) => api.installBundle())).then((o) => {
      if (o !== null && o !== 'nothing') setStatus(t('data.installed'))
    })
  }
  const verify = (id: string) => {
    setStatus(null)
    void dispatch(run({ 'verify-bundle': { id } })).then((o) => {
      if (o !== null) setStatus(t('data.verified', { id }))
    })
  }
  return (
    <section className="panel stack" aria-labelledby="about-data">
      <h2 id="about-data">{t('data.heading')}</h2>
      {installed.length === 0 ? (
        <p className="muted">{t('data.noneInstalled')}</p>
      ) : (
        <ul className="data-list">
          {installed.map((b) => (
            <li key={b.id}>
              <span>
                {t('data.entry', {
                  name: dataName(b['data-version'], b['tree-version']),
                  build: b['data-version']['steam-build'] ?? '?',
                  schema: b['data-version']['schema-version'],
                })}
              </span>
              {b['signed-by'] != null ? (
                <Badge tone="ok">{t('data.signed')}</Badge>
              ) : b.accepted === true ? (
                <Badge tone="warn">{t('data.accepted')}</Badge>
              ) : null}
              {b.id === data?.active ? (
                <Badge tone="ok">{t('data.inUse')}</Badge>
              ) : (
                <button
                  type="button"
                  onClick={() =>
                    void dispatch(run({ 'use-bundle': { id: b.id } }))
                  }
                >
                  {t('data.use')}
                </button>
              )}
              <button
                type="button"
                aria-label={t('data.verifyLabel', { id: b.id })}
                onClick={() => {
                  verify(b.id)
                }}
              >
                {t('data.verify')}
              </button>
            </li>
          ))}
        </ul>
      )}
      {quarantined.length > 0 && (
        <div
          className="panel stack"
          role="region"
          aria-labelledby="quarantine-h"
        >
          <h3 id="quarantine-h">{t('data.quarantine.heading')}</h3>
          <p className="muted">{t('data.quarantine.help')}</p>
          <ul className="data-list">
            {quarantined.map((q) => (
              <li key={q.id} className="stack">
                <span>
                  {t('data.entry', {
                    name: dataName(q['data-version'], null),
                    build: q['data-version']['steam-build'] ?? '?',
                    schema: q['data-version']['schema-version'],
                  })}
                </span>
                <span>
                  {tDynamic(`data.quarantine.${q.reason}`, 'error.generic', {
                    key: q['key-id'] ?? '?',
                  })}
                </span>
                <span className="muted small-text">
                  {t('data.quarantine.size', {
                    files: q.files,
                    bytes: q.bytes,
                  })}
                </span>
                {q.acceptable && (
                  <>
                    <span className="mono selectable">
                      {t('data.quarantine.hash', {
                        hash: q['manifest-sha256'],
                      })}
                    </span>
                    <button
                      type="button"
                      aria-label={t('data.acceptLabel', { id: q.id })}
                      onClick={() =>
                        void dispatch(
                          run({
                            'accept-bundle': {
                              id: q.id,
                              'manifest-sha256': q['manifest-sha256'],
                            },
                          }),
                        )
                      }
                    >
                      {t('data.accept')}
                    </button>
                  </>
                )}
              </li>
            ))}
          </ul>
        </div>
      )}
      {data?.['data-version'] != null && data.active == null && (
        <p className="muted">{t('data.unsignedInUse')}</p>
      )}
      {status !== null && (
        <p role="status" className="muted">
          {status}
        </p>
      )}
      {feed !== null &&
        (feed.offers.length === 0 ? (
          <p className="muted">{t('data.feed.none')}</p>
        ) : (
          <ul className="data-list" aria-label={t('data.feed.list')}>
            {feed.offers.map((o) => (
              <li key={o.id}>
                <span>
                  {t('data.feed.offer', { id: o.id, bytes: o.bytes })}
                </span>
                {o.installed ? (
                  <Badge tone="ok">{t('data.feed.installed')}</Badge>
                ) : (
                  <button
                    type="button"
                    aria-label={t('data.feed.downloadLabel', { id: o.id })}
                    onClick={() => {
                      download(o.id)
                    }}
                  >
                    {t('data.feed.download')}
                  </button>
                )}
              </li>
            ))}
          </ul>
        ))}
      {offline && <p className="muted">{t('data.feed.offline')}</p>}
      <div className="row">
        {!offline && (
          <button type="button" onClick={checkFeed}>
            {t('data.feed.check')}
          </button>
        )}
        <button type="button" onClick={install}>
          {t('data.install')}
        </button>
        <button
          type="button"
          className="link quiet"
          onClick={() => void dispatch(attempt((api) => api.chooseBundle()))}
        >
          {t('data.chooseFolder')}
        </button>
      </div>
    </section>
  )
}

export function About() {
  const version = useAppSelector(
    (s) => s.session.snapshot?.data['data-version'],
  )
  const tree = useAppSelector((s) => s.session.snapshot?.data['tree-version'])
  return (
    <section className="about">
      <div className="page-head">
        <ScreenHeading>{t('about.title')}</ScreenHeading>
        <span className="mono muted small-text">
          {t('about.versionLine', { version: __APP_VERSION__ })}
          {' · '}
          {version == null
            ? t('about.dataNone')
            : `${dataName(version, tree)} · ${t('data.steamBuild', { build: version['steam-build'] ?? '?' })}`}
        </span>
      </div>
      {/* Two columns: what the application fetches at the left, help and
          the legal texts at the right; one column in a narrow window. */}
      <div className="about-columns">
        <div className="stack">
          <UpdateSettings />
          <GameData />
        </div>
        <div className="stack">
          <Diagnostics />
          <section className="panel stack" aria-labelledby="about-legal">
            <h2 id="about-legal">{t('about.legal')}</h2>
            <p>{t('app.notice')}</p>
            <p>{t('about.license')}</p>
            <p className="muted">{t('about.privacy')}</p>
            <p className="muted">{t('about.fonts')}</p>
            {LICENSES.map((l) => (
              <LicenseText key={l.file} name={l.name} file={l.file} />
            ))}
          </section>
        </div>
      </div>
    </section>
  )
}
