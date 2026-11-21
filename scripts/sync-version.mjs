import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import path from "node:path";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const versionPath = path.join(root, "VERSION");
const version = readFileSync(versionPath, "utf8").trim();

if (!/^\d+\.\d+\.\d+$/.test(version)) {
  console.error(`VERSION must look like 0.55.0. Found "${version}".`);
  process.exit(1);
}

const packagePath = path.join(root, "package.json");
const packageSource = readFileSync(packagePath, "utf8");
const packageNext = packageSource.replace(
  /("version"\s*:\s*")[^"]+(")/,
  `$1${version}$2`,
);
if (packageNext !== packageSource) {
  writeFileSync(packagePath, packageNext);
}

const cargoPath = path.join(root, "src-tauri", "Cargo.toml");
const cargoSource = readFileSync(cargoPath, "utf8");
const cargoLines = cargoSource.split(/\r?\n/);
let inPackage = false;
let cargoChanged = false;

for (let index = 0; index < cargoLines.length; index += 1) {
  const line = cargoLines[index];
  if (line.trim() === "[package]") {
    inPackage = true;
    continue;
  }
  if (inPackage && line.trim().startsWith("[")) {
    inPackage = false;
  }
  if (inPackage && /^version\s*=\s*".*"$/.test(line)) {
    const next = `version = "${version}"`;
    if (line !== next) {
      cargoLines[index] = next;
      cargoChanged = true;
    }
    break;
  }
}

if (cargoChanged) {
  writeFileSync(cargoPath, cargoLines.join("\n"));
}

console.log(`Marquee version ${version}`);
