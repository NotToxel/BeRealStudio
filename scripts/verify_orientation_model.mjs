// Deliberate network/inference evaluation; the regular preflight stays offline.
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { createHash } from 'node:crypto';
import { spawnSync } from 'node:child_process';
import { once } from 'node:events';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const target = path.join(root, 'src-tauri/target/orientation-test');
fs.mkdirSync(target, { recursive: true });
const revision = '9bc7687b9fd5152e220084ca23e13e7fa1daec38';
const modelUrl = `https://huggingface.co/DuarteBarbosa/deep-image-orientation-detection/resolve/${revision}/orientation_model_v2_0.9882.onnx`;
const checksum = 'cffe911c1dff47fbfbbd90110aaab9c07134645c460d35b3ae8832079bea91ba';

async function download(url, filename) {
  const destination = path.join(target, filename);
  if (fs.existsSync(destination)) return destination;
  const response = await fetch(url);
  if (!response.ok) throw new Error(`Download failed (${response.status}): ${url}`);
  const file = fs.createWriteStream(destination + '.part');
  try {
    for await (const bytes of response.body) { if (!file.write(bytes)) await once(file, 'drain'); }
    await new Promise((resolve, reject) => { file.on('error', reject); file.end(resolve); });
    fs.renameSync(destination + '.part', destination);
  } catch (error) { file.destroy(); fs.rmSync(destination + '.part', { force: true }); throw error; }
  return destination;
}

const model = await download(modelUrl, 'model.onnx');
if (createHash('sha256').update(fs.readFileSync(model)).digest('hex') !== checksum) throw new Error('Model checksum mismatch');
// Existing BeReal Studio demo photographs, downloaded only for local evaluation;
// kept in ignored build output, never redistributed with the application.
await Promise.all([
  download('https://images.unsplash.com/photo-1513635269975-59663e0ac1ad?w=900&auto=format&fit=crop&q=90', 'scene.jpg'),
  download('https://images.unsplash.com/photo-1507003211169-0a1dd7228f2d?w=600&auto=format&fit=crop&q=90', 'portrait.jpg'),
  download('https://images.unsplash.com/photo-1517694712202-14dd9538aa97?w=900&auto=format&fit=crop&q=90', 'desk.jpg'),
]);
const result = spawnSync('cargo', ['test', '--manifest-path', 'src-tauri/Cargo.toml', 'real_model_', '--', '--ignored', '--nocapture', '--test-threads=1'], { cwd: root, stdio: 'inherit' });
process.exit(result.status ?? 1);
