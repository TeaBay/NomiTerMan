import { paint } from './terminal.js';
import { attachments } from './attachments.js';

const $ = id => document.getElementById(id);
const home = $('home'), terminal = $('console'), line = $('line'), log = $('scrollback');
const folder = $('folder'), conflict = $('conflict');
const views = new Map();
const echo = $('echo'), paper = $('paper');
let active = null, homeScroll = 0;

const { access } = document.documentElement.dataset;
let accessKey = access === 'direct' ? '' : '1';
let launch;
function readAccess() {
  if (access !== 'direct') return false;
  const fragment = location.hash.slice(1);
  const fresh = /^[a-f0-9-]{36}$/.test(fragment);
  // Only a random launch ID goes in history. A restored document must not
  // mistake an old history entry for the generation of the current key.
  if (fresh) {
    launch = crypto.randomUUID();
    accessKey = fragment;
  }
  if (fragment) history.replaceState({ launch }, '', '/');
  try {
    if (fresh) sessionStorage.setItem('nomi-access', JSON.stringify({ launch, accessKey }));
    else if (!accessKey) {
      const saved = JSON.parse(sessionStorage.getItem('nomi-access'));
      if (saved?.launch && saved.accessKey) ({ launch, accessKey } = saved);
    }
  } catch { /* Keep the launch key in memory when storage is blocked. */ }
  return fresh;
}

const language = $('language');
const task = $('task');
const homeFiles = attachments({
  button: $('taskAttach'), tray: $('taskTray'), translate,
  feedback: (zh, en) => message('notice', zh, en, true), changed: updateTask,
});
const terminalFiles = attachments({
  button: $('terminalAttach'), tray: $('terminalTray'), translate, feedback,
  changed() {
    $('pendingFiles').hidden = $('terminalTray').hidden;
    if (active && $('latest').hidden) revealCursor(true);
  },
});
function updateTask() {
  $('startTask').disabled = !task.value.trim() && $('taskTray').hidden;
}
const engine = access === 'direct' ? ['本機終端機', 'Local terminal'] : ['終端機', 'Terminal'];
function preferredLanguage() {
  try {
    const saved = localStorage.getItem('nomi-language');
    if (saved === 'en' || saved === 'zh-TW') return saved;
    const previous = localStorage.getItem('ptynook-language') || localStorage.getItem('helm-language');
    if (previous === 'en' || previous === 'zh-TW') {
      localStorage.setItem('nomi-language', previous);
      localStorage.removeItem('ptynook-language');
      localStorage.removeItem('helm-language');
      return previous;
    }
  } catch { /* The browser may block storage. */ }
  return /^en(?:-|$)/i.test(navigator.language) ? 'en' : 'zh-TW';
}
function translate(zh, en) {
  return language.value === 'en' ? en : zh;
}
// Keep both versions on UI nodes so a switch never has to reload or replay a request.
function setText(node, zh, en) {
  node.dataset.zh = zh;
  node.dataset.en = en;
  node.textContent = translate(zh, en);
  return node;
}
function updateTitle() {
  document.title = active
    ? (active.title || translate('終端機', 'Terminal')) + ' · ' + $('program').textContent + ' · Nomi'
    : translate('Nomi · 工作階段', 'Nomi · Sessions');
}
function updateFullscreen() {
  const label = document.fullscreenElement
    ? translate('結束全螢幕', 'Exit fullscreen') : translate('全螢幕', 'Fullscreen');
  $('fullscreen').title = $('fullscreen').ariaLabel = label;
}
function applyLanguage() {
  document.documentElement.lang = language.value;
  for (const node of document.querySelectorAll('[data-en]')) {
    node.dataset.zh ??= node.textContent;
    node.textContent = translate(node.dataset.zh, node.dataset.en);
  }
  for (const node of document.querySelectorAll('[data-en-label]')) {
    node.dataset.zhLabel ??= node.getAttribute('aria-label');
    const label = translate(node.dataset.zhLabel, node.dataset.enLabel);
    node.setAttribute('aria-label', label);
    if (node.matches('button, select')) node.title = label;
  }
  folder.placeholder = folder.getAttribute('aria-label');
  task.placeholder = task.getAttribute('aria-label');
  homeFiles.refresh();
  terminalFiles.refresh();
  document.body.dataset.drop = translate('放開以加入附件', 'Drop to attach files');
  echo.dataset.placeholder = translate('點一下，直接輸入至終端機', 'Tap to type in the terminal');
  updateTitle();
  updateFullscreen();
}
language.value = preferredLanguage();
setText($('engine'), ...engine);
applyLanguage();
language.onchange = () => {
  applyLanguage();
  try { localStorage.setItem('nomi-language', language.value); }
  catch { /* Keep the choice for this page even without storage. */ }
};

class ApiError extends Error {
  constructor(zh, en, status) {
    super(zh || '無法完成操作。');
    this.en = en || 'Could not complete the request.';
    this.status = status;
  }
}

function api(body, signal) {
  return post('/api', JSON.stringify(body), { 'Content-Type': 'application/json' },
    signal, body.op === 'create' ? 30000 : 10000);
}

async function post(url, body, headers, signal, timeout) {
  let response, data;
  try {
    response = await fetch(url, {
      method: 'POST', mode: 'same-origin', redirect: 'error', cache: 'no-store',
      headers: { ...headers, 'X-Nomi': accessKey },
      signal: AbortSignal.any([signal, AbortSignal.timeout(timeout)]),
      body,
    });
    data = await response.json();
  } catch {
    throw new ApiError('無法連線，請確認網路連線及 Nomi 是否仍在執行。',
      'Cannot connect. Check your network and make sure Nomi is running.');
  }
  if (!response.ok) throw new ApiError(data.error, data.error_en, response.status);
  return data;
}

