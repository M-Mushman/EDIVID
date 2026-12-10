// Maquette : écrans, thèmes, quelques gestes pour juger la matière (accordéons, interrupteurs, onglets, menu).
(() => {
  const racine = document.documentElement;
  const lire = (c) => { try { return localStorage.getItem(c); } catch (e) { return null; } };
  const ecrire = (c, v) => { try { localStorage.setItem(c, v); } catch (e) {} };
  const p = new URLSearchParams(location.search);
  const etat = { ecran: p.get('ecran') || lire('mq_ecran') || 'projet', theme: p.get('theme') ?? lire('mq_theme') ?? '', clair: (p.get('clair') ?? lire('mq_clair')) === '1' };
  const menu = document.getElementById('menu-style');
  const appliquer = () => {
    document.body.dataset.ecran = etat.ecran;
    if (etat.theme) racine.dataset.themeId = etat.theme; else delete racine.dataset.themeId;
    if (etat.clair) racine.dataset.theme = 'light'; else delete racine.dataset.theme;
    document.querySelectorAll('[data-ecran-bouton]').forEach((b) => b.setAttribute('aria-pressed', b.dataset.ecranBouton === etat.ecran));
    document.querySelectorAll('[data-theme-bouton]').forEach((b) => b.setAttribute('aria-pressed', b.dataset.themeBouton === etat.theme));
    ecrire('mq_ecran', etat.ecran); ecrire('mq_theme', etat.theme); ecrire('mq_clair', etat.clair ? '1' : '0');
  };
  if (p.get('dock') === 'replie') document.body.dataset.dock = 'replie';
  document.addEventListener('click', (e) => {
    if (menu && !menu.hidden && !e.target.closest('[data-menu]')) menu.hidden = true;
    const a = e.target.closest('[data-action]');
    if (a) {
      const [quoi, valeur = ''] = a.dataset.action.split(':');
      if (quoi === 'ecran') { etat.ecran = valeur; window.scrollTo(0, 0); }
      if (quoi === 'theme') etat.theme = valeur;
      if (quoi === 'clair') etat.clair = !etat.clair;
      if (quoi === 'dock') document.body.dataset.dock = document.body.dataset.dock === 'replie' ? '' : 'replie';
      appliquer(); return;
    }
    const tete = e.target.closest('.acc-head');
    if (tete) { const o = tete.getAttribute('aria-expanded') !== 'true'; tete.setAttribute('aria-expanded', o); tete.closest('.acc').querySelector('.acc-fold').hidden = !o; return; }
    const inter = e.target.closest('.strada-switch');
    if (inter) { const o = inter.getAttribute('aria-checked') !== 'true'; inter.setAttribute('aria-checked', o); inter.firstElementChild.dataset.on = o; return; }
    const onglet = e.target.closest('[role="tab"]');
    if (onglet) { onglet.parentElement.querySelectorAll('[role="tab"]').forEach((t) => t.setAttribute('aria-selected', t === onglet)); return; }
    const bascule = e.target.closest('.btn[aria-pressed]:not([data-ecran-bouton]):not([data-theme-bouton])');
    if (bascule) { bascule.setAttribute('aria-pressed', bascule.getAttribute('aria-pressed') !== 'true'); return; }
    const ouvre = e.target.closest('[data-menu]');
    if (ouvre && menu) {
      const r = ouvre.getBoundingClientRect();
      menu.hidden = false; menu.style.position = 'fixed'; menu.style.left = r.left + 'px'; menu.style.top = (r.bottom + 6) + 'px';
      return;
    }
    const mot = e.target.closest('.ev-mot');
    if (mot) { mot.setAttribute('aria-selected', mot.getAttribute('aria-selected') !== 'true'); return; }
    const phrase = e.target.closest('.ev-phrase');
    if (phrase) { phrase.parentElement.querySelectorAll('.ev-phrase').forEach((x) => x.setAttribute('aria-selected', x === phrase)); }
  });
  document.addEventListener('dblclick', (e) => { if (e.target.closest('.ev-phrase')) { etat.ecran = 'editeur'; appliquer(); } });
  if (p.get('menu') === '1' && menu) requestAnimationFrame(() => document.querySelector('.ev-barre [data-menu]')?.click());
  appliquer();
})();
