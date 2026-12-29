import { launch, attach, installed, targets, sleep } from './cdp.mjs';
import { execFileSync, execSync, spawn } from 'node:child_process';
import { mkdirSync, readdirSync, writeFileSync, copyFileSync } from 'node:fs';
import { join } from 'node:path';
const dir = installed('TruongSync').dir;
const find = (d, n) => { for (const e of readdirSync(d, { withFileTypes: true })) { const f = join(d, e.name); if (e.isDirectory()) { const r = find(f, n); if (r) return r; } else if (e.name.toLowerCase().startsWith(n) && e.name.endsWith('.exe')) return f; } };
const exif = find(dir, 'exiftool'), rclone = find(dir, 'rclone'); console.log(exif, rclone);
// A camera card and a backup drive, as two small virtual disks.
const disk = (file, mb, letter, label) => { writeFileSync('dp.txt', `create vdisk file="${file}" maximum=${mb} type=expandable\nselect vdisk file="${file}"\nattach vdisk\ncreate partition primary\nformat fs=exfat quick label="${label}"\nassign letter=${letter}\n`); console.log(execSync('diskpart /s dp.txt').toString().split('\n').slice(-6).join('\n')); };
disk('D:\\card.vhdx', 4000, 'E', 'EOS_DIGITAL'); disk('D:\\backup.vhdx', 8000, 'F', 'Photo SSD');
mkdirSync('E:\\DCIM\\100EOSR7', { recursive: true }); mkdirSync('D:\\Photos', { recursive: true }); mkdirSync('D:\\GPS Tracks', { recursive: true });
const src = ['landscape', 'flower', 'hero-photo', 'hero-video'].map((n) => `shots\\media\\${n}.jpg`);
// Rim walk at Crater Lake, a public trail, as a sample track.
const start = Date.UTC(2026, 9, 17, 16, 0, 0); const pts = [];
for (let i = 0; i <= 240; i++) { const a = i / 240; pts.push([42.9115 + 0.0205 * a + 0.0022 * Math.sin(a * 19), -122.1455 - 0.0190 * a + 0.0025 * Math.cos(a * 15), 2160 + 130 * Math.sin(a * 5), start + i * 60000]); }
writeFileSync('D:\\GPS Tracks\\Rim walk.gpx', `<?xml version="1.0"?><gpx version="1.1" creator="sample" xmlns="http://www.topografix.com/GPX/1/1"><trk><name>Rim walk</name><trkseg>${pts.map((q) => `<trkpt lat="${q[0].toFixed(6)}" lon="${q[1].toFixed(6)}"><ele>${q[2].toFixed(1)}</ele><time>${new Date(q[3]).toISOString()}</time></trkpt>`).join('')}</trkseg></trk></gpx>`);
let n = 4801; const pad = (x) => String(x).padStart(2, '0'); const args = [];
for (let i = 0; i < 48; i++) { const f = `E:\\DCIM\\100EOSR7\\IMG_${n++}.JPG`; copyFileSync(src[i % 4], f); const day = i < 30 ? 17 : 18; const m = i < 30 ? i * 7 : (i - 30) * 9; const t = `2026:10:${day} ${pad(9 + Math.floor(m / 60))}:${pad(m % 60)}:12`; args.push(`-DateTimeOriginal=${t}`, `-CreateDate=${t}`, '-OffsetTimeOriginal=-07:00', '-Make=Canon', '-Model=Canon EOS R7', '-gps:all=', '-overwrite_original', f, '-execute'); }
writeFileSync('exif.args', args.join('\n')); console.log(execFileSync(exif, ['-@', 'exif.args']).toString().slice(-200));
// A home server on this computer, as the cloud account.
mkdirSync('D:\\nas', { recursive: true });
spawn(rclone, ['serve', 'webdav', 'D:\\nas', '--addr', '127.0.0.1:8099'], { detached: true, stdio: 'ignore' }).unref();
writeFileSync('D:\\rclone.conf', '[home-server]\ntype = webdav\nurl = http://127.0.0.1:8099\nvendor = rclone\n');
launch('TruongSync');
const p = await attach();
await p.waitText('SD Card Import'); await sleep(4000);
const inv = (c, a = {}) => p.eval(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(c)}, ${JSON.stringify(a)}).then(r=>JSON.stringify(r)).catch(e=>'ERR '+JSON.stringify(e))`);
const s = JSON.parse(await inv('get_settings')); s.default_import_root = 'D:\\Photos'; s.watched_gpx_folder = 'D:\\GPS Tracks'; console.log('settings', await inv('save_settings', { settings: s }));
console.log('conf', await inv('import_rclone_conf', { sourcePath: 'D:\\rclone.conf' }));
const vols = JSON.parse(await inv('list_volumes')); console.log(JSON.stringify(vols));
const ssd = vols.find((v) => v.label === 'Photo SSD') || {};
const base = { id: '', local_root: 'D:\\Photos', direction: 'two_way_additive', enabled: true, last_sync_at: null, last_verify_at: null, last_status: 'never', last_error: null, pending_bytes: 0 };
console.log('cloud', await inv('save_cloud_profile', { profile: { ...base, name: 'Photo library', remote_name: 'home-server', remote_path: 'Photo Backups', schedule_mode: 'startup', schedule_value: '6', schedule_action: 'sync', pending_upload_count: 0, pending_download_count: 0, stale_after_days: 7 } }));
console.log('ext', await inv('save_external_profile', { profile: { ...base, name: 'Photo SSD', volume_uuid: ssd.volume_uuid ?? '', volume_label: 'Photo SSD', relative_dest_path: 'Photo Backups', schedule_mode: 'on_connect', schedule_value: '12', schedule_action: 'check', write_marker_file: true, pending_push_count: 0, pending_pull_count: 0, stale_after_days: 14 } }));
await p.eval('location.reload()'); await sleep(6000);
await p.click('Import', { css: '.nav-item' }); await p.click('Refresh Drives', { css: 'button', optional: true }); await sleep(3000);
await p.click('EOS_DIGITAL', { css: '.volume-card' , optional: true }); await sleep(8000); await p.shot('import'); await p.outline('import');
await p.eval(`document.querySelectorAll('.view-content, .content, main').forEach(e=>e.scrollTo(0, 520))`); await sleep(800); await p.shot('import-lower');
const names = await p.eval(`[...document.querySelectorAll('input[placeholder]')].map(e=>e.placeholder+'|'+e.value)`); console.log(JSON.stringify(names));
await p.eval(`document.querySelectorAll('.view-content, .content, main').forEach(e=>e.scrollTo(0, 99999))`); await sleep(500); await p.shot('import-end');
for (const b of ['Copy', 'Import', 'Copy Photos', 'Start Import']) if (await p.click(b, { css: 'button.button-primary', optional: true, timeout: 1200 })) { console.log('started with', b); break; }
await sleep(4000); await p.shot('importing'); await sleep(35000); await p.shot('imported'); await p.outline('imported');
await p.click('Geotag', { css: '.nav-item' }); await sleep(1500); await p.shot('geotag-0'); await p.outline('geotag-0');
await p.click('Cloud Sync', { css: '.nav-item' }); await sleep(1500); await p.click('Sync Now', { css: 'button', optional: true }); await sleep(20000); await p.shot('cloud'); await p.outline('cloud');
await p.click('Check', { css: 'button', optional: true, timeout: 2000 }); await sleep(8000); await p.shot('cloud-check');
await p.click('Drive Backup', { css: '.nav-item' }); await sleep(1500); await p.click('Sync Now', { css: 'button', optional: true, timeout: 2500 }); await p.click('Back Up Now', { css: 'button', optional: true, timeout: 1000 }); await sleep(12000); await p.shot('external'); await p.outline('external');
await p.click('Activity', { css: '.nav-item' }); await sleep(1500); await p.shot('activity'); await p.outline('activity');
await p.click('css=.job-row, .activity-row, [class*=job]', { optional: true, timeout: 2000 }); await sleep(1500); await p.shot('activity-details');
await p.key('Escape', 'Escape', 27); await p.click('Settings', { css: '.nav-item' }); await sleep(1500); await p.shot('settings'); await p.outline('settings');
process.exit(0);
