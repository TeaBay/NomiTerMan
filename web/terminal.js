// Only SGR colors and text decoration. Never execute terminal-provided HTML or URLs.
const basic = ['#121b21','#ef777e','#85d998','#f3c575','#8db5fa','#d39ce9','#82d7df','#d9e1eb',
  '#697e89','#ff959c','#a0eab2','#ffdf95','#a1cbff','#ecb7ff','#99e2ed','#fff'];
function color(index) {
  if (index < 16) return basic[index];
  if (index >= 232) {
    const v = 8 + (index - 232) * 10;
    return `rgb(${v},${v},${v})`;
  }
  const c = [0,95,135,175,215,255], i = index-16;
  return `rgb(${c[Math.floor(i/36)]},${c[Math.floor(i/6)%6]},${c[i%6]})`;
}

// The server cursor is a terminal column, not a UTF-16 offset. Only the
// cursor row needs segmentation; the browser lays out the wrapped caret.
const graphemes = new Intl.Segmenter('zh-TW', { granularity: 'grapheme' });
function markCursor(row, column) {
  const walker = document.createTreeWalker(row, NodeFilter.SHOW_TEXT);
  const marker = document.createElement('i');
  marker.className = 'cell-caret';
  for (let text = walker.nextNode(); text; text = walker.nextNode()) {
    for (const {segment, index} of graphemes.segment(text.data)) {
      if (column <= 0) {
        text.splitText(index).before(marker);
        return;
      }
      column -= /[\u1100-\u115f\u2e80-\ua4cf\uac00-\ud7a3\uf900-\ufaff\ufe10-\ufe6f\uff01-\uff60\uffe0-\uffe6\u{20000}-\u{3fffd}\p{Emoji_Presentation}\ufe0f]/u.test(segment) ? 2 : 1;
    }
  }
  if (column > 0) row.append(' '.repeat(column));
  row.append(marker);
}

export function paint(element, lines, { echo, cursorRow, column, lastRow }) {
  const fragment = document.createDocumentFragment();
  let fg, bg, bold, reverse, underline, dim, italic;
  function sgr(parameters) {
    const codes = parameters.split(';').map(Number);
    for (let i=0; i<codes.length; i++) {
      const n=codes[i];
      if (n===0) { fg=bg=''; bold=reverse=underline=dim=italic=false; }
      else if (n===1) bold=true;
      else if (n===2) dim=true;
      else if (n===22) bold=dim=false;
      else if (n===3 || n===23) italic=n===3;
      else if (n===4 || n===24) underline=n===4;
      else if (n===7 || n===27) reverse=n===7;
      else if (n===39) fg='';
      else if (n===49) bg='';
      else if (n===38 || n===48) {
        const mode=codes[++i];
        let value;
        if (mode===5) value=color(codes[++i]);
        else if (mode===2) value=`rgb(${codes[++i]},${codes[++i]},${codes[++i]})`;
        if (n===38) fg=value; else bg=value;
      } else if (n>=30 && n<=37) fg=basic[n-30];
      else if (n>=40 && n<=47) bg=basic[n-40];
      else if (n>=90 && n<=97) fg=basic[n-82];
      else if (n>=100 && n<=107) bg=basic[n-92];
    }
  }
  let row;
  function append(text) {
    if (!text) return;
    if (!(fg || bg || bold || reverse || underline || dim || italic)) return row.append(text);
    const span=document.createElement('span');
    span.textContent=text;
    span.style.color=reverse ? bg || basic[0] : fg || '';
    span.style.backgroundColor=reverse ? fg || basic[7] : bg || '';
    if (bold) span.style.fontWeight='bold';
    if (underline) span.style.textDecoration='underline';
    if (dim) span.style.opacity='0.75';
    if (italic) span.style.fontStyle='italic';
    row.append(span);
  }
  for (let i=0; i<lines.length; i++) {
    row = document.createElement('span');
    if (i > lastRow) row.className = 'padding-row';
    fragment.append(row);
    const line=lines[i];
    let offset=0;
    for (const tag of line.matchAll(/\x1b\[([0-9;:]*)m/g)) {
      append(line.slice(offset,tag.index));
      sgr(tag[1]); offset=tag.index+tag[0].length;
    }
    append(line.slice(offset));
    if (i === cursorRow) {
      markCursor(row, column);
      echo.replaceChildren(row.cloneNode(true));
    }
    if (i) row.prepend('\n');
  }
  element.replaceChildren(fragment);
  if (cursorRow < 0 || cursorRow >= lines.length) echo.replaceChildren();
}