// Reuse a successful transfer on explicit retry or folder confirmation only.
const uploaded = new WeakMap();
async function upload(files, signal, progress) {
  const paths = [];
  for (const file of files) {
    signal.throwIfAborted();
    progress(`${paths.length + 1} / ${files.length}`);
    const cached = uploaded.get(file);
    if (cached && Date.now() < cached.until) {
      paths.push(cached.path);
      continue;
    }
    const headers = { 'Content-Type': 'application/octet-stream' };
    const ext = /\.([a-z0-9]{1,12})$/i.exec(file.name)?.[1];
    if (ext) headers['X-Nomi-Ext'] = ext;
    const { path } = await post('/upload', file, headers, signal, 180000);
    if (!/^\/tmp\/nomi-uploads-\d+\/upload-[0-9a-f-]{36}(?:\.[a-zA-Z0-9]{1,12})?$/.test(path)) {
      throw new ApiError('附件路徑無效。', 'Invalid attachment path.');
    }
    uploaded.set(file, {path, until: Date.now() + 3600000});
    paths.push(path);
  }
  return paths;
}

function receiveFiles(files) {
  if (document.querySelector('dialog[open]')) return;
  if (active) terminalFiles.add(files);
  else if (!$('taskBox').hidden) homeFiles.add(files);
  else message('notice', '請先開啟終端機再加入附件。', 'Open a terminal to attach files.', true);
}
document.addEventListener('paste', event => {
  const files = event.clipboardData?.files;
  if (!files?.length) return;
  event.preventDefault();
  event.stopPropagation();
  receiveFiles(files);
}, true);
document.addEventListener('dragover', event => {
  if (!event.dataTransfer.types.includes('Files')) return;
  event.preventDefault();
  event.dataTransfer.dropEffect = 'copy';
  if (!document.querySelector('dialog[open]')) document.body.classList.add('drag-files');
});
document.addEventListener('dragleave', event => {
  if (!event.relatedTarget) document.body.classList.remove('drag-files');
});
document.addEventListener('drop', event => {
  document.body.classList.remove('drag-files');
  if (!event.dataTransfer.types.includes('Files')) return;
  event.preventDefault();
  receiveFiles(event.dataTransfer.files);
});

function element(tag, text, className) {
  const node = document.createElement(tag);
  node.textContent = text;
  if (className) node.className = className;
  return node;
}

function message(id, zh = '', en = '', error = false) {
  setText($(id), zh, en).classList.toggle('error', error);
}
function report(id, error, uncertain = false) {
  const problem = error instanceof ApiError ? error : new ApiError();
  message(id,
    problem.message + (uncertain ? ' 請確認輸入內容，未自動重送。' : ''),
    problem.en + (uncertain ? ' Check your input. It was not resent.' : ''), true);
}

function shortId(id) {
  const pane = /^tmux-(\d+)-/.exec(id);
  return pane ? '%' + pane[1] + '·' + id.slice(-4) : '#' + id.slice(0, 8);
}

function summaryKey(id) {
  return 'nomi-summary-' + id;
}
function taskSummary(session) {
  try {
    const key = summaryKey(session.id);
    const saved = localStorage.getItem(key);
    if (saved) return saved;
    const oldKey = 'ptynook-summary-' + session.id;
    const previous = localStorage.getItem(oldKey);
    if (!previous) return session.summary;
    localStorage.setItem(key, previous);
    localStorage.removeItem(oldKey);
    return previous;
  } catch { return session.summary; }
}
$('editSummary').onclick = () => {
  const text = window.prompt(translate(
    '工作摘要（只存於此瀏覽器，清空可恢復自動摘要）',
    'Task summary (only in this browser). Clear to restore the automatic summary.'
  ), taskSummary(active) || '');
  if (text === null) return;
  const summary = text.trim();
  const key = summaryKey(active.id);
  try {
    if (summary) localStorage.setItem(key, summary);
    else localStorage.removeItem(key);
  } catch {
    return feedback('此瀏覽器無法儲存摘要。', 'Cannot save the summary in this browser.');
  }
  if (summary) feedback('已儲存摘要。', 'Summary saved.');
  else feedback('已恢復自動摘要。', 'Automatic summary restored.');
};

function sessionButton(session, resume = false) {
  const { id, cwd, title } = session;
  const button = element('button', '', 'session');
  button.dataset.id = id;
  button.title = [title, cwd, id].join('\n');
  const meta = element('span', '', 'meta row');
  const path = element('span', '', 'dir');
  path.append(element('bdi', cwd));
  const kind = id.startsWith('tmux-') ? element('span', 'tmux') : setText(element('span', ''), '原生', 'Native');
  meta.append(kind, element('b', shortId(id)), path);
  const heading = element('strong', '');
  if (resume) heading.append(setText(element('span', ''), '接手 · ', 'Resume · '));
  heading.append(title || setText(element('span', ''), ...engine));
  const details = element('span', '');
  details.append(heading);
  const summary = taskSummary(session);
  if (summary) details.append(element('bdi', summary, 'summary'));
  button.append(meta, details);
  button.onclick = () => {
    if (conflict.open) conflict.close();
    openSession(id);
  };
  return button;
}

