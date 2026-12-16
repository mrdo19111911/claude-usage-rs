// A tidy page (docs/specs/clean-page.md): an account's problem as a short label in plain
// words, its one sentence on a click, or what to do at once when only the user can fix it
// (the raw text stays in Diagnostics); the Settings card behind the top bar's ⚙ button.
// Parts: errorLabel, errBadge, errOpen, the click handling.

// Accounts whose sentence is open: kept across the page's redraws, forgotten on reload.
const errOpen = new Set();

// The raw error, said in plain words: { label, say, signIn, steps, todo }. `todo`: it does not
// go away until the user does something. `renewing`: SCAS is having Claude Code renew its
// sign-in right now (docs/specs/cli-renew.md), so old figures need nothing from the user yet.
function errorLabel(raw, renewing) {
  const t = String(raw || '').toLowerCase();
  if (t.includes('429') || t.includes('slow down')) {
    const m = t.match(/(\d+)\s*min/);
    const when = m ? `in ${m[1]} min` : 'in a few minutes';
    return { label: '⏳ Paused for a while', say: `Anthropic asked us to check less often. The figures shown stay as they were; the next check is ${when}.` };
  }
  if (t.includes('/login') || t.includes('refresh token')) {
    return { label: '⚠ Sign in again', todo: true, signIn: true, say: "This account's sign-in has ended. Sign in once more to keep seeing its usage and switching to it." };
  }
  if (t.includes('renews') || t.includes('token expired')) {
    if (renewing) return { label: '⏳ Updating the figures…', say: 'Claude Code is renewing its sign-in in the background. It sends "hi", which also starts the 5-hour window.' };
    return { label: '⏳ Old figures: open Claude Code to update', todo: true,
      steps: ['Open Claude Code in a terminal (type claude) or in VS Code.', 'Send any message, for example "hi".', 'This card updates by itself within about 2 minutes.'],
      say: 'No need to sign in again. The Code tab in Claude Desktop does not count: it has its own sign-in.' };
  }
  if (/http 5\d\d|\(5\d\d\)/.test(t)) {
    return { label: '⚠ Anthropic is busy', say: "Anthropic's servers had a problem. It tries again by itself." };
  }
  if (/dns|connect|timed out|network|resolve/.test(t)) {
    return { label: '⚠ No connection', say: "Couldn't reach Anthropic. Check the internet connection; it tries again by itself." };
  }
  return { label: "⚠ Can't check now", say: "Couldn't check this account just now. It tries again by itself; details under Settings → Advanced → Diagnostics." };
}

// The label, and under it what to do; one that goes away by itself is a button, its sentence
// hidden until clicked.
function errBadge(a) {
  if (!a || !a.error) return '';
  const e = errorLabel(a.error, a.renewing), open = errOpen.has(a.id);
  const wait = e.label.startsWith('⏳') ? ' calm' : '';
  const signIn = e.signIn ? ` <button class="btn primary" data-signin="${esc(a.email || '')}">Sign in</button>` : '';
  const steps = e.steps ? `<ol>${e.steps.map(s => `<li>${esc(s)}</li>`).join('')}</ol>` : '';
  if (e.todo) return `<div class="errbox"><span class="err-pill todo${wait}">${e.label}</span><div class="err-say note">${steps}${esc(e.say)}${signIn}</div></div>`;
  return `<div class="errbox"><button class="err-pill${wait}" data-errmore="${esc(a.id)}" aria-expanded="${open}">${e.label}</button>
    <div class="err-say note"${open ? '' : ' hidden'}>${esc(e.say)}${signIn}</div></div>`;
}

document.addEventListener('click', ev => {
  const pill = ev.target.closest('[data-errmore]');
  if (pill) {
    const id = pill.dataset.errmore, open = !errOpen.has(id);
    open ? errOpen.add(id) : errOpen.delete(id);
    pill.setAttribute('aria-expanded', open);
    pill.nextElementSibling.hidden = !open;
    return;
  }
  const btn = ev.target.closest('#settingsBtn');
  if (!btn) return;
  const card = document.querySelector('#settingsCard'), open = card.hidden;
  card.hidden = !open;
  btn.setAttribute('aria-expanded', open);
  if (open) card.scrollIntoView({ behavior: 'smooth', block: 'start' });
});
