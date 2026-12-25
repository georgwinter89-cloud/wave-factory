// Pictures the wave changed: before and after side by side, and one alone in its full size over the view.
'use strict';

// One side of a change. Its size in pixels is known when it is there, and it is fetched only when it comes into view: the
// address must come after the word that says so.
function pictureOf(label, p, name) {
  const size = WB.fileSize(p.bytes || 0), says = WB.el('figcaption', {}, WB.t(label) + ' · ' + size);
  // Of a picture that Git keeps elsewhere there is only its size.
  if (!p.url) return WB.el('figure', {}, WB.el('div', { class: 'path sub' }, WB.t(p.why === 'lfs' ? 'changes.picture.elsewhere' : 'changes.picture.too_large')), says);
  const button = WB.el('button', { class: 'look', title: WB.t('changes.picture.whole'), onclick: () => showPicture(p.url, name, button) });
  // Without a word in its place a slow picture looks like an empty one.
  const wait = WB.el('span', { class: 'path sub' }, WB.t('panel.loading'));
  button.append(wait, WB.el('img', {
    loading: 'lazy', decoding: 'async', alt: name, src: p.url,
    onload: ({ target: { naturalWidth: w, naturalHeight: h } }) => {
      button.className = 'look there';
      wait.remove();
      // A drawing can come without a size of its own.
      if (w && h) says.textContent = [WB.t(label), WB.t('changes.picture.pixels', { w, h }), size].join(' · ');
    },
    onerror: () => button.replaceWith(WB.el('div', { class: 'path sub' }, WB.t('changes.picture.broken'))),
  }));
  return WB.el('figure', {}, button, says);
}

// The pictures of a change, `{ before, after }`, or nothing where it has none.
WB.pictures = function (picture, path) {
  if (!picture || (!picture.before && !picture.after)) return null;
  const { before, after } = picture, name = fileName(path);
  return WB.el('div', { class: 'pictures' },
    before ? pictureOf(after ? 'changes.picture.before' : 'changes.picture.deleted', before, name) : null,
    after ? pictureOf(before ? 'changes.picture.after' : 'changes.picture.new', after, name) : null);
};

// ---- in full size ----
let pictureFrom = null;

const pictureIsOpen = () => !$('picture').classList.contains('hidden');

// `from`: the button that opened it, which gets the keyboard back.
function showPicture(url, name, from) {
  pictureFrom = from;
  $('picture').replaceChildren(WB.el('button', { class: 'whole', title: WB.t('large.close'), 'aria-label': name + ' – ' + WB.t('large.close') }, WB.el('img', { alt: name, src: url })));
  $('picture').classList.remove('hidden');
  // Nothing behind it can be reached until it is closed.
  $('large-sheet').inert = true;
  $('picture').children[0].focus();
}

function closePicture() {
  if (!pictureIsOpen()) return;
  $('picture').classList.add('hidden');
  $('picture').replaceChildren();
  $('large-sheet').inert = false;
  // The list may have been drawn anew meanwhile, and the button with it.
  ($('large-body').contains(pictureFrom) ? pictureFrom : $('large-sheet')).focus({ preventScroll: true });
  pictureFrom = null;
}