const actions = $('sessionActions');
const confirmEnd = $('confirmEnd');
const cancelEnd = $('cancelEnd');

function sessionRow(session) {
  const row = element('div', '', 'session-row');
  const more = element('button', '⋮', 'more');
  const label = shortId(session.id);
  more.dataset.enLabel = `Session options ${label}`;
  more.dataset.zhLabel = `工作階段選項 ${label}`;
  more.title = more.ariaLabel = translate(more.dataset.zhLabel, more.dataset.enLabel);
  more.setAttribute('aria-haspopup', 'dialog');
  more.onclick = () => {
    if ($('refresh').disabled) return;
    const { id, cwd, title } = session;
    const tmux = id.startsWith('tmux-');
    setText($('actionTitle'), '工作階段選項', 'Session options');
    $('endTarget').textContent = [
      [tmux ? 'tmux' : translate('原生', 'Native'), label, title].join(' · '),
      taskSummary(session), cwd,
    ].filter(Boolean).join('\n');
    $('endWarning').hidden = confirmEnd.hidden = true;
    $('requestEnd').hidden = false;
    $('requestEnd').onclick = () => {
      setText($('actionTitle'), '確定要結束工作階段嗎？', 'End this session?');
      setText($('endWarning'), ...(tmux ? [
        '這個 tmux 窗格會在所有裝置上關閉。未儲存的工作可能遺失。',
        'This tmux pane will close on all devices. Unsaved work may be lost.',
      ] : [
        '這個終端機會在所有裝置上關閉。未儲存的工作可能遺失。',
        'This terminal will close on all devices. Unsaved work may be lost.',
      ]));
      $('requestEnd').hidden = true;
      $('endWarning').hidden = confirmEnd.hidden = false;
      cancelEnd.focus();
    };
    confirmEnd.onclick = () => endSession(session);
    actions.showModal();
  };
  row.append(sessionButton(session), more);
  return row;
}

cancelEnd.onclick = () => actions.close();
actions.onclose = () => {
  if (actions.open) return;
  $('endTarget').textContent = '';
  $('requestEnd').onclick = confirmEnd.onclick = null;
};
actions.oncancel = event => {
  if (confirmEnd.disabled) event.preventDefault();
};
let ending;
async function endSession(session) {
  if (ending || !actions.open || confirmEnd.hidden) return;
  const { id } = session;
  const request = ending = new AbortController();
  confirmEnd.disabled = cancelEnd.disabled = true;
  setText($('actionTitle'), '正在結束工作階段…', 'Ending session…');
  try {
    await api({ op: 'end', session }, request.signal);
    if (request.signal.aborted) return;
    try { localStorage.removeItem(summaryKey(id)); } catch { /* Storage may be blocked. */ }
    message('notice', `已結束工作階段 ${shortId(id)}。`, `Session ${shortId(id)} ended.`);
  } catch (error) {
    if (!request.signal.aborted) report('notice', error);
  } finally {
    if (ending === request) {
      closeActions();
      listSessions();
    }
  }
}
function closeActions() {
  ending?.abort();
  ending = null;
  confirmEnd.disabled = cancelEnd.disabled = false;
  actions.close();
}

let listing;
async function listSessions() {
  if (actions.open && !ending) closeActions();
  listing?.abort();
  const request = listing = new AbortController();
  $('refresh').disabled = true;
  try {
    const { sessions, root, folders, tasks, incomplete, tmux_unavailable, folders_unavailable } = await api({ op: 'list' }, request.signal);
    if (request.signal.aborted) return;
    $('taskBox').hidden = !tasks;
    $('root').textContent = root;
    $('folders').replaceChildren(...folders.map(value => new Option(value, value)));
    $('sessions').replaceChildren(...sessions.map(sessionRow));
    $('count').textContent = sessions.length;
    const warnings = [];
    if (incomplete) warnings.push(['部分原生工作階段暫時無法列出。', 'Some native sessions could not be listed.']);
    if (tmux_unavailable) warnings.push(['目前無法連線到 tmux。', 'tmux is unavailable.']);
    if (folders_unavailable) warnings.push(['無法列出起始目錄，請輸入完整路徑。', 'Folder suggestions unavailable. Enter an absolute path.']);
    if (warnings.length) message('listStatus', warnings.map(w => w[0]).join(''), warnings.map(w => w[1]).join(' '), true);
    else if (sessions.length) message('listStatus');
    else message('listStatus', '目前沒有可連線的工作階段。', 'No sessions available.');
    for (const id of views.keys()) {
      if (id.startsWith('tmux-') ? tmux_unavailable : incomplete) continue;
      if (!sessions.some(s => s.id === id)) views.delete(id);
    }
  } catch (error) {
    if (!request.signal.aborted) report('listStatus', error);
  } finally {
    if (listing === request) $('refresh').disabled = false;
  }
}

function terminalSize() {
  const cell = $('cell').getBoundingClientRect();
  // Reserve both bars, scrollbars, padding and the device's safe areas.
  const style = getComputedStyle(terminal);
  const width = innerWidth - parseFloat(style.paddingLeft) - parseFloat(style.paddingRight) - 32;
  const height = innerHeight - parseFloat(style.paddingTop) - parseFloat(style.paddingBottom)
    - (style.getPropertyValue('--phone').trim() === '1' ? 158 : 120);
  return { cols: Math.max(20, Math.floor(width / cell.width)), rows: Math.max(8, Math.floor(height / cell.height)) };
}

