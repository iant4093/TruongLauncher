import { launch, attach, targets, sleep } from './cdp.mjs';
launch('TruongPaper');
const p = await attach();
await p.waitText('Photo storage'); await sleep(15000);
await p.click('Creator', { css: '.nav-item' }); await sleep(2000); await p.shot('creator-home');
for (const [i, name] of ['Blue hour', 'Orbit', 'Afterglow'].entries()) {
  await p.click(name, { css: 'button,a' }); await sleep(5000); await p.shot('editor-' + i); await p.outline('editor-' + i);
  await p.key('s', 'KeyS', 83, 2); await sleep(2500);
  if (i < 2) { await p.click('Library', { css: '.nav-item', optional: true }); await sleep(1500); await p.outline('after-' + i); await p.shot('after-' + i); await p.click('Creator', { css: '.nav-item', optional: true }); await sleep(2000); }
}
await p.click('Effects', { css: 'button,[role=tab]', optional: true, timeout: 2000 }); await sleep(800); await p.shot('editor-effects');
await p.click('Library', { css: '.nav-item', optional: true }); await sleep(2500); await p.shot('library'); await p.outline('library');
await p.click('css=.wallpaper-card .icon-button, .card .icon-button', { optional: true, nth: 1, timeout: 2000 }); await sleep(1500); await p.shot('details');
await p.key('Escape', 'Escape', 27); await sleep(500);
await p.click('Photography', { css: '.nav-item' }); await sleep(2000);
for (let i = 0; i < 6; i++) { await p.shot('photography-' + i); await p.click('Next photo', { css: 'button', optional: true }); await sleep(6000); }
await p.click('Album catalog', { css: 'button', optional: true }); await sleep(5000); await p.shot('albums'); await p.outline('albums');
await p.key('Escape', 'Escape', 27);
await p.click('Workshop', { css: '.nav-item' }); await sleep(3000);
await p.click('css=input[type=search], input[placeholder*=Workshop]'); await p.type('mountain'); await p.key('Enter', 'Enter', 13); await sleep(15000); await p.shot('workshop');
await p.click('Displays', { css: '.nav-item' }); await sleep(1500); await p.shot('displays');
console.log(JSON.stringify(await targets()));
try { const t = await attach((x) => /tray/i.test(x.url), 9222, 5000); await t.size(360, 480, 2); await sleep(1000); await t.shot('mini'); } catch (e) { console.log(e.message); }
process.exit(0);
