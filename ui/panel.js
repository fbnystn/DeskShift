const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const $ = (id) => document.getElementById(id);

let strings = {};
let last = null;
const t = (key, vars = {}) => (strings[key] || key).replace(/\{(\w+)\}/g, (_, k) => vars[k]);

/** Says `text` once through the panel's single live region. */
function announce(text) {
  $('announce').textContent = '';
  // A fresh node change makes screen readers repeat the same text, e.g. a second "Saved".
  requestAnimationFrame(() => { $('announce').textContent = text; });
}

/** Places a gauge mark at `cm` between the desk's lowest and highest position. */
function place(mark, cm, s) {
  mark.hidden = cm == null || Number.isNaN(cm);
  if (!mark.hidden) mark.style.left = `${Math.min(100, Math.max(0, (cm - s.lowest_cm) / (s.highest_cm - s.lowest_cm) * 100))}%`;
}

let heightTimer = null;
function render(s) {
  const before = last;
  last = s;
  if (before) {
    if (s.warning && !before.warning) announce(s.warning);
    if (s.fault && !before.fault) announce(s.fault);
    if (s.ready !== before.ready) announce(s.ready ? t('Connected') : s.status);
    // The height is spoken once the desk has rested for a moment, not on every centimetre of a move.
    if (s.height !== before.height && s.ready && s.countdown == null && !s.fault) {
      clearTimeout(heightTimer);
      heightTimer = setTimeout(() => announce(s.height), 1500);
    }
  }
  $('gauge').hidden = s.height == null;
  place($('mark-now'), parseFloat(s.height), s);
  place($('mark-sit'), s.sitting_cm, s);
  place($('mark-stand'), s.standing_cm, s);
  $('height').textContent = s.countdown != null ? `${s.height ?? '–'} · ${Math.floor(s.countdown / 60)}:${String(s.countdown % 60).padStart(2, '0')}` : (s.height ?? '–');
  $('offline').hidden = s.ready;
  $('forget').hidden = !s.paired;
  $('status').textContent = s.status;
  $('controls').disabled = !s.ready;
  for (const id of ['sit-cm', 'stand-cm']) {
    $(id).min = s.lowest_cm;
    $(id).max = s.highest_cm;
  }
  // Don't overwrite a height the user is typing.
  if (document.activeElement !== $('sit-cm')) $('sit-cm').value = s.sitting_cm != null ? +s.sitting_cm.toFixed(1) : '';
  if (document.activeElement !== $('stand-cm')) $('stand-cm').value = s.standing_cm != null ? +s.standing_cm.toFixed(1) : '';
  $('go-sit').disabled = !s.sitting;
  $('go-stand').disabled = !s.standing;
  $('store-row').hidden = !s.desk_memory && !s.store_on_desk;
  $('store').value = s.store_on_desk ? 'desk' : 'computer';
  renderCopy(s.ready ? s.copy_offer : null);
  $('no-memory').hidden = !(s.ready && s.store_on_desk && !s.desk_memory);
  $('auto').checked = s.auto;
  $('auto-settings').hidden = !s.auto;
  // Don't overwrite a number the user is typing.
  if (document.activeElement !== $('sit-minutes')) $('sit-minutes').value = s.sit_minutes;
  if (document.activeElement !== $('stand-minutes')) $('stand-minutes').value = s.stand_minutes;
  if (document.activeElement !== $('warning-seconds')) $('warning-seconds').value = s.warning_seconds;
  if (document.activeElement !== $('postpone-minutes')) $('postpone-minutes').value = s.postpone_minutes;
  $('postpone-unlimited').checked = s.postpone_unlimited;
  $('sit-label').textContent = t('Sitting: {n} min', { n: '' }).replace(/\s*min$/, '').trim();
  $('stand-label').textContent = t('Standing: {n} min', { n: '' }).replace(/\s*min$/, '').trim();
  $('missing').hidden = !!(s.sitting && s.standing);
  $('notice').hidden = !s.notice;
  $('notice').textContent = s.notice ?? '';
  $('fault').hidden = !s.fault;
  $('fault').textContent = s.fault ?? '';
  $('warning').hidden = !s.warning;
  $('warning-text').textContent = s.warning ?? '';
  $('move-later').hidden = !s.can_postpone;
  $('no-later').hidden = s.can_postpone;
  $('autostart').checked = s.autostart;
  $('ask-autostart').hidden = !s.ask_autostart;
  $('update').hidden = !s.update;
  $('update').textContent = s.update ? t('Download version {version}', { version: s.update }) : '';
  $('next').hidden = s.next_at == null;
  if (s.next_at != null) {
    const time = new Intl.DateTimeFormat(undefined, { hour: 'numeric', minute: '2-digit' }).format(s.next_at * 1000);
    const minutes = Math.max(0, Math.ceil((s.next_at * 1000 - Date.now()) / 60000));
    $('next').textContent = t('Next switch: {target} at {time} (in {minutes} min)', { target: s.next_target, time, minutes });
  }
  fit();
}