let creating, confirmTask = false;
async function create(shared = false, startTask = false) {
  if ($('capture').disabled || active || conflict.open) return;
  if (startTask && ($('taskBox').hidden || $('startTask').disabled)) return;
  const request = creating = new AbortController();
  $('capture').disabled = true;
  $('sessions').inert = true;
  homeFiles.setBusy(true);
  try {
    let prompt;
    if (startTask) {
      const files = homeFiles.files;
      const text = task.value.trim();
      if (encoder.encode(text).length + files.length * 96 > 16384) {
        throw new ApiError('任務太長，請縮短文字或改用附件。', 'Task too long. Shorten it or attach a file.');
      }
      const paths = await upload(files, request.signal, count =>
        message('notice', `正在上傳 ${count}…`, `Uploading ${count}…`));
      prompt = [text, ...paths].filter(Boolean).join('\n');
    }
    if (request.signal.aborted) return;
    message('notice', '正在開啟終端機…', 'Opening terminal…');
    const result = await api({ op: 'create', task: prompt, folder: folder.value.trim(), shared, ...terminalSize() }, request.signal);
    if (request.signal.aborted) return;
    message('notice');
    if (result.conflicts) {
      confirmTask = startTask;
      if (result.incomplete) {
        setText($('question'), '無法檢查所有原生工作階段。要在這個目錄另開終端機嗎？',
          'Could not check all native sessions. Open another terminal in this folder?');
      } else {
        setText($('question'), '這個目錄已有工作階段', 'This folder already has a session');
      }
      $('cwd').textContent = result.cwd;
      $('resumeHint').hidden = $('resume').hidden = !result.conflicts.length;
      $('resume').replaceChildren(...result.conflicts.map(session => sessionButton(session, true)));
      conflict.showModal();
    } else {
      if (startTask) {
        task.value = '';
        homeFiles.clear();
        updateTask();
      }
      folder.value = '';
      openSession(result.id);
    }
  } catch (error) {
    if (request.signal.aborted) return;
    report('notice', error);
    listSessions();
  } finally {
    if (creating === request) {
      creating = null;
      homeFiles.setBusy(false);
      $('capture').disabled = false;
      $('sessions').inert = false;
    }
  }
}
$('refresh').onclick = listSessions;
$('start').onclick = () => create();
$('startTask').onclick = () => create(false, true);
task.oninput = updateTask;
let taskNewline = false;
task.onkeydown = event => {
  taskNewline = event.key === 'Enter' && event.shiftKey;
  if (event.key === 'Enter' && !taskNewline && !event.isComposing && event.keyCode !== 229) {
    event.preventDefault();
    if (!event.repeat) create(false, true);
  }
};
task.onkeyup = task.onblur = () => { taskNewline = false; };
task.onbeforeinput = event => {
  // Android IMEs can send only an editing operation, without an Enter keydown.
  if (event.cancelable && !taskNewline && !event.isComposing && editKey(event.inputType) === 'Enter') {
    event.preventDefault();
    create(false, true);
  }
};
$('shared').onclick = () => { conflict.close(); create(true, confirmTask); };
$('cancel').onclick = () => conflict.close();

// Only the reading position lives in this tab.
const maxHistory = 10000;
function position(view) {
  return {
    left: log.scrollLeft, top: log.scrollTop - $('screen').offsetTop, scrollTop: log.scrollTop,
    follow: $('latest').hidden, total: view.total, loaded: view.loaded,
  };
}
function trackScroll() {
  $('latest').hidden = log.scrollHeight - log.clientHeight - log.scrollTop < 5;
}
function revealCursor(bottom = false) {
  const cursor = $('cursor');
  if (bottom) log.scrollTop = log.scrollHeight;
  if (!cursor.hidden && !active.phone) {
    const x = cursor.offsetLeft + $('screen').offsetLeft;
    const y = cursor.offsetTop + $('screen').offsetTop;
    if (x < log.scrollLeft || x + cursor.offsetWidth > log.scrollLeft + log.clientWidth) {
      log.scrollLeft = Math.max(0, x - log.clientWidth * .65);
    }
    if (y < log.scrollTop || y + cursor.offsetHeight > log.scrollTop + log.clientHeight) {
      log.scrollTop = Math.max(0, y - log.clientHeight * .7);
    }
  }
  trackScroll();
}
log.onscroll = trackScroll;
$('latest').onclick = () => { log.scrollTop = log.scrollHeight; trackScroll(); };
$('older').onclick = () => {
  if (!active?.channel) return;
  active.want = Math.min(active.available, Math.max(512, active.loaded * 4));
  $('older').disabled = true;
  schedule(active.channel, 0);
};

