import { useEffect, useRef, useState, type ReactNode } from 'react'
import { createRoot } from 'react-dom/client'
import {
  AppWindow,
  ArrowDown,
  ArrowUp,
  ArrowUpRight,
  Bookmark,
  Boxes,
  Check,
  ChevronDown,
  ChevronRight,
  CircleCheck,
  Columns2,
  Copy,
  Download,
  FileText,
  FlaskConical,
  Folder,
  GitBranch,
  Grid2X2,
  Layers,
  MessageSquare,
  PanelLeft,
  PanelRight,
  Plus,
  Quote,
  RotateCcw,
  Search,
  ShieldCheck,
  Square,
  Workflow,
  X,
} from 'lucide-react'
import {
  apps,
  models,
  play,
  prepare,
  request,
  runtime,
  sources,
  type App,
  type Mode,
  type Model,
  type Status,
} from './engine'
import { Diagram, Mark, ModelMark } from './art'
import { Review } from './Review'
import './style.css'

const labels = ['Workspace isolation', 'Shared spending limits', 'Release safeguards']
const roles = ['Architect', 'Reviewer', 'Integrator']
const byId = (id: string) => models.find((m) => m.id === id)!
type Lane = { text: string; status: Status }
type Citation = { model: string; quote: string }
type Decision = { title: string; note: string; citations: Citation[]; prompt: string; files: string[] }
type Modal = 'apps' | 'decisions' | 'about' | 'models' | 'search'
type Panel = 'sources' | 'draft'
function IconButton({
  name,
  onClick,
  children,
}: {
  name: string
  onClick: () => void
  children: ReactNode
}) {
  return (
    <button className="icon" title={name} aria-label={name} onClick={onClick}>
      {children}
    </button>
  )
}
function DownloadDecision({ item }: { item: Decision }) {
  const body = [
    '# ' + item.title,
    item.prompt,
    item.note,
    '## Excerpts',
    ...item.citations.map((c) => '> ' + c.quote + '\n\n— ' + c.model),
    '## Context',
    ...item.files,
    'Formation · Synthetic demonstration',
  ].join('\n\n')
  return (
    <a
      className="quiet"
      download="formation-decision.md"
      href={'data:text/markdown;charset=utf-8,' + encodeURIComponent(body)}
    >
      <Download />
      Export Markdown
    </a>
  )
}