/** Asks whether this computer's heights should replace the desk's, showing what would change. */
function renderCopy(offer) {
  const appears = $('copy').hidden && offer;
  $('copy').hidden = !offer;
  if (!offer) return;
  $('copy-title').textContent = t(offer.empty ? 'No heights are saved in the desk yet' : 'The desk and this computer have different heights');
  $('copy-to-desk').textContent = t(offer.empty ? 'Copy heights to the desk' : 'Overwrite heights in the desk');
  $('keep-desk').hidden = offer.empty;
  $('copy-rows').replaceChildren(...offer.rows.map((r) => {
    const row = document.createElement('tr');
    const cell = (tag, text, name) => {
      const el = row.appendChild(document.createElement(tag));
      el.textContent = text;
      el.className = name;
      return el;
    };
    cell('th', r.name, '').scope = 'row';
    cell('td', r.desk ?? t('empty'), 'old');
    cell('td', r.same ? '' : '→', 'arrow').ariaHidden = 'true';
    cell('td', r.computer, r.same ? 'same' : 'new');
    return row;
  }));
  if (appears) announce($('copy-title').textContent);
}

/** Runs a command that saves heights and says so if the desk could not hold them. */
let refusedTimer = null;
async function saveHeights(command, args) {
  const saved = await invoke(command, args);
  $('refused').hidden = saved;
  clearTimeout(refusedTimer);
  if (saved) return saved;
  announce($('refused').textContent);
  refusedTimer = setTimeout(() => { $('refused').hidden = true; }, 10000);
  return saved;
}

function fit() {
  invoke('fit_panel', { height: document.querySelector('main').offsetHeight });
}

/** Saves the switch and the times; `edited` is the field to confirm with a short "Saved". */
async function saveAuto(edited) {
  await invoke('set_auto', {
    enabled: $('auto').checked,
    sitMinutes: Number($('sit-minutes').value) || 45,
    standMinutes: Number($('stand-minutes').value) || 20,
    warningSeconds: Number($('warning-seconds').value) || 60,
    postponeMinutes: Number($('postpone-minutes').value) || 10,
    postponeUnlimited: $('postpone-unlimited').checked,
  });
  if (edited) {
    const saved = $(`${edited.id}-saved`);
    saved.hidden = false;
    clearTimeout(saved.timer);
    saved.timer = setTimeout(() => { saved.hidden = true; }, 2000);
    announce(t('Saved').replace(' ✓', ''));
  }
}

/** Times are saved while typing, once a valid number stands for a moment, not only when the field loses focus. */
function timeField(input) {
  let timer = null;
  input.addEventListener('input', () => {
    clearTimeout(timer);
    const n = Number(input.value);
    if (input.value !== '' && n >= Number(input.min) && n <= Number(input.max)) timer = setTimeout(() => saveAuto(input), 600);
  });
  input.onchange = () => { clearTimeout(timer); saveAuto(input); };
}

/** Up and Down move only while held: the desk halts about a second after the last nudge. */
function holdButton(button, up) {
  let timer = null;
  const end = () => {
    if (timer === null) return;
    clearInterval(timer);
    timer = null;
    invoke('stop');
  };
  button.addEventListener('pointerdown', (e) => {
    // Only the main button: a right click, on a Mac also Ctrl and click, opens a menu.
    if (button.disabled || e.button !== 0 || e.ctrlKey) return;
    button.setPointerCapture(e.pointerId);
    invoke('nudge', { up });
    timer = setInterval(() => invoke('nudge', { up }), 300);
  });
  for (const ev of ['pointerup', 'pointercancel', 'lostpointercapture']) button.addEventListener(ev, end);
  window.addEventListener('blur', end);
  document.addEventListener('visibilitychange', () => { if (document.hidden) end(); });
  // Keyboard and screen reader activation cannot hold, so it moves 1 cm.
  button.addEventListener('click', (e) => { if (e.detail === 0) invoke('move_by', { delta: up ? 100 : -100 }); });
}

