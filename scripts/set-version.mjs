import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseReleaseVersion } from './release-version.mjs';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const versionFile = path.join(root, 'src/constants/version.ts');
const currentVersionText = fs.readFileSync(versionFile, 'utf8');
const requestedVersion = (process.argv[2] || '').replace(/^v/i, '');
const version = requestedVersion || currentVersionText.match(/APP_VERSION\s*=\s*'([^']+)'/)?.[1];

let parsed;
try {
  parsed = parseReleaseVersion(version || '');
  if (requestedVersion && parsed.beta !== null && !process.argv.includes('--beta')) {
    throw new Error('同步测试版本必须显式传入 --beta');
  }
} catch (error) {
  console.error(error.message);
  process.exit(1);
}

const update = (relativePath, transform) => {
  const filePath = path.join(root, relativePath);
  fs.writeFileSync(filePath, transform(fs.readFileSync(filePath, 'utf8')));
};

function updateVersionSource(nextVersion) {
  update('src/constants/version.ts', (text) => text.replace(/(APP_VERSION\s*=\s*')[^']+(')/, `$1${nextVersion}$2`));
}

if (requestedVersion) {
  updateVersionSource(version);
}

update('package.json', (text) => text.replace(/("version"\s*:\s*")[^"]+(")/, `$1${version}$2`));
update('package-lock.json', (text) => {
  try {
    const lock = JSON.parse(text);
    lock.version = version;
    if (lock.packages && lock.packages['']) {
      lock.packages[''].version = version;
    }
    return JSON.stringify(lock, null, 2) + '\n';
  } catch (e) {
    return text;
  }
});
update('src-tauri/tauri.conf.json', (text) => {
  const config = JSON.parse(text);
  config.version = version;
  // 本客户端只发布 Windows 安装包，不再写入 Android / iOS / macOS 的构建号字段。
  if (config.bundle) {
    delete config.bundle.android;
    delete config.bundle.iOS;
    delete config.bundle.macOS;
  }
  return JSON.stringify(config, null, 2) + '\n';
});
update('src-tauri/Cargo.toml', (text) => text.replace(/(^version\s*=\s*")[^"]+(")/m, `$1${version}$2`));
update('src-tauri/Cargo.lock', (text) => text.replace(/(name = "coolapk_desktop"\r?\nversion = ")[^"]+(")/, `$1${version}$2`));
// 接口层是独立 crate，版本号与主程序同步，便于对外说明「哪个版本的应用配哪个版本的接口层」。
update('crates/coolapk-core/Cargo.toml', (text) => text.replace(/(^version\s*=\s*")[^"]+(")/m, `$1${version}$2`));
update('crates/coolapk-core/Cargo.lock', (text) => text.replace(/(name = "coolapk-core"\r?\nversion = ")[^"]+(")/, `$1${version}$2`));

console.log(`版本已同步为 ${version}`);