function selection() {
  const range = getSelection();
  return range && !range.isCollapsed && log.contains(range.anchorNode) ? range : null;
}
function render(view, frame, requested) {
  const { session, rows, cols, lines, x, y, cursor } = frame;
  const total = frame.history + frame.discarded;
  view.available = frame.history;
  const { cwd, title } = session;
  view.summary = session.summary;
  view.bracketedPaste = frame.bracketed_paste;
  view.applicationCursor = frame.application_cursor;
  const before = view.saved || position(view);
  const prior = lines.length - rows;
  const delta = total - view.total;
  const history = $('history');
  // Live polls request zero history. Fetch a missing tail only after the count changes.
  if (!frame.history || (requested && (prior >= view.loaded + delta || prior === frame.history || view.replacing))) {
    history.textContent = lines.slice(0, prior).join('\n');
    view.loaded = prior;
    view.total = total;
    view.replacing = false;
  } else if (delta > 0 && prior >= delta) {
    const added = lines.slice(prior - delta, prior).join('\n');
    const combined = view.loaded ? history.textContent + '\n' + added : added;
    view.loaded += delta;
    history.textContent = view.loaded > frame.history ? combined.split('\n').slice(-frame.history).join('\n') : combined;
    view.loaded = Math.min(view.loaded, frame.history);
    view.total = total;
  } else if (delta !== 0) {
    view.want = Math.max(view.want, delta > 0 ? Math.min(maxHistory, delta) : Math.max(128, view.loaded));
    view.replacing = delta < 0;
  }
  history.style.setProperty('--rows', view.loaded + 'lh');
  $('older').hidden = view.loaded >= frame.history;
  $('older').disabled = !!view.want;
  paper.style.setProperty('--columns', cols + 'ch');
  $('live').style.setProperty('--rows', rows + 'lh');
  const caret = $('cursor');
  const cursorMoved = view.cursorY !== y || view.cursorX !== x;
  const hide = !cursor;
  const changed = !view.ansi || view.ansi.length !== frame.ansi.length ||
    frame.ansi.some((row,i) => view.ansi[i] !== row);
  if (changed || view.cols !== cols || (view.phone && (cursorMoved || hide !== caret.hidden))) {
    view.cols = cols;
    const row = view.phone && !hide ? y : -1;
    const last = view.phone ? Math.max(row, lines.findLastIndex(l => l.trim()) - prior) : rows - 1;
    paint($('live'), frame.ansi, { echo, cursorRow: row, column: x, lastRow: last });
    if (view.phone) {
      const mark = echo.querySelector('.cell-caret');
      if (mark) echo.scrollTop += mark.getBoundingClientRect().bottom - echo.getBoundingClientRect().bottom + 4;
    }
    view.ansi = frame.ansi;
  }
  view.cursorY = y;
  view.cursorX = x;
  caret.hidden = hide;
  caret.style.left = x + 'ch';
  caret.style.top = y + 'lh';
  if (view.cwd !== cwd) {
    view.cwd = cwd;
    $('path').replaceChildren(element('bdi', cwd));
    $('path').title = cwd;
  }
  if (view.title !== title) {
    view.title = title;
    updateTitle();
  }
  if (view.uncertain) {
    feedback('部分輸入可能尚未送達，請確認終端機內容。', 'Some input may not have arrived. Check the terminal.');
    view.uncertain = false;
  }
  if ($('status').textContent) message('status');
  $('retry').hidden = true;
  if (view.saved) log.scrollLeft = before.left;
  if (view.typing || (!view.hasFrame && !view.saved) ||
      (before.follow && ((view.phone && changed) || (cursorMoved && !caret.hidden)))) {
    revealCursor(true);
  } else if (before.follow) {
    log.scrollTop = log.scrollHeight;
    trackScroll();
  } else if (view.phone && before.loaded >= view.loaded - Math.max(0, view.total - before.total)) {
    log.scrollTop = before.scrollTop;
    trackScroll();
  } else {
    const shift = Math.max(0, view.total - before.total) * $('cell').getBoundingClientRect().height;
    log.scrollTop = $('screen').offsetTop + before.top - shift;
    trackScroll();
  }
  view.hasFrame = true;
  view.saved = null;
  view.typing = false;
}

// Every connection owns its poll, pending keystrokes and abort signal. No writes are retried.
function stop(view) {
  const channel = view.channel;
  if (channel?.uploading) {
    terminalFiles.setBusy(false);
    $('insertFiles').disabled = false;
    $('insertFiles').textContent = translate('上傳並插入路徑', 'Upload & insert paths');
  }
  if (channel) {
    clearTimeout(channel.timer);
    channel.controller.abort();
    channel.pending.length = 0;
    view.channel = null;
  }
  line.readOnly = true;
  resetInput();
  control(false);
}
function disconnect(channel, error) {
  if (active?.channel !== channel) return;
  const view = active;
  const uncertain = channel.sending;
  stop(view);
  report('status', error, uncertain);
  $('retry').hidden = false;
  if (error.status !== 410 && error.status !== 403) {
    view.retry = setTimeout(() => connect(view), view.delay);
    view.delay = Math.min(view.delay * 2, 15000);
  }
}
function schedule(channel, delay) {
  if (channel.polling) {
    channel.urgent = true;
    return;
  }
  clearTimeout(channel.timer);
  channel.timer = setTimeout(() => poll(channel), delay);
}
async function poll(channel) {
  if (active?.channel !== channel) return;
  const view = active;
  if (!view.typing && selection()) return schedule(channel, 550);
  channel.polling = true;
  channel.urgent = false;
  // Only the tab being opened or resized changes the PTY. Passive polls never fight for size.
  const resize = channel.resize;
  channel.resize = undefined;
  // tmux can evict and replace rows without changing history_size.
  const refreshHistory = view.id.startsWith('tmux-') && view.loaded && performance.now() >= view.nextHistory;
  const requested = resize || refreshHistory ? Math.max(view.loaded, view.want) : view.want;
  view.want = 0;
  try {
    const frame = await api({ op: 'screen', id: view.id, history: requested, resize }, channel.controller.signal);
    if (view.channel !== channel) return;
    const preserveSelection = selection() && !view.typing;
    if (preserveSelection) {
      view.want = Math.max(view.want, requested);
    } else {
      render(view, frame, requested);
      if (requested) view.nextHistory = performance.now() + 10000;
      // A terminal can change foreground programs while input is queued.
      if (channel.inputId && channel.inputId !== frame.session.id) {
        control(false);
        if (channel.pending.length || composing) {
          channel.pending.length = 0;
          resetInput();
          feedback('前景程式已切換，未送出待處理的輸入。', 'Foreground changed. Pending input was not sent.');
        }
      }
      channel.inputId = frame.session.id;
      line.readOnly = false;
      view.delay = 1000;
    }
    channel.polling = false;
    schedule(channel, channel.urgent || (view.want && !preserveSelection) ? 15 : 550);
  } catch (error) {
    disconnect(channel, error);
  }
}
function connect(view) {
  if (active !== view || view.channel || document.hidden) return;
  clearTimeout(view.retry);
  message('status', '正在連線…', 'Connecting…');
  $('retry').hidden = true;
  view.want = Math.max(128, view.loaded, view.saved?.loaded || 0);
  view.replacing = true;
  view.channel = { controller: new AbortController(), pending: [], resize: terminalSize() };
  poll(view.channel);
}
$('retry').onclick = () => connect(active);

