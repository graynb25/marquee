import { execFileSync } from "node:child_process";
import { writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import path from "node:path";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const count = Number(
  execFileSync("git", ["rev-list", "--count", "HEAD"], {
    cwd: root,
    encoding: "utf8",
  }).trim(),
);

if (!Number.isInteger(count) || count < 1) {
  console.error("Could not read the commit count.");
  process.exit(1);
}

const next = count + 1;
const version = `0.${next}.0`;
writeFileSync(path.join(root, "VERSION"), `${version}\n`);

execFileSync(process.execPath, [path.join(root, "scripts", "sync-version.mjs")], {
  cwd: root,
  stdio: "inherit",
});

console.log(
  `Version ${version} for the release commit. The repository had ${count} commits before it.`,
);
