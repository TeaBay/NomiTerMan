const maxFiles = 8, maxMiB = 25;
const raster = new Map([
  ['image/jpeg', /^\xff\xd8\xff/],
  ['image/png', /^\x89PNG\r\n\x1a\n/],
  ['image/gif', /^GIF8[79]a/],
  ['image/webp', /^RIFF....WEBP/s],
  ['image/avif', /^....ftypavi[fs]/s],
]);

function size(bytes) {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KiB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MiB`;
}

function element(tag, text = '', className = '') {
  const node = document.createElement(tag);
  if (tag === 'button') node.type = 'button';
  if (text) node.textContent = text;
  if (className) node.className = className;
  return node;
}

export function attachments({ button, tray, translate, feedback, changed }) {
  const items = [];
  let selected = null, busy = false;
  tray.classList.add('attachments');
  tray.hidden = true;
  tray.setAttribute('role', 'group');
  tray.setAttribute('aria-live', 'polite');
  button.setAttribute('aria-haspopup', 'dialog');

  const dialog = element('dialog', '', 'attach-dialog');
  const title = element('h2'), info = element('p');
  const close = element('button', '×', 'attach-close');
  const menu = element('div', '', 'attach-menu');
  const photo = element('img');
  photo.alt = '';
  const remove = element('button', '', 'attach-delete');
  dialog.setAttribute('closedby', 'any');
  dialog.append(close, title, info, menu, photo, remove);
  document.body.append(dialog);
  close.onclick = () => dialog.close();
  dialog.onclose = () => {
    if (dialog.open) return;
    selected = null;
    photo.removeAttribute('src');
    title.textContent = info.textContent = dialog.ariaLabel = '';
  };
  button.onclick = () => show(null);
  remove.onclick = () => discard(selected);

  function choice(zh, en, source) {
    const input = element('input'), pick = element('button');
    input.type = 'file';
    input.hidden = true;
    input.multiple = source !== 'camera';
    if (source !== 'files') input.accept = 'image/*';
    if (source === 'camera') input.setAttribute('capture', 'environment');
    pick.onclick = () => input.click();
    input.onchange = () => {
      if (dialog.open && !selected) {
        dialog.close();
        add(input.files);
      }
      input.value = '';
    };
    menu.append(pick, input);
    return { pick, zh, en };
  }
  const choices = [
    choice('選擇檔案', 'Choose files', 'files'),
    choice('從相簿選取', 'Photo library', 'gallery'),
    choice('拍照', 'Take photo', 'camera'),
  ];

  function show(item) {
    selected = item;
    menu.hidden = !!item;
    choices[0].pick.autofocus = !item;
    remove.hidden = !item;
    dialog.classList.toggle('attach-preview', !!item);
    refresh();
    showPhoto();
    dialog.showModal();
  }

  function showPhoto() {
    photo.hidden = !selected || selected.thumb.hidden;
    if (!photo.hidden) photo.src = selected.url;
  }

  function refresh() {
    const label = translate('新增附件', 'Add attachments');
    button.title = button.ariaLabel = label;
    tray.ariaLabel = translate('附件', 'Attachments');
    close.title = close.ariaLabel = translate('關閉', 'Close');
    remove.textContent = translate('移除附件', 'Remove attachment');
    for (const { pick, zh, en } of choices) pick.textContent = translate(zh, en);
    for (const { file, inspect, name, type, drop } of items) {
      name.textContent = file.name || translate('未命名', 'Unnamed');
      type.textContent = file.type || translate('檔案', 'File');
      inspect.title = `${name.textContent} · ${size(file.size)} · ${type.textContent}`;
      drop.title = drop.ariaLabel = translate(`移除 ${name.textContent}`, `Remove ${name.textContent}`);
    }
    title.textContent = dialog.ariaLabel = selected ? selected.name.textContent : label;
    info.textContent = selected ? `${size(selected.file.size)} · ${selected.type.textContent}` : translate(
      `最多 ${maxFiles} 個檔案，每個 ${maxMiB} MiB。送出時才會上傳。`,
      `Up to ${maxFiles} files, ${maxMiB} MiB each. Nothing uploads until you send.`);
  }

  async function thumbnail(item) {
    const { file, thumb } = item;
    const signature = raster.get(file.type);
    if (!signature) return;
    let header;
    try {
      header = await file.slice(0, 12).arrayBuffer();
    } catch {
      return; // The file may no longer be readable. Keep its metadata visible.
    }
    if (!items.includes(item) || !signature.test(String.fromCharCode(...new Uint8Array(header)))) return;
    thumb.onload = () => {
      thumb.hidden = false;
      if (selected === item) showPhoto();
    };
    thumb.onerror = () => release(item);
    thumb.src = item.url = URL.createObjectURL(file);
  }

  function release(item) {
    if (!item.url) return;
    URL.revokeObjectURL(item.url);
    item.url = null;
    item.thumb.removeAttribute('src');
  }

  function card(file) {
    const row = element('div', '', 'attach-card');
    const inspect = element('button', '', 'attach-inspect');
    const drop = element('button', '×', 'attach-drop');
    const name = element('bdi'), type = element('span'), detail = element('small');
    const thumb = element('img');
    thumb.alt = '';
    thumb.draggable = false;
    thumb.hidden = true;
    detail.append(size(file.size), ' · ', type);
    inspect.append(thumb, name, detail);
    inspect.setAttribute('aria-haspopup', 'dialog');
    row.append(inspect, drop);
    const item = { file, row, inspect, thumb, name, type, drop };
    inspect.onclick = () => show(item);
    drop.onclick = () => discard(item);
    return item;
  }

  function update() {
    tray.hidden = !items.length;
    refresh();
    changed();
  }

  function discard(item) {
    if (dialog.open) dialog.close();
    const index = items.indexOf(item);
    items.splice(index, 1);
    release(item);
    item.row.remove();
    update();
    (items[index]?.drop || items.at(-1)?.drop || button).focus();
  }

  function add(files) {
    if (busy) return feedback('正在上傳，請稍後再加入附件。', 'Wait for the upload to finish before adding files.');
    const before = items.length;
    let tooLarge = false, full = false;
    for (const file of files) {
      if (items.length === maxFiles) { full = true; break; }
      if (file.size > maxMiB * 1024 * 1024) { tooLarge = true; continue; }
      const item = card(file);
      items.push(item);
      tray.append(item.row);
      thumbnail(item);
    }
    if (items.length !== before) {
      update();
      tray.scrollLeft = tray.scrollWidth;
    }
    if (full || tooLarge) feedback(
      (tooLarge ? `已略過超過 ${maxMiB} MiB 的檔案。` : '') + (full ? `最多可加入 ${maxFiles} 個檔案。` : ''),
      (tooLarge ? `Skipped files over ${maxMiB} MiB.` : '') + (full ? ` Maximum ${maxFiles} files.` : ''));
  }

  function clear() {
    dialog.close();
    if (!items.length) return;
    for (const item of items) release(item);
    items.length = 0;
    tray.replaceChildren();
    update();
  }

  function setBusy(value) {
    busy = button.disabled = value;
    if (busy) dialog.close();
    for (const item of items) item.drop.disabled = item.inspect.disabled = busy;
  }

  refresh();
  return { add, clear, get files() { return items.map(item => item.file); }, setBusy, refresh };
}