function openSession(id, push = true) {
  if (active) return;
  listing?.abort();
  if (push) history.pushState({ id, launch }, '');
  homeScroll = scrollY;
  home.hidden = true;
  terminal.hidden = false;
  active = { id, loaded: 0, total: 0, saved: views.get(id), delay: 1000 };
  terminal.dataset.id = id;
  $('older').hidden = $('latest').hidden = $('cursor').hidden = true;
  $('program').textContent = shortId(id);
  updateTitle();
  $('history').style.setProperty('--rows', '0px');
  $('live').style.setProperty('--rows', '0px');
  log.scrollLeft = log.scrollTop = $('keys').scrollLeft = 0;
  sizeViewport();
  resetInput();
  connect(active);
  if (matchMedia('(pointer:fine)').matches) focusInput();
}
function closeSession() {
  if (!active) return;
  if (active.hasFrame) views.set(active.id, position(active));
  clearTimeout(active.retry);
  stop(active);
  active = null;
  terminalFiles.clear();
  if (document.fullscreenElement) document.exitFullscreen();
  terminal.hidden = true;
  delete terminal.dataset.id;
  $('history').textContent = $('live').textContent = $('program').textContent = '';
  $('path').textContent = $('path').title = '';
  echo.replaceChildren();
  message('status');
  message('feedback');
  home.hidden = false;
  updateTitle();
  window.scrollTo(0, homeScroll);
}
function navigate() {
  const fresh = readAccess();
  closeSession();
  creating?.abort();
  creating = null;
  homeFiles.setBusy(false);
  $('sessions').inert = false;
  conflict.close();
  closeActions();
  message('notice');
  if (fresh) {
    views.clear();
    task.value = '';
    homeFiles.clear();
    updateTask();
    folder.value = '';
    $('cwd').textContent = $('root').textContent = $('count').textContent = '';
    for (const id of ['resume', 'sessions', 'folders']) $(id).replaceChildren();
    message('listStatus', '正在取得工作階段…', 'Loading sessions…');
    window.scrollTo(0, 0);
  }
  $('capture').disabled = !accessKey || !!creating;
  const state = history.state;
  if (state?.launch !== launch) history.replaceState({ launch }, '');
  if (accessKey && state?.id && state.launch === launch) openSession(state.id, false);
  else listSessions();
}
history.scrollRestoration = 'manual';
$('back').onclick = () => history.back();
// Fragment navigation can fire popstate first. Whichever runs first consumes the link.
window.onpopstate = navigate;
window.onhashchange = () => {
  if (access === 'direct' && location.hash) navigate();
};
document.addEventListener('visibilitychange', () => {
  if (document.hidden) {
    if (active) {
      if (active.channel?.sending) active.uncertain = true;
      stop(active);
    }
  } else if (active) connect(active);
  else listSessions();
});
window.addEventListener('online', () => active ? connect(active) : listSessions());
window.addEventListener('offline', () => {
  if (active?.channel) disconnect(active.channel, new ApiError('網路已中斷。', 'You are offline.'));
});

let feedbackTimer;
function feedback(zh, en) {
  clearTimeout(feedbackTimer);
  message('feedback', zh, en);
  feedbackTimer = setTimeout(() => message('feedback'), 2600);
}
function sizeViewport() {
  if (!active) return;
  const viewport = window.visualViewport;
  const follow = $('latest').hidden;
  if (viewport && viewport.scale === 1) {
    terminal.style.height = viewport.height + 'px';
    terminal.style.top = viewport.offsetTop + 'px';
  }
  const phone = getComputedStyle(terminal).getPropertyValue('--phone').trim() === '1';
  if (active.width !== log.clientWidth || active.phone !== phone || active.height !== terminal.clientHeight) {
    active.height = terminal.clientHeight;
    active.width = log.clientWidth;
    active.phone = phone;
    active.ansi = null;
    if (!active.phone) echo.replaceChildren();
    if (active.channel) {
      active.channel.resize = terminalSize();
      schedule(active.channel, 0);
    }
  }
  if (follow) revealCursor(true);
}
window.addEventListener('resize', sizeViewport);
window.visualViewport?.addEventListener('resize', sizeViewport);
window.visualViewport?.addEventListener('scroll', sizeViewport);
$('fullscreen').hidden = !document.fullscreenEnabled;
$('fullscreen').onclick = async () => {
  const view = active;
  try {
    if (document.fullscreenElement) await document.exitFullscreen();
    else await document.documentElement.requestFullscreen();
  } catch {
    if (active === view) feedback('瀏覽器不允許全螢幕。', 'Your browser blocked fullscreen mode.');
  }
};
document.onfullscreenchange = updateFullscreen;
$('copy').onclick = async () => {
  const view = active;
  const selected = selection();
  try {
    await navigator.clipboard.writeText(selected ? selected.toString() : $('live').textContent);
    if (active !== view) return;
    if (selected) feedback('已複製選取的文字。', 'Selection copied.');
    else feedback('已複製目前畫面。', 'Current screen copied.');
  } catch {
    if (active === view) feedback('請選取文字後使用瀏覽器的複製功能。', 'Select text and use your browser’s copy command.');
  }
};

