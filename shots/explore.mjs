import { launch, attach, targets, sleep } from './cdp.mjs';
const product = process.argv[2];
launch(product);
await sleep(12000);
console.log(JSON.stringify(await targets(), null, 1));
const p = await attach();
await p.shot('00-start'); await p.outline('00-start');
const navs = await p.eval(`[...document.querySelectorAll('.sidebar-nav .nav-item, .sidebar .nav-item, nav button')].map(e=>e.innerText.trim().split('\\n')[0])`);
console.log('nav', JSON.stringify(navs));
let i = 1;
for (const n of [...new Set(navs)].filter(Boolean)) { try { await p.click(n, { css: '.nav-item, nav button' }); await sleep(2500); const f = String(i++).padStart(2, '0') + '-' + n.replace(/\W+/g, '_'); await p.shot(f); await p.outline(f); } catch (e) { console.log(n, e.message); } }
process.exit(0);
