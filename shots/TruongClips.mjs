import { launch, attach, installed, targets, sleep, OUT } from './cdp.mjs';
import { execFileSync, execSync } from 'node:child_process';
import { mkdirSync, readdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
const dir = installed('TruongClips').dir;
const find = (d, n) => { for (const e of readdirSync(d, { withFileTypes: true })) { const f = join(d, e.name); if (e.isDirectory()) { const r = find(f, n); if (r) return r; } else if (e.name.toLowerCase().startsWith(n) && e.name.endsWith('.exe')) return f; } };
const ff = find(dir, 'ffmpeg'); console.log('ffmpeg', ff);
// Blender Studio open films (CC BY), cut into short clips.
const src = [['sintel', 'https://download.blender.org/durian/trailer/sintel_trailer-1080p.mp4'], ['bunny', 'https://download.blender.org/peach/trailer/trailer_1080p.ogg'], ['steel', 'https://download.blender.org/mango/download.blender.org/demo/movies/ToS/ToS-4k-1920.mov']];
mkdirSync('D:\\Videos\\Clips', { recursive: true });
const got = {};
for (const [n, u] of src) { try { execSync(`curl -fsSL --max-time 90 -o ${n}.src "${u}"`); got[n] = 1; } catch (e) { console.log('no', n); } }
const cuts = [['sintel', 'Sintel - the climb', 12, 9], ['sintel', 'Sintel - market chase', 22, 8], ['sintel', 'Sintel - dragon', 33, 10], ['sintel', 'Sintel - snow', 4, 8], ['bunny', 'Big Buck Bunny - meadow', 3, 9], ['bunny', 'Big Buck Bunny - butterfly', 12, 8], ['bunny', 'Big Buck Bunny - revenge', 21, 9], ['steel', 'Tears of Steel - bridge', 25, 10], ['steel', 'Tears of Steel - lab', 150, 12]];
for (const [n, name, ss, t] of cuts) if (got[n]) try { execFileSync(ff, ['-v', 'error', '-y', '-ss', String(ss), '-i', `${n}.src`, '-t', String(t), '-c:v', 'libx264', '-preset', 'veryfast', '-pix_fmt', 'yuv420p', '-c:a', 'aac', `D:\\Videos\\Clips\\${name}.mp4`]); } catch (e) { console.log(name, e.message.slice(0, 300)); }
console.log(readdirSync('D:\\Videos\\Clips'));
launch('TruongClips');
const p = await attach();
await p.waitText('Recorder'); await sleep(6000);
const inv = (c, a = {}) => p.eval(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(c)}, ${JSON.stringify(a)}).then(r=>JSON.stringify(r)).catch(e=>'ERR '+JSON.stringify(e))`);
const cfg = await inv('get_config'); console.log(String(cfg).slice(0, 3000));
try { const c = JSON.parse(cfg); c.output_dir = 'D:\\Videos\\Clips'; console.log('cfg', (await inv('update_config', { config: c })).slice(0, 200), (await inv('update_config', { newConfig: c })).slice(0, 200)); } catch (e) { console.log(e.message); }
console.log('import', await inv('import_folder', { folderPath: 'D:\\Videos\\Clips' }));
await sleep(9000);
const clips = JSON.parse(await inv('list_clips', {}).then((x) => (x.startsWith('ERR') ? (console.log(x), '[]') : x)));
console.log('clips', JSON.stringify(clips).slice(0, 1500));
await p.click('Recorder', { css: '.nav-item' }); await sleep(1500);
await p.click('Clips', { css: '.nav-item' }); await sleep(6000); await p.shot('library'); await p.outline('library');
await p.click('css=[class*=clip-card] img, [class*=clip-card] video, .clip-thumb', { optional: true, count: 2 }); await sleep(9000); await p.shot('editor'); await p.outline('editor');
await p.click('Crop & Framing', { css: 'button,[role=tab],summary', optional: true, timeout: 2500 }); await sleep(1500); await p.shot('editor-crop'); await p.outline('editor-crop');
await p.click('Clips', { css: '.nav-item', optional: true }); await sleep(2500);
await p.click('Quick Share', { css: 'button', optional: true }); await sleep(2500); await p.shot('share'); await p.outline('share');
await p.key('Escape', 'Escape', 27);
await p.click('Recorder', { css: '.nav-item' }); await sleep(3000); await p.shot('recorder');
await p.click('Settings', { css: '.nav-item' }); await sleep(1000);
for (const t of ['Commands', 'Audio & camera', 'Capture', 'Storage']) { await p.click(t, { css: 'button,[role=tab]', optional: true }); await sleep(1200); await p.shot('settings-' + t.split(' ')[0]); await p.outline('settings-' + t.split(' ')[0]); }
process.exit(0);