const esc = '\x1b';
const keys = {
  Escape: esc, Tab: '\t', Enter: '\r', Backspace: '\x7f',
  ArrowUp: esc + '[A', ArrowDown: esc + '[B', ArrowRight: esc + '[C', ArrowLeft: esc + '[D',
  Home: esc + '[H', End: esc + '[F', Insert: esc + '[2~', Delete: esc + '[3~',
  PageUp: esc + '[5~', PageDown: esc + '[6~',
  F1: esc + 'OP', F2: esc + 'OQ', F3: esc + 'OR', F4: esc + 'OS',
  F5: esc + '[15~', F6: esc + '[17~', F7: esc + '[18~', F8: esc + '[19~',
  F9: esc + '[20~', F10: esc + '[21~', F11: esc + '[23~', F12: esc + '[24~',
};
const ctrl = $('keys').querySelector('[data-key="Control"]');
function control(pressed) {
  ctrl.setAttribute('aria-pressed', String(pressed));
  $('interrupt').hidden = !pressed;
}
function keyData(key, event = {}) {
  const ctrlKey = event.ctrlKey || !$('interrupt').hidden;
  control(false);
  const modifier = 1 + (event.shiftKey ? 1 : 0) + (event.altKey ? 2 : 0) + (ctrlKey ? 4 : 0);
  if (key === 'Tab' && event.shiftKey) return esc + '[Z';
  if (key === 'Enter' && (event.shiftKey || ctrlKey)) return esc + '[13;' + modifier + 'u';
  if (key === 'Backspace' && ctrlKey) return '\b';
  if (modifier > 1 && keys[key]?.length > 2) {
    return esc + '[' + (keys[key].slice(2, -1) || '1') + ';' + modifier + keys[key].slice(-1);
  }
  if (modifier === 1 && active?.applicationCursor && /^(Arrow(Left|Right|Up|Down)|Home|End)$/.test(key)) {
    return esc + 'O' + keys[key].slice(-1);
  }
  let data = keys[key] || key;
  if (ctrlKey && key.length === 1) {
    if (key === ' ' || key === '2') data = '\0';
    else if (key === '?') data = '\x7f';
    else if (/^[a-z@-_]$/i.test(key)) data = String.fromCharCode(key.charCodeAt(0) & 31);
  }
  return (event.altKey ? esc : '') + data;
}

async function flush(channel) {
  if (channel.sending) return;
  channel.sending = true;
  try {
    while (active?.channel === channel && channel.pending.length) {
      const text = channel.pending.shift();
      await api({ op: 'input', id: channel.inputId, text }, channel.controller.signal);
      if (active?.channel !== channel) return;
      active.typing = true;
      schedule(channel, 0);
    }
    channel.sending = false;
  } catch (error) { disconnect(channel, error); }
}
const encoder = new TextEncoder();
async function insertFiles() {
  const channel = active?.channel;
  if (!channel || line.readOnly || channel.sending || composing) {
    return feedback('請等終端機準備好再插入。', 'Wait for the terminal to be ready.');
  }
  if (channel.uploading) return;
  const id = channel.inputId;
  channel.uploading = true;
  terminalFiles.setBusy(true);
  const button = $('insertFiles');
  button.disabled = true;
  try {
    const paths = await upload(terminalFiles.files, channel.controller.signal, count => {
      button.textContent = translate(`上傳 ${count}`, `Uploading ${count}`);
    });
    if (active?.channel !== channel) return;
    if (id !== channel.inputId) {
      return feedback('前景程式已變更，未插入附件。', 'Foreground changed. Paths were not inserted.');
    }
    // Paste only. Never execute the current command as a side effect of a transfer.
    const text = ` ${paths.join(' ')} `;
    channel.sending = true;
    try {
      await api({ op: 'input', id, text: active.bracketedPaste ? `\x1b[200~${text}\x1b[201~` : text }, channel.controller.signal);
    } catch (error) {
      if (active?.channel === channel) disconnect(channel, error);
      return;
    }
    if (active?.channel !== channel) return;
    channel.sending = false;
    active.typing = true;
    schedule(channel, 0);
    terminalFiles.clear();
    feedback('已插入路徑，按 Enter 送出。', 'Paths inserted. Press Enter to submit.');
    focusInput();
  } catch (error) {
    if (active?.channel === channel) {
      if (error instanceof ApiError) feedback(error.message, error.en);
      else feedback('無法上傳，請重新選擇檔案。', 'Upload failed. Select the files again.');
    }
  } finally {
    if (active?.channel === channel) {
      channel.uploading = false;
      terminalFiles.setBusy(false);
      button.disabled = false;
      button.textContent = translate('上傳並插入路徑', 'Upload & insert paths');
    }
  }
}
$('insertFiles').onclick = insertFiles;
function send(text, paste = false) {
  if (!text) return;
  if (!active?.channel || line.readOnly) return feedback('尚未連線，未送出輸入。', 'Not connected. Input was not sent.');
  if (active.channel.uploading) return feedback('附件傳送中，未送出按鍵。', 'Uploading. Key not sent.');
  if (text === '\r' && !$('pendingFiles').hidden) return insertFiles();
  if (paste && /[\x00-\x08\x0b\x0c\x0e-\x1f\x7f]/.test(text)) {
    return feedback('貼上的內容含有控制字元，未送出。', 'Paste blocked: the text contains control characters.');
  }
  const channel = active.channel;
  if (paste && /[\t\r\n]/.test(text) && !active.bracketedPaste) {
    return feedback('目前程式未啟用安全貼上，請逐行輸入。',
      'Safe paste is off in this program. Enter one line at a time.');
  }
  const bracket = paste && active.bracketedPaste;
  const wrap = chunk => bracket ? esc + '[200~' + chunk + esc + '[201~' : chunk;
  const limit = bracket ? 8180 : 8192;
  // Merge plain typing while a request is outstanding, never across a control key.
  const last = channel.pending.length - 1;
  if (!paste && last >= 0 && channel.pending[last].length + text.length < 2048 &&
      !/[\x00-\x1f\x7f]/.test(text) && !/[\x00-\x1f\x7f]/.test(channel.pending[last])) {
    channel.pending[last] += text;
  } else if (text.length * 3 <= limit) {
    channel.pending.push(wrap(text));
  } else {
    const bytes = encoder.encode(text);
    const decoder = new TextDecoder('utf-8', { ignoreBOM: true });
    for (let offset = 0; offset < bytes.length;) {
      let end = Math.min(bytes.length, offset + limit);
      while (end < bytes.length && (bytes[end] & 0xc0) === 0x80) end--;
      channel.pending.push(wrap(decoder.decode(bytes.subarray(offset, end))));
      offset = end;
    }
  }
  if (selection()) getSelection().removeAllRanges();
  revealCursor(true);
  flush(channel);
}

