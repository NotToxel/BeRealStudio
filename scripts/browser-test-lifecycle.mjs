import { execFile, spawn } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { promisify } from 'node:util';

const powershell = (process.env.SystemRoot || 'C:\\Windows') + '\\System32\\WindowsPowerShell\\v1.0\\powershell.exe';
const jobSource = fileURLToPath(new URL('./BrowserTestJob.cs', import.meta.url));

export async function guardBrowserTest() {
  if (process.platform !== 'win32') return;

  // The helper starts outside the job. It holds the job handle until this runner exits.
  await new Promise((resolve, reject) => {
    const guard = spawn(powershell, [
      '-NoProfile', '-NonInteractive', '-Command',
      "$ErrorActionPreference = 'Stop'; Add-Type -Path $env:BROWSER_TEST_JOB_SOURCE; [BrowserTestJob]::Watch([int]$env:BROWSER_TEST_RUNNER_PID)",
    ], {
      env: { ...process.env, BROWSER_TEST_JOB_SOURCE: jobSource, BROWSER_TEST_RUNNER_PID: String(process.pid) },
      windowsHide: true,
      stdio: ['ignore', 'pipe', 'pipe'],
    });
    let output = '';
    let errors = '';
    guard.stderr.on('data', chunk => { errors += chunk; });
    const startupTimeout = setTimeout(() => {
      guard.kill();
      reject(new Error('Timed out setting up the Windows browser test job'));
    }, 15000);
    guard.once('error', error => {
      clearTimeout(startupTimeout);
      reject(error);
    });
    guard.once('close', code => {
      clearTimeout(startupTimeout);
      reject(new Error('Browser test job failed (' + code + '): ' + errors.trim()));
    });
    guard.stdout.on('data', chunk => {
      output += chunk;
      if (!output.split(/\r?\n/).includes('ready')) return;
      clearTimeout(startupTimeout);
      guard.stdout.destroy();
      guard.stderr.destroy();
      guard.unref();
      resolve();
    });
  });
}

// Match the exact, unique profile argument so other browser sessions are unaffected.
export async function cleanBrowserProfile(profile) {
  if (process.platform !== 'win32') return;

  const script = [
    "$ErrorActionPreference = 'Stop'",
    '$profile = [regex]::Escape($env:BROWSER_TEST_PROFILE)',
    'function Get-TestBrowsers {',
    '  Get-CimInstance Win32_Process | Where-Object {',
    `    $_.Name -in 'msedge.exe','chrome.exe','chromium.exe','msedgewebview2.exe' -and $_.CommandLine -match ('(?:^|\\s)"?--user-data-dir="?' + $profile + '"?(?:\\s|$)')`,
    '  }',
    '}',
    'foreach ($process in Get-TestBrowsers) {',
    '  Stop-Process -Id $process.ProcessId -ErrorAction SilentlyContinue',
    '}',
    'for ($i = 0; $i -lt 20; $i++) {',
    '  $remaining = @(Get-TestBrowsers)',
    '  if (!$remaining.Count) { exit 0 }',
    '  Start-Sleep -Milliseconds 100',
    '}',
    'throw ("Browser profile still in use by PIDs: " + ($remaining.ProcessId -join ", "))',
  ].join('\n');
  await promisify(execFile)(powershell, ['-NoProfile', '-NonInteractive', '-Command', script], {
    env: { ...process.env, BROWSER_TEST_PROFILE: profile },
    timeout: 20000,
    windowsHide: true,
  });
}
