import { attach, sleep } from './cdp.mjs';
import { spawn } from 'node:child_process';
const S = 'https://iantruongphotography.com';
spawn('/Applications/Google Chrome.app/Contents/MacOS/Google Chrome', ['--headless=new', '--remote-debugging-port=9222', '--remote-allow-origins=*', '--user-data-dir=/tmp/prof', '--no-first-run', '--use-angle=metal', '--enable-unsafe-swiftshader', '--window-size=1600,1000', S + '/'], { detached: true, stdio: 'ignore' }).unref();
const p = await attach();
const desk = () => p.size(1600, 1000, 2), go = async (u, ms = 7000) => { await p.send('Page.navigate', { url: S + u }); await sleep(ms); };
const to = async (h, off) => { await p.eval(`(()=>{const e=[...document.querySelectorAll('h1,h2,h3')].find(x=>x.innerText.trim().toLowerCase()===${JSON.stringify(h.toLowerCase())}); if(e) window.scrollTo({top:e.getBoundingClientRect().top+scrollY-${off},behavior:'instant'}); return !!e})()`).then((r) => console.log(h, r)); await sleep(5000); };
await desk(); await go('/', 9000); await p.shot('home');
// The album of the earlier picture.
let album = null;
for (let i = 0; i < 40 && !album; i++) { album = await p.eval(`[...document.querySelectorAll('a[href*="/album/"]')].find(a=>/Smith Rock and Black Butte/i.test(a.innerText+a.getAttribute('aria-label')))?.getAttribute('href') ?? null`); if (!album) { await p.eval('window.scrollBy(0,900)'); await sleep(500); } }
console.log('album', album);
if (!album) { await go('/search?q=Smith%20Rock', 7000); await p.shot('search'); album = await p.eval(`[...document.querySelectorAll('a[href*="/album/"]')].find(a=>/Smith Rock/i.test(a.innerText))?.getAttribute('href') ?? null`); console.log('album2', album); }
if (album) { await go(album, 10000); await p.shot('album'); }
await go('/explore', 7000); await p.shot('explore'); console.log(await p.eval(`[...document.querySelectorAll('main a')].map(a=>a.getAttribute('href')).join(' ')`));
await go('/explore/colors', 9000); await p.click('Blue', { css: 'button', optional: true }); await sleep(6000); await to('Choose a color', 110); await p.shot('explore-colors');
await go('/stats', 10000); await to('Shooting Calendar', 110); await p.shot('stats-calendar');
await go('/editor', 9000); await p.shot('editor');
await go('/apps', 8000); await p.shot('apps');
await go('/explore/immersive-gallery', 12000); await p.shot('gallery-start');
for (const b of ['Begin walk-through', 'Continue exploring', 'Enter']) if (await p.click(b, { css: 'button', optional: true, timeout: 5000 })) break;
await sleep(25000); await p.shot('immersive-gallery');
const phone = async (u, n, act) => { await p.send('Emulation.setDeviceMetricsOverride', { width: 390, height: 844, deviceScaleFactor: 2, mobile: true }); await go(u, 9000); if (act) await act(); await p.shot(n); };
await phone('/', 'm-home'); if (album) await phone(album, 'm-album'); await phone('/explore/colors', 'm-colors');
process.exit(0);