// The textarea is an IME bridge, not a local terminal editor. A leading sentinel
// lets mobile keyboards emit deletion events even after the last commit was sent.
const sentinel = '\u200b';
let composing = false;
function resetInput() {
  composing = false;
  line.classList.remove('composing');
  line.value = sentinel;
  line.setSelectionRange(1, 1);
}
function focusInput() { line.focus({ preventScroll: true }); }
function commitText(text) {
  resetInput();
  if (!text) return;
  if (text.length > 1 || /[\t\r\n]/.test(text)) {
    control(false);
    send(text, true);
  } else {
    send(keyData(text));
  }
}
line.addEventListener('compositionstart', () => {
  composing = true;
  line.classList.add('composing');
});
line.addEventListener('compositionend', event => {
  if (composing) commitText(event.data);
});
line.onbeforeinput = event => {
  if (event.isComposing || composing) return;
  if (!event.cancelable) return;
  const key = editKey(event.inputType);
  if (key) {
    event.preventDefault();
    send(keyData(key));
  }
};
function editKey(type) {
  if (type === 'insertLineBreak' || type === 'insertParagraph') return 'Enter';
  if (type?.startsWith('delete')) return type.endsWith('Forward') ? 'Delete' : 'Backspace';
}
line.oninput = event => {
  if (event.isComposing || composing) return;
  const key = editKey(event.inputType);
  if (key) {
    resetInput();
    send(keyData(key));
  } else if (event.inputType === 'insertFromComposition' || event.inputType === 'insertCompositionText') {
    resetInput();
  } else {
    commitText(line.value.replace(sentinel, ''));
  }
};
line.onpaste = event => {
  event.preventDefault();
  if (!composing) send(event.clipboardData.getData('text/plain'), true);
};
let attachmentEnter = false;
line.onkeyup = event => {
  if (event.key === 'Enter') attachmentEnter = false;
};
line.onkeydown = event => {
  if (composing || event.isComposing || event.keyCode === 229 || event.metaKey || event.getModifierState('AltGraph')) return;
  const key = event.key;
  if (key === 'Enter') {
    if (!event.repeat) attachmentEnter = !$('pendingFiles').hidden;
    else if (attachmentEnter) {
      event.preventDefault();
      return;
    }
  }
  if (event.ctrlKey && (key.toLowerCase() === 'v' || (key.toLowerCase() === 'c' && selection()))) return;
  if (event.shiftKey && key === 'Insert') return;
  if (!(key in keys) && !(key.length === 1 && (event.ctrlKey || event.altKey))) return;
  event.preventDefault();
  send(keyData(key, event));
};
log.onclick = event => {
  if (!event.target.closest('button') && !selection()) focusInput();
};
$('keyboard').onclick = () => document.activeElement === line ? line.blur() : focusInput();
$('dock').onmousedown = event => { if (event.target.closest('button')) event.preventDefault(); };
for (const id of ['copy', 'editSummary', 'fullscreen', 'latest', 'older']) {
  $(id).onmousedown = event => event.preventDefault();
}
$('keys').onclick = event => {
  const key = event.target.dataset.key;
  if (!key || composing) return;
  if (key === 'Control') control($('interrupt').hidden);
  else send(keyData(key, {shiftKey:event.target.hasAttribute('data-shift')}));
  focusInput();
};
$('send').onclick = () => {
  if (!composing) send(keyData('Enter'));
  focusInput();
};

navigate();
