import { attach, sleep } from './cdp.mjs';
import { spawn } from 'node:child_process';
const S = 'https://iantruongphotography.com';
spawn('C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe', ['--headless=new', '--remote-debugging-port=9222', '--remote-allow-origins=*', '--user-data-dir=C:\\prof', '--no-first-run', '--enable-unsafe-swiftshader', '--window-size=1600,1000', S + '/'], { detached: true, stdio: 'ignore' }).unref();
const p = await attach();
const desk = () => p.size(1600, 1000, 2), go = async (u, ms = 7000) => { await p.send('Page.navigate', { url: S + u }); await sleep(ms); };
const to = async (h, off) => { await p.eval(`(()=>{const e=[...document.querySelectorAll('h1,h2,h3')].find(x=>x.innerText.trim().toLowerCase()===${JSON.stringify(h.toLowerCase())}); if(e) window.scrollTo({top:e.getBoundingClientRect().top+scrollY-${off},behavior:'instant'}); return !!e})()`).then((r) => console.log(h, r)); await sleep(5000); };
await desk(); await go('/explore/immersive-gallery', 20000);
for (const b of ['EXPLORE ALONE', 'BEGIN WALK-THROUGH']) { await p.click(b, { css: 'button', optional: true, timeout: 90000 }); await sleep(1500); }
await sleep(30000); await p.shot('museum-0');
const w = async (ms) => { await p.send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'w', code: 'KeyW', windowsVirtualKeyCode: 87 }); await sleep(ms); await p.send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'w', code: 'KeyW', windowsVirtualKeyCode: 87 }); await sleep(8000); };
for (let i = 1; i < 4; i++) { await w(2500); await p.shot('museum-' + i); }
process.exit(0);