async function start() {
  strings = await invoke('strings');
  document.querySelectorAll('[data-t]').forEach((el) => { el.textContent = t(el.dataset.t); });
  $('save-sit').ariaLabel = $('save-sit').title = t('Save current height as {name}', { name: t('Sit') });
  $('save-stand').ariaLabel = $('save-stand').title = t('Save current height as {name}', { name: t('Stand') });
  $('up').title = $('down').title = t('Press and hold');
  $('sit-cm').ariaLabel = t('{name} height in cm', { name: t('Sit') });
  $('stand-cm').ariaLabel = t('{name} height in cm', { name: t('Stand') });

  $('reconnect').onclick = () => invoke('reconnect');
  $('go-sit').onclick = () => invoke('move_to_preset', { which: 'sit' });
  $('go-stand').onclick = () => invoke('move_to_preset', { which: 'stand' });
  $('save-sit').onclick = () => saveHeights('save_preset', { which: 'sit' });
  $('sit-cm').onchange = () => saveHeights('set_preset_cm', { which: 'sit', cm: Number($('sit-cm').value) });
  $('stand-cm').onchange = () => saveHeights('set_preset_cm', { which: 'stand', cm: Number($('stand-cm').value) });
  $('save-stand').onclick = () => saveHeights('save_preset', { which: 'stand' });
  $('store').onchange = () => invoke('set_store_on_desk', { enabled: $('store').value === 'desk' });
  // The question disappears once answered, so the keyboard focus goes back to the choice that raised it.
  $('copy-to-desk').onclick = async () => { if (await saveHeights('copy_to_desk')) $('store').focus(); };
  $('keep-desk').onclick = () => { $('store').focus(); invoke('keep_desk_heights'); };
  $('stop').onclick = () => invoke('stop');
  $('move-now').onclick = () => invoke('move_now');
  $('move-later').onclick = () => invoke('postpone');
  $('update').onclick = () => invoke('open_releases');
  $('quit').onclick = () => invoke('quit');
  // Forgetting needs the button on the desk to undo, so it asks once more.
  let confirmTimer = null;
  $('forget').onclick = () => {
    if (confirmTimer) {
      clearTimeout(confirmTimer);
      confirmTimer = null;
      $('forget').textContent = t('Forget desk');
      invoke('forget_desk');
      return;
    }
    $('forget').textContent = t('Really forget the desk?');
    confirmTimer = setTimeout(() => { confirmTimer = null; $('forget').textContent = t('Forget desk'); }, 3000);
  };
  $('auto').onchange = () => saveAuto();
  $('postpone-unlimited').onchange = () => saveAuto();
  $('autostart').onchange = () => invoke('set_autostart', { enabled: $('autostart').checked });
  for (const [id, enabled] of [['autostart-yes', true], ['autostart-no', false]]) {
    $(id).onclick = () => {
      // The question disappears, so the keyboard focus goes to the switch that replaces it.
      $('autostart').focus();
      invoke('set_autostart', { enabled });
    };
  }
  timeField($('sit-minutes'));
  timeField($('stand-minutes'));
  timeField($('warning-seconds'));
  timeField($('postpone-minutes'));
  holdButton($('up'), true);
  holdButton($('down'), false);

  $('version').textContent = `DeskShift ${await window.__TAURI__.app.getVersion()}`;
  render(await invoke('get_state'));
  // The content can change height without a new state, e.g. on Linux, where a hidden window gets its real width
  // and so its line breaks only once it is shown.
  new ResizeObserver(fit).observe(document.querySelector('main'));
  // It may have opened on a smaller monitor.
  window.addEventListener('focus', fit);
  await listen('state', (e) => render(e.payload));
  // The state changes rarely while the timer runs, so the minutes left are counted down here.
  setInterval(() => { if (last) render(last); }, 60000);
}

start();
