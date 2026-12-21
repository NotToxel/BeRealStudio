import { test } from 'node:test';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, writeFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { manifest, verifyPackage } from './release-updater.mjs';

test('release verification accepts Tauri signatures and rejects changed packages', () => {
  const dir = mkdtempSync(join(tmpdir(), 'studio-sign-test-'));
  try {
    const key = join(dir, 'test.key');
    const file = join(dir, 'fixture');
    const signer = (...args) => execFileSync(process.execPath,
      ['node_modules/@tauri-apps/cli/tauri.js', 'signer', ...args],
      { windowsHide: true, stdio: 'pipe' });
    writeFileSync(file, 'test bytes');
    signer('generate', '--ci', '-w', key, '-p', 'test-only');
    signer('sign', '-f', key, '-p', 'test-only', file);
    const pub = readFileSync(key + '.pub', 'utf8').trim();
    const signature = readFileSync(file + '.sig', 'utf8').trim();
    const check = publicKey => execFileSync(process.execPath, ['scripts/release-updater.mjs', 'check-key'], {
      windowsHide: true, stdio: 'pipe',
      env: { ...process.env, TAURI_SIGNING_PRIVATE_KEY: readFileSync(key, 'utf8').trim(),
        TAURI_SIGNING_PRIVATE_KEY_PASSWORD: 'test-only', TAURI_UPDATER_PUBLIC_KEY: publicKey },
    });
    check(pub);
    assert.throws(() => check('invalid-public-key'));
    verifyPackage(pub, signature, readFileSync(file));
    assert.throws(() => verifyPackage(pub, signature, Buffer.from('changed')));
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test('stable release requires all packages and maps both Mac architectures', () => {
  const files = new Map();
  for (const name of ['BeReal.Studio_1.2.3_x64-setup.exe', 'BeReal.Studio_1.2.3_amd64.AppImage', 'BeReal-Studio-macOS.app.tar.gz']) {
    files.set(name, null);
    files.set(name + '.sig', 'signature-for-' + name);
  }
  const generate = () => manifest('NotToxel/BeRealStudio', 'v1.2.3', 'Notes', files);
  const { platforms, version } = generate();
  assert.equal(version, '1.2.3');
  const expected = {
    'windows-x86_64': 'BeReal.Studio_1.2.3_x64-setup.exe',
    'linux-x86_64': 'BeReal.Studio_1.2.3_amd64.AppImage',
    'darwin-aarch64': 'BeReal-Studio-macOS.app.tar.gz',
    'darwin-x86_64': 'BeReal-Studio-macOS.app.tar.gz',
  };
  assert.deepEqual(Object.keys(platforms).sort(), Object.keys(expected).sort());
  for (const [platform, asset] of Object.entries(expected)) {
    assert.deepEqual(platforms[platform], {
      url: 'https://github.com/NotToxel/BeRealStudio/releases/download/v1.2.3/' + asset,
      signature: 'signature-for-' + asset,
    });
  }
  assert.deepEqual(platforms['darwin-aarch64'], platforms['darwin-x86_64']);
  files.delete('BeReal.Studio_1.2.3_amd64.AppImage.sig');
  assert.throws(generate);
});
