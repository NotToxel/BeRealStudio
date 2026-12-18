import { createHash, createPublicKey, verify } from 'node:crypto';
import { readFileSync, writeFileSync, copyFileSync, readdirSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, basename } from 'node:path';
import { pathToFileURL } from 'node:url';

export function verifyPackage(publicKey, signature, bytes) {
  // Tauri wraps the minisign text in base64. Check the Ed25519 signature
  // against the embedded public key before publishing any update.
  const packet = text => Buffer.from(Buffer.from(text, 'base64').toString().split('\n')[1], 'base64');
  const key = packet(publicKey);
  const sig = packet(signature);
  if (key.length !== 42 || sig.length !== 74 || !key.subarray(2, 10).equals(sig.subarray(2, 10))) {
    throw new Error('Updater signing key mismatch');
  }
  const publicObject = createPublicKey({
    key: Buffer.concat([Buffer.from('302a300506032b6570032100', 'hex'), key.subarray(10)]),
    format: 'der', type: 'spki',
  });
  const algorithm = sig.toString('ascii', 0, 2);
  const message = algorithm === 'ED' ? createHash('blake2b512').update(bytes).digest() : bytes;
  if (!['ED', 'Ed'].includes(algorithm) || !verify(null, message, publicObject, sig.subarray(10))) {
    throw new Error('Invalid updater package signature');
  }
}

// Run the same CLI and secret bindings as the release build without exposing key material.
export function checkSigningKey(publicKey) {
  if (!process.env.TAURI_SIGNING_PRIVATE_KEY || !process.env.TAURI_SIGNING_PRIVATE_KEY_PASSWORD) {
    throw new Error('Both Tauri signing secrets must be configured.');
  }
  const dir = mkdtempSync(join(tmpdir(), 'studio-signing-check-'));
  try {
    const file = join(dir, 'probe');
    writeFileSync(file, 'BeReal Studio update signing check');
    try {
      execFileSync(process.execPath, ['node_modules/@tauri-apps/cli/tauri.js', 'signer', 'sign', file],
        { windowsHide: true, stdio: 'ignore', timeout: 30000 });
    } catch {
      throw new Error('Signing failed. Check the private key and password in repository secrets.');
    }
    verifyPackage(publicKey, readFileSync(file + '.sig', 'utf8').trim(), readFileSync(file));
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

export function manifest(repository, tag, notes, files) {
  const version = tag.slice(1);
  const platforms = {};
  for (const [name, targets] of [
    [`BeReal.Studio_${version}_x64-setup.exe`, ['windows-x86_64']],
    [`BeReal.Studio_${version}_amd64.AppImage`, ['linux-x86_64']],
    ['BeReal-Studio-macOS.app.tar.gz', ['darwin-aarch64', 'darwin-x86_64']],
  ]) {
    const signature = files.get(name + '.sig');
    if (!signature || !files.has(name)) throw new Error('Missing signed package: ' + name);
    const url = `https://github.com/${repository}/releases/download/${tag}/${name}`;
    for (const target of targets) platforms[target] = { url, signature };
  }
  return { version, notes, pub_date: new Date().toISOString(), platforms };
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const key = process.env.TAURI_UPDATER_PUBLIC_KEY?.trim();
  if (!key) throw new Error('Set the TAURI_UPDATER_PUBLIC_KEY repository variable.');
  if (process.argv[2] === 'check-key') {
    checkSigningKey(key);
  } else if (process.argv[2] === 'config') {
    const version = JSON.parse(readFileSync('src-tauri/tauri.conf.json')).version;
    if (process.env.GITHUB_REF_NAME !== 'v' + version) throw new Error('Release tag and app version differ');
    writeFileSync('src-tauri/updater.release.json', JSON.stringify({
      bundle: { createUpdaterArtifacts: true }, plugins: { updater: { pubkey: key } },
    }));
  } else {
    const [dir, ending] = {
      Windows: ['nsis', '-setup.exe'], macOS: ['macos', '.app.tar.gz'], Linux: ['appimage', '.AppImage'],
    }[process.env.RUNNER_OS];
    const folder = join(process.argv[2], 'bundle', dir);
    const matches = readdirSync(folder).filter(file => file.endsWith(ending));
    if (matches.length !== 1) throw new Error('Expected one updater package in ' + folder);
    const file = join(folder, matches[0]);
    const target = dir === 'macos' ? 'BeReal-Studio-macOS.app.tar.gz' : basename(file);
    verifyPackage(key, readFileSync(file + '.sig', 'utf8').trim(), readFileSync(file));
    for (const suffix of ['', '.sig']) copyFileSync(file + suffix, join('release-artifacts', target + suffix));
  }
}