function Workspace() {
  const [index, setIndex] = useState(0)
  const app = apps[index]
  const [direct, setDirect] = useState(false)
  const [packet, setPacket] = useState('')
  const [mode, setMode] = useState<Mode>('Compare')
  const [chosen, setChosen] = useState(['claude', 'gpt', 'qwen'])
  const [modal, setModal] = useState<Modal>()
  const [panel, setPanel] = useState<Panel>()
  const [modelIndex, setModelIndex] = useState(0)
  const [expanded, setExpanded] = useState(false)
  const [collapsed, setCollapsed] = useState(window.innerWidth <= 940)
  const [query, setQuery] = useState('')
  const [input, setInput] = useState('')
  const [question, setQuestion] = useState(app.question)
  const [fileIds, setFileIds] = useState(app.sources)
  const [citations, setCitations] = useState<Citation[]>([])
  const [note, setNote] = useState('')
  const [decisions, setDecisions] = useState<Decision[]>([])
  const [lanes, setLanes] = useState<Lane[]>([])
  const [toast, setToast] = useState('')
  const [error, setError] = useState('')
  const [step, setStep] = useState(3)
  const [runningTeam, setRunningTeam] = useState(false)
  const teamTimer = useRef<number>(0)
  const composer = useRef<HTMLTextAreaElement>(null)
  const controllers = useRef<AbortController[]>([])
  const timer = useRef<number>(0)
  const dialog = useRef<HTMLDialogElement>(null)
  const count = mode === 'Single' ? 1 : mode === 'Compare' ? 2 : 3
  const active = chosen.slice(0, count).map(byId)
  const busy = lanes.some((l) => l.status === 'streaming') || runningTeam
  const visibleSources = sources.filter((s) => fileIds.includes(s.id))
  const title = question === app.question ? labels[index] : question || 'New thread'
  const decision = { title, note, citations, prompt: question, files: visibleSources.map((s) => s.name) }
  function notify(message: string) {
    setToast(message)
    window.clearTimeout(timer.current)
    timer.current = window.setTimeout(() => setToast(''), 2400)
  }
  function stopAll() {
    controllers.current.forEach((c) => c.abort())
    setLanes((old) => old.map((l) => (l?.status === 'streaming' ? { ...l, status: 'cancelled' } : l)))
    window.clearInterval(teamTimer.current)
    setRunningTeam(false)
  }
  function resetResults(clearDraft = false) {
    stopAll()
    setLanes([])
    setError('')
    setStep(3)
    if (clearDraft) {
      setCitations([])
      setNote('')
    }
  }
  function openApp(i: number, blank = false, plain = blank) {
    if (window.innerWidth <= 940) setCollapsed(true)
    setDirect(plain)
    resetResults(true)
    setIndex(i)
    setQuestion(blank ? '' : apps[i].question)
    setInput('')
    setFileIds(blank ? [] : apps[i].sources)
    setModal(undefined)
    setPanel(undefined)
    setExpanded(false)
    setQuery('')
    if (blank) {
      setMode('Single')
      composer.current?.focus()
    }
  }
  function editMode(next: Mode) {
    if (mode === next) return
    resetResults()
    setMode(next)
    setPanel(undefined)
  }
  function pick(i: number) {
    setModelIndex(i)
    setModal('models')
  }
  function changeModel(model: Model) {
    const next = [...chosen],
      was = chosen.indexOf(model.id)
    if (was >= 0) next[was] = chosen[modelIndex]
    next[modelIndex] = model.id
    resetResults()
    setChosen(next)
    setModal(undefined)
  }
  function cite(i: number, quote: string) {
    const c = { model: active[i].name, quote }
    if (!citations.some((other) => other.model === c.model && other.quote === quote))
      setCitations([...citations, c])
    setPanel('draft')
  }
  function updateLane(i: number, lane: Lane) {
    setLanes((old) => {
      const next = [...old]
      next[i] = lane
      return next
    })
  }
  async function send(retry?: number) {
    const prompt = (retry === undefined ? input.trim() : '') || question
    if (!prompt || (busy && retry === undefined)) return
    if (retry === undefined) {
      resetResults(question !== prompt)
      setInput('')
      setQuestion(prompt)
    }
    if (mode === 'Formation') {
      setStep(0)
      setRunningTeam(true)
      let n = 0
      teamTimer.current = window.setInterval(() => {
        setStep(++n)
        if (n === 3) {
          window.clearInterval(teamTimer.current)
          setRunningTeam(false)
        }
      }, 1200)
      return
    }
    const ids = retry === undefined ? active.map((_, i) => i) : [retry]
    const run = crypto.randomUUID()
    setError('')
    const jobs = ids.map((i) => {
      controllers.current[i]?.abort()
      const ctrl = new AbortController()
      controllers.current[i] = ctrl
      updateLane(i, { text: '', status: 'streaming' })
      return ctrl
    })
    try {
      await request(run, {
        op: 'start',
        input: { models: active.map((m) => m.id), sources: fileIds, prompt, app: app.id, direct },
      })
      await Promise.all(
        ids.map((i, k) =>
          play(run, i, app.answers[i].text, jobs[k].signal, (text, status) => {
            if (!jobs[k].signal.aborted) updateLane(i, { text, status })
          }),
        ),
      )
    } catch (e) {
      ids.forEach((i, k) => {
        if (!jobs[k].signal.aborted) {
          jobs[k].abort()
          updateLane(i, { text: '', status: 'error' })
          setError('Playback failed. ' + String(e))
        }
      })
    }
  }
  useEffect(() => {
    let alive = true
    setPacket('')
    const prompt = input.trim() || question
    if (panel === 'sources' && prompt && mode !== 'Formation') {
      const id = window.setTimeout(() => {
        prepare({ app: app.id, direct, models: chosen.slice(0, count), sources: fileIds, prompt })
          .then((data) => {
            if (alive) setPacket(JSON.stringify(data, null, 2))
          })
          .catch(() => {
            if (alive) setError('Could not prepare the request')
          })
      }, 100)
      return () => {
        alive = false
        window.clearTimeout(id)
      }
    }
  }, [panel, input, question, app, direct, chosen, fileIds, count, mode])
  function save() {
    setDecisions([decision, ...decisions])
    setCitations([])
    setNote('')
    setPanel(undefined)
    notify('Saved in Decisions for this session')
  }
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (e.key === 'Escape' && !dialog.current?.open) setPanel(undefined)
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'k') {
        e.preventDefault()
        setQuery('')
        setModal('search')
      }
    }
    const narrow = window.matchMedia('(max-width: 940px)')
    const resize = () => setCollapsed(narrow.matches)
    // A hidden webview may change size between the initial render and this effect.
    narrow.addEventListener('change', resize)
    resize()
    window.addEventListener('keydown', key)
    return () => {
      window.removeEventListener('keydown', key)
      narrow.removeEventListener('change', resize)
    }
  }, [])
  useEffect(() => {
    if (modal) dialog.current?.showModal()
    else dialog.current?.close()
  }, [modal])
  const appIcon = [<GitBranch />, <ShieldCheck />, <FileText />][index]
  const togglePanel = (p: Panel) => setPanel(p === panel ? undefined : p)
  return (
    <div className={'workspace' + (collapsed ? ' collapsed' : '') + (panel ? ' inspecting' : '')}>
      <aside className="side">
        <div className="brand">
          <Mark />
          <strong>Formation</strong>
          <span>by Alina</span>
        </div>
        <button className="new" onClick={() => openApp(index, true)}>
          <Plus />
          New thread
        </button>
        <nav>
          <button
            onClick={() => {
              setQuery('')
              setModal('search')
            }}
          >
            <Search />
            Search<kbd>Ctrl K</kbd>
          </button>
          <button onClick={() => setModal('apps')}>
            <Grid2X2 />
            Apps
          </button>
          <button onClick={() => setModal('decisions')}>
            <Bookmark />
            Decisions{decisions.length > 0 && <small>{decisions.length}</small>}
          </button>
        </nav>
        <div className="section-label">Projects</div>
        <button className="project" aria-expanded={!expanded} onClick={() => setExpanded(!expanded)}>
          <Folder />
          Formation OS{expanded ? <ChevronRight /> : <ChevronDown />}
        </button>
        {!expanded && (
          <div className="threads">
            {labels.map((name, i) => (
              <button
                className={i === index && question ? 'current' : ''}
                key={i}
                onClick={() => openApp(i)}
              >
                <MessageSquare />
                {name}
              </button>
            ))}
          </div>
        )}
        <div className="spacer" />
        <button className="demo" onClick={() => setModal('about')}>
          <FlaskConical />
          Demo workspace
          <ChevronRight />
        </button>
        <div className="profile">
          <span className="avatar">M</span>
          <span>
            Matt<small>Personal workspace</small>
          </span>
        </div>
      </aside>
      <section className="work">
        <header>
          <IconButton name="Toggle sidebar" onClick={() => setCollapsed(!collapsed)}>
            <PanelLeft />
          </IconButton>
          <div className="crumb">
            <span>Formation OS</span>
            <ChevronRight />
            <b>{title}</b>
          </div>
          <div className="spacer" />
          {busy && (
            <button className="stop" onClick={stopAll}>
              <Square />
              Stop all
            </button>
          )}
          <button className="quiet" onClick={() => togglePanel('draft')}>
            <Bookmark />
            Decision{citations.length > 0 && ' · ' + citations.length}
          </button>
          <IconButton name="Inspect context" onClick={() => togglePanel('sources')}>
            <PanelRight />
          </IconButton>
        </header>
        <div className="split">
          <main>
            <div className="scroll">
              <div className="inner">
                <div className="toolbar">
                  <div className="modes">
                    {(['Single', 'Compare', 'Formation'] as const).map((m, i) => (
                      <button key={m} aria-pressed={mode === m} onClick={() => editMode(m)}>
                        {[<MessageSquare />, <Columns2 />, <Workflow />][i]}
                        {m}
                      </button>
                    ))}
                  </div>
                  <button className="quiet appChoice" onClick={() => setModal('apps')}>
                    {direct ? <MessageSquare /> : appIcon}
                    {direct ? 'No app' : app.name}
                    <ChevronDown />
                  </button>
                </div>
                <div className="brief">
                  <h1>{question || 'What would you like to work on?'}</h1>
                  <div className="sources">
                    {visibleSources.map((s) => (
                      <button key={s.id} onClick={() => setPanel('sources')}>
                        <FileText />
                        {s.name}
                      </button>
                    ))}
                    <button className="add" onClick={() => setPanel('sources')}>
                      <Plus />
                      Context
                    </button>
                  </div>
                </div>
                {!question && (
                  <div className="empty">
                    <Mark />
                    <h2>Start with one model</h2>
                    <p>
                      Try a sample task or type a prompt below to rehearse the workflow. Replies use
                      fixed examples.
                    </p>
                    {apps.map((a, i) => (
                      <button key={a.id} onClick={() => openApp(i)}>
                        {a.name}
                        <ArrowUpRight />
                      </button>
                    ))}
                  </div>
                )}
                {question && mode !== 'Formation' && (
                  <div className={'lanes ' + mode}>
                    {active.map((model, i) => {
                      const answer = app.answers[i]
                      const lane = lanes[i] ?? { status: 'complete', text: answer.text }
                      const done = lane.status === 'complete'
                      const included = citations.some(
                        (c) => c.model === model.name && c.quote === answer.text,
                      )
                      return (
                        <article key={model.id}>
                          <div className="lanehead">
                            <button className="model" onClick={() => pick(i)}>
                              <ModelMark model={model} />
                              {model.name}
                              <ChevronDown />
                            </button>
                            <div className="spacer" />
                            <span className={'state ' + lane.status}>
                              {done ? (
                                <>
                                  <Check />
                                  Complete
                                </>
                              ) : (
                                lane.status
                              )}
                            </span>
                          </div>
                          <div className="answer">
                            <h2>{answer.title}</h2>
                            <p>
                              {lane.text}
                              {lane.status === 'streaming' && <span className="cursor" />}
                            </p>
                            {done && 'graphic' in answer && <Diagram kind={answer.graphic} />}
                            {done && <p className="note">{answer.note}</p>}
                          </div>
                          <footer>
                            {lane.status === 'streaming' ? (
                              <button
                                className="stop"
                                onClick={() => {
                                  controllers.current[i].abort()
                                  updateLane(i, { ...lane, status: 'cancelled' })
                                }}
                              >
                                <Square />
                                Stop
                              </button>
                            ) : done ? (
                              <button
                                className={'use' + (included ? ' included' : '')}
                                onClick={() => cite(i, lane.text)}
                              >
                                {included ? <Check /> : <Quote />}
                                {included ? 'Added to decision' : 'Use in decision'}
                              </button>
                            ) : (
                              <button className="use" onClick={() => void send(i)}>
                                <RotateCcw />
                                Retry
                              </button>
                            )}
                            <div className="spacer" />
                            {done && (
                              <>
                                <IconButton
                                  name={'Copy ' + model.name}
                                  onClick={async () => {
                                    try {
                                      await navigator.clipboard.writeText(
                                        [answer.title, lane.text, answer.note].join('\n\n'),
                                      )
                                      notify('Response copied')
                                    } catch {
                                      notify('Copy unavailable in this view')
                                    }
                                  }}
                                >
                                  <Copy />
                                </IconButton>
                                <IconButton name={'Replay ' + model.name} onClick={() => void send(i)}>
                                  <RotateCcw />
                                </IconButton>
                              </>
                            )}
                          </footer>
                        </article>
                      )
                    })}
                  </div>
                )}
                {question === app.question &&
                  app.id === 'budget' &&
                  !direct &&
                  mode !== 'Formation' &&
                  active.every((_, i) => !lanes[i] || lanes[i].status === 'complete') && (
                    <Review
                      onAdd={(items) => {
                        const lines = items
                          .map((item) => '- ' + item)
                          .filter((line) => !note.split('\n').includes(line))
                        if (lines.length) setNote([note, ...lines].filter(Boolean).join('\n'))
                        setPanel('draft')
                      }}
                    />
                  )}
                {question && mode === 'Formation' && (
                  <div className="flow">
                    {active.map((model, i) => (
                      <div key={i}>
                        {i > 0 && (
                          <div className="link">
                            <ArrowDown />
                            Handoff
                          </div>
                        )}
                        <div className={'step ' + (step === i ? 'active' : '')}>
                          <span className="number">0{i + 1}</span>
                          <div className="stepbody">
                            <div className="row">
                              <h2>{roles[i]}</h2>
                              <button className="model" onClick={() => pick(i)}>
                                <ModelMark model={model} size={18} />
                                {model.name}
                                <ChevronDown />
                              </button>
                            </div>
                            <p>
                              {step > i
                                ? app.steps[i]
                                : step === i && runningTeam
                                  ? 'Working…'
                                  : 'Waiting for handoff'}
                            </p>
                          </div>
                          {step > i && (
                            <IconButton
                              name={'Use ' + roles[i] + ' in decision'}
                              onClick={() => cite(i, app.steps[i])}
                            >
                              <Quote />
                            </IconButton>
                          )}
                        </div>
                      </div>
                    ))}
                  </div>
                )}
                {error && <p role="alert">{error}</p>}
              </div>
            </div>
            <div className="dock inner">
              <div className="composer">
                <textarea
                  rows={1}
                  autoFocus
                  ref={composer}
                  value={input}
                  maxLength={1800}
                  onChange={(e) => setInput(e.target.value)}
                  aria-label="Prompt"
                  onKeyDown={(e) => {
                    if (e.nativeEvent.isComposing) return
                    if (e.key === 'Escape' && busy && !panel) {
                      e.preventDefault()
                      stopAll()
                    }
                    if (e.key === 'Enter' && !e.shiftKey) {
                      e.preventDefault()
                      void send()
                    }
                  }}
                  placeholder={
                    mode === 'Compare'
                      ? 'Ask both models…'
                      : mode === 'Formation'
                        ? 'Give the team a task…'
                        : 'Ask ' + active[0].name + '…'
                  }
                />
                <div className="row">
                  <IconButton name="Select sources" onClick={() => togglePanel('sources')}>
                    <Plus />
                  </IconButton>
                  {active.map((m, i) => (
                    <button key={m.id} className="chip" onClick={() => pick(i)}>
                      <ModelMark model={m} size={16} />
                      {m.name}
                      <ChevronDown />
                    </button>
                  ))}
                  <div className="spacer" />
                  <button
                    className="send"
                    disabled={busy || (!input.trim() && !question)}
                    onClick={() => void send()}
                  >
                    {!input.trim() && question ? 'Replay' : mode === 'Compare' ? 'Send to 2' : 'Run'}
                    {!input.trim() && question ? <RotateCcw /> : <ArrowUp />}
                  </button>
                </div>
              </div>
              <button className="hint" onClick={() => setModal('about')}>
                <span />
                Offline demo · Sample responses · No model calls
              </button>
            </div>
          </main>
          {panel && (
            <aside className="inspector">
              <div className="row">
                <h2>{panel === 'sources' ? 'Context' : 'Draft decision'}</h2>
                <div className="spacer" />
                <IconButton name="Close inspector" onClick={() => setPanel(undefined)}>
                  <X />
                </IconButton>
              </div>
              {panel === 'sources' ? (
                <>
                  <div className="section-label">App instructions</div>
                  <p>
                    {direct
                      ? 'None. The request contains only your prompt and selected context.'
                      : app.instruction}
                  </p>
                  <button className="quiet" onClick={() => setDirect(!direct)}>
                    {direct ? 'Use ' + app.name : 'Remove app instructions'}
                  </button>
                  <div className="section-label">Project files</div>
                  {sources.map((s) => (
                    <div className="file" key={s.id}>
                      <label>
                        <input
                          type="checkbox"
                          checked={fileIds.includes(s.id)}
                          disabled={busy}
                          onChange={() => {
                            setFileIds(
                              fileIds.includes(s.id)
                                ? fileIds.filter((id) => id !== s.id)
                                : [...fileIds, s.id],
                            )
                            setCitations([])
                          }}
                        />
                        {s.name}
                      </label>
                      <details>
                        <summary>Preview</summary>
                        <p>{s.text}</p>
                      </details>
                    </div>
                  ))}
                  <div className="section-label">Simulated destinations</div>
                  {active.map((m) => (
                    <div className="route" key={m.id}>
                      <ModelMark model={m} size={17} />
                      {m.name}
                      <small>{m.access}</small>
                    </div>
                  ))}
                  <p>
                    Only the selected sample files go into the demo request. No network or tool access.
                  </p>
                  {packet && (
                    <details className="packet">
                      <summary>View request JSON</summary>
                      <pre>{packet}</pre>
                    </details>
                  )}
                </>
              ) : (
                <>
                  <div className="section-label">Selected excerpts · {citations.length}</div>
                  {!citations.length && (
                    <p>Choose a quote from a response to bring it into this decision.</p>
                  )}
                  {citations.map((c, i) => (
                    <div className="file" key={i}>
                      <div className="row">
                        <b>{c.model}</b>
                        <div className="spacer" />
                        <IconButton
                          name="Remove excerpt"
                          onClick={() => setCitations(citations.filter((_, j) => j !== i))}
                        >
                          <X />
                        </IconButton>
                      </div>
                      <p>{c.quote}</p>
                    </div>
                  ))}
                  <div className="section-label">Your conclusion</div>
                  <textarea
                    aria-label="Conclusion"
                    placeholder="What did you decide, and why?"
                    value={note}
                    onChange={(e) => setNote(e.target.value)}
                  />
                  <p>Decisions last until this session closes. Export a copy to keep it.</p>
                  <button className="send" disabled={!note.trim() && !citations.length} onClick={save}>
                    <Check />
                    Save decision
                  </button>
                  {!!(note || citations.length) && <DownloadDecision item={decision} />}
                </>
              )}
            </aside>
          )}
        </div>
      </section>
      <dialog
        ref={dialog}
        onCancel={() => setModal(undefined)}
        onClick={(e) => {
          if (e.target === dialog.current) setModal(undefined)
        }}
      >
        <div className="dialog-body">
          <div className="row">
            <h2>
              {modal &&
                {
                  apps: 'Apps',
                  models: 'Choose a model',
                  decisions: 'Decisions',
                  about: 'Desktop preview',
                  search: 'Search examples',
                }[modal]}
            </h2>
            <div className="spacer" />
            <IconButton name="Close dialog" onClick={() => setModal(undefined)}>
              <X />
            </IconButton>
          </div>
          {modal === 'apps' && (
            <>
              <p>Each app is a reusable set of instructions. Choose any model to run it.</p>
              <button
                className="option"
                onClick={() => {
                  setDirect(true)
                  setModal(undefined)
                }}
              >
                <MessageSquare />
                <span>
                  No app<small>Use just your prompt and selected context.</small>
                </span>
              </button>
              {apps.map((a, i) => (
                <AppOption key={i} app={a} onOpen={() => openApp(i)} />
              ))}
            </>
          )}
          {modal === 'search' && (
            <>
              <input
                type="search"
                placeholder="Find a thread…"
                aria-label="Search examples"
                value={query}
                onChange={(e) => setQuery(e.target.value)}
              />
              {labels.map(
                (name, i) =>
                  name.toLowerCase().includes(query.toLowerCase()) && (
                    <button key={name} className="option" onClick={() => openApp(i)}>
                      <MessageSquare />
                      {name}
                    </button>
                  ),
              )}
              {!labels.some((n) => n.toLowerCase().includes(query.toLowerCase())) && (
                <p>No matching threads</p>
              )}
            </>
          )}
          {modal === 'models' && (
            <>
              <p>Preview a route. All models use scripted responses here.</p>
              {models.map((m) => (
                <button key={m.id} className="option" onClick={() => changeModel(m)}>
                  <ModelMark model={m} />
                  <span>
                    {m.name}
                    <small>
                      {m.provider} · {m.access}
                    </small>
                  </span>
                  <div className="spacer" />
                  {m.id === chosen[modelIndex] ? <Check /> : active.includes(m) ? 'Swap' : ''}
                </button>
              ))}
            </>
          )}
          {modal === 'decisions' && (
            <>
              {!decisions.length && (
                <p>Use an excerpt in a decision, add your reasoning, then save it here.</p>
              )}
              {decisions.map((item, i) => (
                <div className="file" key={i}>
                  <b>{item.title}</b>
                  <p>{item.note}</p>
                  {item.citations.map((c, j) => (
                    <p key={j}>
                      {c.model} · {c.quote}
                    </p>
                  ))}
                  <DownloadDecision item={item} />
                </div>
              ))}
            </>
          )}
          {modal === 'about' && (
            <>
              <p>{runtime} · Offline fixtures</p>
              <div className="option">
                <AppWindow />
                Select an app and inspect its context.
              </div>
              <div className="option">
                <Boxes />
                Use Single for one model, Compare for two independent answers or Formation for a handoff.
              </div>
              <div className="option">
                <CircleCheck />
                Replay a run, collect excerpts and save a decision.
              </div>
              <p>
                Example threads reset when reopened. Prompts rehearse the interface with fixed answers.
                Nothing is sent to a provider or billed.
              </p>
            </>
          )}
        </div>
      </dialog>
      {toast && (
        <div className="toast" role="status">
          {toast}
        </div>
      )}
    </div>
  )
}
function AppOption({ app, onOpen }: { app: App; onOpen: () => void }) {
  return (
    <button className="option" onClick={onOpen}>
      <Layers />
      <span>
        {app.name}
        <small>{app.summary}</small>
      </span>
      <div className="spacer" />
      <ChevronRight />
    </button>
  )
}
createRoot(document.getElementById('root')!).render(<Workspace />)
