import { launch, attach, installed, targets, sleep, OUT } from './cdp.mjs';
import { execFileSync, execSync } from 'node:child_process';
import { mkdirSync, readdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
const dir = installed('TruongClips').dir;
const find = (d, n) => { for (const e of readdirSync(d, { withFileTypes: true })) { const f = join(d, e.name); if (e.isDirectory()) { const r = find(f, n); if (r) return r; } else if (e.name.toLowerCase().startsWith(n) && e.name.endsWith('.exe')) return f; } };
const ff = find(dir, 'ffmpeg'); console.log('ffmpeg', ff);
// Blender Studio open films (CC BY), cut into short clips.
const src = [['sintel', 'https://download.blender.org/durian/trailer/sintel_trailer-1080p.mp4'], ['bunny', 'https://download.blender.org/peach/trailer/trailer_1080p.ogg']];
for (const d of ['Sintel', 'Big Buck Bunny']) mkdirSync('D:\\Clips\\' + d, { recursive: true });
const got = {};
for (const [n, u] of src) { try { execSync(`curl -fsSL --max-time 90 -o ${n}.src "${u}"`); got[n] = 1; } catch (e) { console.log('no', n); } }
const cuts = [['sintel', 'Sintel\\The climb', 12, 9], ['sintel', 'Sintel\\Market chase', 22, 8], ['sintel', 'Sintel\\Dragon', 33, 10], ['sintel', 'Sintel\\Snow', 4, 8], ['bunny', 'Big Buck Bunny\\Meadow', 3, 9], ['bunny', 'Big Buck Bunny\\Butterfly', 12, 8], ['bunny', 'Big Buck Bunny\\Revenge', 21, 9]];
for (const [n, name, ss, t] of cuts) if (got[n]) try { execFileSync(ff, ['-v', 'error', '-y', '-ss', String(ss), '-i', `${n}.src`, '-t', String(t), '-c:v', 'libx264', '-preset', 'veryfast', '-pix_fmt', 'yuv420p', '-c:a', 'aac', `D:\\Clips\\${name}.mp4`]); } catch (e) { console.log(name, e.message.slice(0, 300)); }

launch('TruongClips');
const p = await attach();
await p.waitText('Recorder'); await sleep(6000);
const inv = (c, a = {}) => p.eval(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(c)}, ${JSON.stringify(a)}).then(r=>JSON.stringify(r)).catch(e=>'ERR '+JSON.stringify(e))`);
const cfg = await inv('get_config'); console.log(String(cfg).slice(0, 3000));
for (const d of ['Big Buck Bunny', 'Sintel']) console.log('import', await inv('import_folder', { folderPath: 'D:\\Clips\\' + d }));
await sleep(5000);
const clips = JSON.parse(await inv('list_clips', {})); console.log(clips.map((c) => c.game_name + ' | ' + c.title + ' | ' + c.file_path).join('\n'));
const byName = (n) => clips.find((c) => c.file_path.includes(n));
for (const c of clips) await inv('rename_clip', { clipId: c.id, title: c.file_path.split('\\').pop().replace('.mp4', '') });
await inv('toggle_favorite', { clipId: byName('Dragon').id });
const col = JSON.parse(await inv('create_collection', { name: 'Best chases' })); for (const n of ['Market chase', 'Butterfly']) await inv('add_clip_to_collection', { collectionId: col.id, clipId: byName(n).id });
await p.eval('location.reload()'); await sleep(12000);
await p.click('Clips', { css: '.nav-item' }); await sleep(8000); await p.shot('library'); await p.outline('library');
await p.click('Edit Dragon', { css: 'button', optional: true }); await sleep(10000); await p.shot('editor'); await p.outline('editor');
await p.eval(`(()=>{const e=[...document.querySelectorAll('strong')].find(x=>/Crop/.test(x.textContent)); e&&e.scrollIntoView({block:'center'})})()`); await sleep(800); await p.shot('editor-crop');
await p.click('9:16', { css: 'button,[role=radio],label', optional: true, timeout: 2500 }); await sleep(2500); await p.shot('editor-vertical');
await p.click('Clips', { css: '.nav-item', optional: true }); await sleep(2500);
await p.click('Quick Share Market chase', { css: 'button', optional: true }); await sleep(4000); await p.shot('share'); await p.outline('share');
await p.key('Escape', 'Escape', 27);
await p.click('Best chases', { css: '.nav-item', optional: true }); await sleep(2500); await p.shot('collection');
await p.click('Recorder', { css: '.nav-item' }); await sleep(60000); await p.shot('recorder');
await p.click('Settings', { css: '.nav-item' }); await sleep(1000);
for (const t of ['Commands', 'Audio & camera', 'Capture', 'Storage']) { await p.click(t, { css: 'button,[role=tab]', optional: true }); await sleep(1200); await p.shot('settings-' + t.split(' ')[0]); await p.outline('settings-' + t.split(' ')[0]); }
process.exit(0);
