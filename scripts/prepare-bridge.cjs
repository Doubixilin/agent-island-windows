const { execFileSync } = require("node:child_process");
const fs = require("node:fs");
const path = require("node:path");

const root = path.resolve(__dirname, "..");
const release = process.argv.includes("--release");
const profile = release ? "release" : "debug";

function exec(command, args) {
  execFileSync(command, args, {
    cwd: root,
    stdio: "inherit",
    windowsHide: true,
  });
}

function hostTriple() {
  try {
    return execFileSync("rustc", ["--print", "host-tuple"], {
      cwd: root,
      encoding: "utf8",
      windowsHide: true,
    }).trim();
  } catch {
    const raw = execFileSync("rustc", ["-Vv"], {
      cwd: root,
      encoding: "utf8",
      windowsHide: true,
    });
    const line = raw.split(/\r?\n/).find((item) => item.startsWith("host:"));
    if (!line) {
      throw new Error("Unable to determine Rust host triple");
    }
    return line.split(/\s+/)[1];
  }
}

const cargoArgs = ["build", "--manifest-path", "tools/agent-island-bridge/Cargo.toml"];
if (release) {
  cargoArgs.push("--release");
}
exec("cargo", cargoArgs);

const extension = process.platform === "win32" ? ".exe" : "";
const source = path.join(
  root,
  "tools",
  "agent-island-bridge",
  "target",
  profile,
  `agent-island-bridge${extension}`,
);
const outDir = path.join(root, "src-tauri", "binaries");
const target = path.join(outDir, `agent-island-bridge-${hostTriple()}${extension}`);

fs.mkdirSync(outDir, { recursive: true });
fs.copyFileSync(source, target);
console.log(`Prepared ${path.relative(root, target)}`);
