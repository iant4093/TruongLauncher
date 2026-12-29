import { execSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { launch, attach, targets, sleep } from './cdp.mjs';
// Two apps one release behind, so Updates has something to show.
for (const [n, v] of JSON.parse(readFileSync('shots/older.json'))) { execSync(`curl -fsSL -o ${n}.exe https://github.com/iant4093/${n}/releases/download/${v}/${n}-Windows-Setup.exe`); execSync(`start /wait ${n}.exe /S`, { shell: 'cmd.exe' }); console.log('older', n, v); }
launch('TruongLauncher');
const p = await attach();
await p.waitText('Not installed', 60000); await sleep(3000);
await p.outline('start');
// Install three more apps from the launcher itself, watching one download.
const card = (name) => `css=[data-testid=app-${name.toLowerCase()}] .button-primary`;
await p.click(card('TruongPaper')); await p.click(card('TruongChat')); await p.click(card('TruongCode'));
await sleep(1500); await p.eval(`document.querySelectorAll('*').forEach(e=>{if(e.scrollTop)e.scrollTop=0})`); await sleep(400); await p.shot('installing');
for (let i = 0; i < 80; i++) { await sleep(3000); const n = await p.eval(`document.querySelectorAll('.app-progress').length`); if (!n) break; }
await sleep(6000); await p.eval(`document.querySelectorAll('*').forEach(e=>{if(e.scrollTop)e.scrollTop=0})`); await sleep(400); await p.outline('installed'); await p.shot('apps');
await p.eval(`document.querySelector('[data-testid=app-truongchat]').scrollIntoView({block:'end'})`); await p.shot('apps-lower');
await p.eval(`document.querySelector('[data-testid=app-photography]').scrollIntoView({block:'end'})`); await p.shot('apps-iphone');
await p.click('Updates', { css: '.nav-item' }); await sleep(1500);
await p.outline('updates'); await p.shot('updates-plain');
await p.eval(`document.querySelectorAll('.app-select').forEach((e,i)=>{ if(i<2 && !e.checked) e.click(); })`); await sleep(500); await p.shot('updates');
await p.click('Apps', { css: '.nav-item' }); await p.click('Uninstall TruongPaper', { css: 'button' }); await sleep(600); await p.shot('uninstall');
await p.click('Cancel');
await p.click('Settings', { css: '.nav-item' }); await sleep(800); await p.shot('settings');
await p.click('Ocean', { css: 'button,label,[role=radio]', optional: true }); await sleep(800); await p.shot('settings-ocean');
await p.click('Apps', { css: '.nav-item' }); await sleep(1500); await p.eval(`document.querySelectorAll('*').forEach(e=>{if(e.scrollTop)e.scrollTop=0})`); await p.shot('theme-ocean');
await p.click('Default', { css: 'button,label,[role=radio]', optional: true });
console.log(JSON.stringify(await targets()));
try { const t = await attach((x) => /tray/i.test(x.url), 9222, 5000); await t.size(400, 480, 2); await sleep(1000); await t.shot('mini'); await t.outline('mini'); } catch (e) { console.log(e.message); }
process.exit(0);
