import { launch, attach, installed, targets, sleep } from './cdp.mjs';
import { execFileSync, execSync, spawn } from 'node:child_process';
import { mkdirSync, readdirSync, writeFileSync, copyFileSync, rmSync } from 'node:fs';
import { join } from 'node:path';
const dir = installed('TruongSync').dir;
const find = (d, n) => { for (const e of readdirSync(d, { withFileTypes: true })) { const f = join(d, e.name); if (e.isDirectory()) { const r = find(f, n); if (r) return r; } else if (e.name.toLowerCase().startsWith(n) && e.name.endsWith('.exe')) return f; } };
const exif = find(dir, 'exiftool'), rclone = find(dir, 'rclone'); console.log(exif, rclone);
// The runner's spare removable disk is the camera card first, and the backup drive after the import.
const media = execSync('git ls-files').toString().split('\n').filter((x) => /\.(jpe?g|png|webp|mp4|mov|heic|tiff?)$/i.test(x));
mkdirSync('C:\\sample', { recursive: true }); for (const n of ['landscape', 'flower', 'hero-video']) copyFileSync(`shots\\media\\${n}.jpg`, `C:\\sample\\${n}.jpg`);
for (const m of media) rmSync(m, { force: true });
execSync('label D: EOS_DIGITAL');
mkdirSync('D:\\DCIM\\100EOSR7', { recursive: true }); mkdirSync('C:\\Photos', { recursive: true }); mkdirSync('C:\\GPS Tracks', { recursive: true });
const src = ['landscape', 'flower', 'hero-video'].map((n) => `C:\\sample\\${n}.jpg`);
// Rim walk at Crater Lake, a public trail, as a sample track.
const start = Date.UTC(2026, 9, 17, 16, 0, 0); const pts = [];
for (let i = 0; i <= 240; i++) { const a = i / 240; pts.push([42.9115 + 0.0205 * a + 0.0022 * Math.sin(a * 19), -122.1455 - 0.0190 * a + 0.0025 * Math.cos(a * 15), 2160 + 130 * Math.sin(a * 5), start + i * 60000]); }
writeFileSync('C:\\GPS Tracks\\Rim walk.gpx', `<?xml version="1.0"?><gpx version="1.1" creator="sample" xmlns="http://www.topografix.com/GPX/1/1"><trk><name>Rim walk</name><trkseg>${pts.map((q) => `<trkpt lat="${q[0].toFixed(6)}" lon="${q[1].toFixed(6)}"><ele>${q[2].toFixed(1)}</ele><time>${new Date(q[3]).toISOString()}</time></trkpt>`).join('')}</trkseg></trk></gpx>`);
let n = 4801; const pad = (x) => String(x).padStart(2, '0'); const args = [];
for (let i = 0; i < 48; i++) { const f = `D:\\DCIM\\100EOSR7\\IMG_${n++}.JPG`; copyFileSync(src[i % 3], f); const day = i < 30 ? 17 : 18; const m = i < 30 ? i * 7 : (i - 30) * 9; const t = `2026:10:${day} ${pad(9 + Math.floor(m / 60))}:${pad(m % 60)}:12`; args.push(`-DateTimeOriginal=${t}`, `-CreateDate=${t}`, '-OffsetTimeOriginal=-07:00', '-Make=Canon', '-Model=Canon EOS R7', '-gps:all=', '-overwrite_original', f, '-execute'); }
writeFileSync('exif.args', args.join('\n')); console.log(execFileSync(exif, ['-@', 'exif.args']).toString().slice(-200));
// A home server on this computer, as the cloud account.
mkdirSync('C:\\nas', { recursive: true });
spawn(rclone, ['serve', 'webdav', 'C:\\nas', '--addr', '127.0.0.1:8099'], { detached: true, stdio: 'ignore' }).unref();
writeFileSync('C:\\rclone.conf', '[home-server]\ntype = webdav\nurl = http://127.0.0.1:8099\nvendor = rclone\n');
launch('TruongSync');
const p = await attach();
await p.waitText('SD Card Import'); await sleep(4000);
const inv = (c, a = {}) => p.eval(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(c)}, ${JSON.stringify(a)}).then(r=>JSON.stringify(r)).catch(e=>'ERR '+JSON.stringify(e))`);
const s = JSON.parse(await inv('get_settings')); s.default_import_root = 'C:\\Photos'; s.transfer_mode = 'copy'; s.watched_gpx_folder = 'C:\\GPS Tracks'; console.log('settings', await inv('save_settings', { settings: s }));
console.log('conf', await inv('import_rclone_conf', { sourcePath: 'C:\\rclone.conf' }));
const vols = JSON.parse(await inv('list_volumes')); console.log(JSON.stringify(vols));
if (!vols.some((v) => v.mount_path.startsWith('D'))) { console.log('this runner has no removable disk'); execSync('git checkout -- .'); process.exit(process.env.LAST ? 1 : 0); }
const ssd = vols.find((v) => v.mount_path.startsWith('D')) || {};
const base = { id: '', local_root: 'C:\\Photos', direction: 'two_way_additive', enabled: true, last_sync_at: null, last_verify_at: null, last_status: 'never', last_error: null, pending_bytes: 0 };
console.log('cloud', await inv('save_cloud_profile', { profile: { ...base, name: 'Photo library', remote_name: 'home-server', remote_path: 'Photo Backups', schedule_mode: 'startup', schedule_value: '6', schedule_action: 'sync', pending_upload_count: 0, pending_download_count: 0, stale_after_days: 7 } }));
console.log('ext', await inv('save_external_profile', { profile: { ...base, name: 'Photo SSD', volume_uuid: ssd.volume_uuid ?? '', volume_label: 'Photo SSD', relative_dest_path: 'Photo Backups', schedule_mode: 'on_connect', schedule_value: '12', schedule_action: 'check', write_marker_file: true, pending_push_count: 0, pending_pull_count: 0, stale_after_days: 14 } }));
await p.eval('location.reload()'); await sleep(6000);
await p.click('Import', { css: '.nav-item' }); await p.click('Refresh Drives', { css: 'button', optional: true }); await sleep(3000);
await p.click('EOS_DIGITAL', { css: 'button,div,span,strong', optional: true }); await sleep(9000);
const fill = async (ph, vals) => { for (let i = 0; i < vals.length; i++) { const ok = await p.eval(`(()=>{const e=[...document.querySelectorAll('input[placeholder="${ph}"]')].filter(x=>x.offsetParent)[${i}]; if(!e) return false; e.focus(); e.select(); return true})()`); if (ok) await p.type(vals[i]); } await sleep(500); };
await fill('e.g., Weekend Shoot', ['Rim walk']); await fill('Shoot name for this date', ['Rim walk', 'Lake morning']); await p.shot('import'); await p.outline('import');
await p.eval(`document.querySelectorAll('.view-content, .content, main').forEach(e=>e.scrollTo(0, 520))`); await sleep(800); await p.shot('import-lower');
const names = await p.eval(`[...document.querySelectorAll('input[placeholder]')].map(e=>e.placeholder+'|'+e.value)`); console.log(JSON.stringify(names));
await p.eval(`document.querySelectorAll('.view-content, .content, main').forEach(e=>e.scrollTo(0, 99999))`); await sleep(500); await p.shot('import-end');
await p.click('Preview (', { css: 'button', optional: true, timeout: 2000 }); await sleep(2500); await p.shot('import-preview');
await p.eval(`(()=>{const b=[...document.querySelectorAll('button.button-primary')].find(x=>/^Copy \\d+/.test(x.innerText.trim())); b&&b.scrollIntoView({block:'center'}); return b&&b.innerText})()`);
console.log('copy', await p.eval(`(()=>{const b=[...document.querySelectorAll('button.button-primary')].find(x=>/^Copy \\d+/.test(x.innerText.trim())); if(!b) return 'none'; const t=b.innerText+' disabled='+b.disabled; b.click(); return t})()`));
await sleep(1500); await p.shot('importing'); await sleep(25000); await p.shot('imported'); await p.outline('imported');
console.log(execSync('dir /s /b C:\\Photos').toString().slice(0, 1500));
await p.click('Geotag', { css: '.nav-item' }); await sleep(1500);
const shoot = execSync('dir /s /b /ad C:\\Photos').toString().split(/\r?\n/).find((x) => /Rim walk [^\\]*$/i.test(x)) || 'C:\\Photos'; console.log('shoot', shoot);
await fill('Choose any shoot folder…', [shoot]); await sleep(4000); await p.shot('geotag-1'); await p.outline('geotag-1');
if (!/track/.test(await p.eval(`document.body.innerText.match(/\\d+ tracks?/)?.[0] ?? ''`))) { await p.click('Choose…', { css: 'button', optional: true }); await sleep(3000); writeFileSync('k.ps1', `Set-Clipboard 'C:\\GPS Tracks\\Rim walk.gpx'; $w = New-Object -ComObject WScript.Shell; $w.SendKeys('^a'); $w.SendKeys('^v'); Start-Sleep 1; $w.SendKeys('{ENTER}')`); execSync('powershell -ExecutionPolicy Bypass -File k.ps1'); await sleep(2500); await p.shot('geotag-2'); }
await p.click('Preview on Map', { css: 'button', optional: true }); await sleep(12000); await p.shot('geotag'); await p.outline('geotag');
await p.eval(`document.querySelectorAll('.view-content, .content, main').forEach(e=>e.scrollTo(0, 420))`); await sleep(1500); await p.shot('geotag-lower');
await p.click('Cloud Sync', { css: '.nav-item' }); await sleep(1500); await p.click('Sync Now', { css: 'button', optional: true }); await sleep(1500); await p.shot('cloud-running'); await sleep(20000); await p.shot('cloud'); await p.outline('cloud');
await p.click('Check', { css: 'button', optional: true, timeout: 2000 }); await sleep(8000); await p.shot('cloud-check');
// Now the same disk is the backup drive.
rmSync('D:\\DCIM', { recursive: true, force: true }); execSync('label D: Photo SSD');
await p.click('Drive Backup', { css: '.nav-item' }); await sleep(1500); await p.click('Refresh Drives', { css: 'button', optional: true }); await sleep(5000); await p.shot('external-0');
await p.click('Sync Now', { css: 'button', optional: true, timeout: 2500 }); await sleep(2500); await p.shot('external-running'); await sleep(12000); await p.click('Check Differences', { css: 'button', optional: true, timeout: 2000 }); await sleep(8000); await p.shot('external'); await p.outline('external');
await p.click('Activity', { css: '.nav-item' }); await sleep(2000); await p.shot('activity'); await p.outline('activity');
await p.click('Details', { css: 'button,a,span', optional: true, timeout: 2000 }); await sleep(2000); await p.shot('activity-details');
await p.key('Escape', 'Escape', 27); await p.click('Settings', { css: '.nav-item' }); await sleep(1500); await p.shot('settings'); await p.outline('settings');
execSync('git checkout -- .');
process.exit(0);
