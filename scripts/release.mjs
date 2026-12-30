import { createHash } from "node:crypto";
import { spawnSync } from "node:child_process";
import {
  copyFileSync,
  createReadStream,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  rmSync,
  statSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { dirname, isAbsolute, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const androidDir = join(root, "src-tauri", "gen", "android");
const repo = "qiyue-Y/Tidelog";
const npxCmd = process.platform === "win32" ? "npx.cmd" : "npx";
const npmCmd = process.platform === "win32" ? "npm.cmd" : "npm";
const gradlew = process.platform === "win32" ? "gradlew.bat" : "./gradlew";

function fail(message) {
  console.error(`\n发布中止：${message}`);
  process.exit(1);
}

function run(command, args, options = {}) {
  const result = spawnSync(command, args, {
    cwd: root,
    stdio: "inherit",
    ...options,
  });
  if (result.status !== 0) {
    fail(`${command} ${args.join(" ")} 失败（exit ${result.status ?? "null"}）`);
  }
  return result;
}

function capture(command, args, options = {}) {
  return spawnSync(command, args, {
    cwd: root,
    encoding: "utf8",
    ...options,
  });
}

function parseSemver(value) {
  const match = /^(\d+)\.(\d+)\.(\d+)$/.exec(value);
  if (!match) return null;
  return match.slice(1).map(Number);
}

function compareSemver(left, right) {
  for (let index = 0; index < 3; index += 1) {
    if (left[index] !== right[index]) return left[index] - right[index];
  }
  return 0;
}

function parseProperties(text) {
  const values = {};
  for (const line of text.split(/\r?\n/)) {
    const trimmed = line.trim();
    if (!trimmed || trimmed.startsWith("#") || !trimmed.includes("=")) continue;
    const index = trimmed.indexOf("=");
    values[trimmed.slice(0, index).trim()] = trimmed.slice(index + 1).trim();
  }
  return values;
}

function sha256File(filePath) {
  return new Promise((resolvePromise, reject) => {
    const hash = createHash("sha256");
    const stream = createReadStream(filePath);
    stream.on("data", (chunk) => hash.update(chunk));
    stream.on("error", reject);
    stream.on("end", () => resolvePromise(hash.digest("hex")));
  });
}

function findApksigner() {
  const sdk = process.env.ANDROID_HOME || process.env.ANDROID_SDK_ROOT;
  if (!sdk) fail("缺少 ANDROID_HOME，无法校验 APK 签名");
  const root = join(sdk, "build-tools");
  if (!existsSync(root)) fail(`构建工具目录不存在：${root}`);
  const dirs = readdirSync(root, { withFileTypes: true })
    .filter((entry) => entry.isDirectory())
    .map((entry) => entry.name);
  const sorted = dirs.sort((a, b) => {
    const pa = a.split(".").map(Number);
    const pb = b.split(".").map(Number);
    for (let i = 0; i < Math.max(pa.length, pb.length); i += 1) {
      if ((pa[i] ?? 0) !== (pb[i] ?? 0)) return (pb[i] ?? 0) - (pa[i] ?? 0);
    }
    return 0;
  });
  for (const version of sorted) {
    for (const name of ["apksigner.bat", "apksigner"]) {
      const candidate = join(root, version, name);
      if (existsSync(candidate)) return candidate;
    }
  }
  fail(`未找到 apksigner（${root}）`);
}

const args = process.argv.slice(2);
let dryRun = false;
let notes = "";
for (let index = 0; index < args.length; index += 1) {
  if (args[index] === "--dry-run") {
    dryRun = true;
  } else if (args[index] === "--notes") {
    notes = args[index + 1] ?? "";
    index += 1;
  } else if (args[index] === "--help") {
    console.log("用法：node scripts/release.mjs [--dry-run] [--notes <更新说明>]");
    process.exit(0);
  } else {
    fail(`未知参数：${args[index]}`);
  }
}

if (!dryRun) {
  const status = capture("git", ["status", "--porcelain"]);
  if (status.status !== 0) fail("无法读取 git 状态");
  if (status.stdout.trim()) fail("工作区不干净，请先提交再发布");
  const branch = capture("git", ["branch", "--show-current"]);
  if (branch.stdout.trim() !== "main") fail(`当前分支不是 main（${branch.stdout.trim()}）`);
}

const pkg = JSON.parse(readFileSync(join(root, "package.json"), "utf8"));
const tauriConf = JSON.parse(
  readFileSync(join(root, "src-tauri", "tauri.conf.json"), "utf8"),
);
const cargoText = readFileSync(join(root, "src-tauri", "Cargo.toml"), "utf8");
const cargoVersion = /^version\s*=\s*"([^"]+)"/m.exec(cargoText)?.[1];
const version = pkg.version;
if (!parseSemver(version)) fail(`package.json 版本无效：${version}`);
if (tauriConf.version !== version || cargoVersion !== version) {
  fail(
    `三处版本不一致：package.json=${version} tauri.conf.json=${tauriConf.version} Cargo.toml=${cargoVersion}`,
  );
}
if (!notes.trim()) notes = `Tidelog v${version}`;

const releaseList = capture("gh", [
  "release",
  "list",
  "--repo",
  repo,
  "--limit",
  "50",
  "--json",
  "tagName,isDraft,isPrerelease",
]);
if (releaseList.status !== 0) {
  fail(`无法读取 GitHub Releases：${releaseList.stderr?.trim() || releaseList.stdout?.trim()}`);
}
let latestTag = "";
let latestSemver = null;
let latestRelease = null;
try {
  const releases = JSON.parse(releaseList.stdout);
  for (const release of releases) {
    if (release.isDraft || release.isPrerelease) continue;
    const match = /^v(\d+\.\d+\.\d+)$/.exec(release.tagName);
    const parsed = match ? parseSemver(match[1]) : null;
    if (!parsed) continue;
    if (!latestSemver || compareSemver(parsed, latestSemver) > 0) {
      latestSemver = parsed;
      latestTag = release.tagName;
      latestRelease = release;
    }
  }
} catch (error) {
  fail(`解析 GitHub Releases 失败：${error.message}`);
}
const versionParts = parseSemver(version);
if (latestSemver && compareSemver(versionParts, latestSemver) <= 0) {
  fail(`版本 ${version} 必须高于最新已发布版本 ${latestTag}`);
}
const tag = `v${version}`;
const existingTag = capture("git", ["tag", "--list", tag]);
if (existingTag.stdout?.trim()) fail(`本地已存在 tag ${tag}`);

let previousManifest = null;
if (latestTag) {
  const tempDir = mkdtempSync(join(tmpdir(), "tidelog-prev-"));
  const download = capture("gh", [
    "release",
    "download",
    latestTag,
    "--repo",
    repo,
    "--pattern",
    "latest-android.json",
    "--dir",
    tempDir,
  ]);
  if (download.status === 0) {
    const prevPath = join(tempDir, "latest-android.json");
    if (existsSync(prevPath)) {
      previousManifest = JSON.parse(readFileSync(prevPath, "utf8"));
    }
  }
  rmSync(tempDir, { recursive: true, force: true });
  if (!previousManifest) fail(`未找到上一版本 ${latestTag} 的 latest-android.json`);
}

const keystorePropsPath = join(androidDir, "keystore.properties");
const keystoreProps = existsSync(keystorePropsPath)
  ? parseProperties(readFileSync(keystorePropsPath, "utf8"))
  : {};
const rawStoreFile = process.env.TIDELOG_KEYSTORE_PATH || keystoreProps.storeFile;
if (!rawStoreFile) {
  fail(
    `缺少 Android release keystore 配置；请设置 TIDELOG_KEYSTORE_PATH 或创建 ${keystorePropsPath}`,
  );
}
const storeFile = isAbsolute(rawStoreFile)
  ? rawStoreFile
  : resolve(androidDir, rawStoreFile);
if (!existsSync(storeFile)) fail(`keystore 文件不存在：${storeFile}`);
const storePassword =
  process.env.TIDELOG_KEYSTORE_PASSWORD || keystoreProps.storePassword;
const keyAlias = process.env.TIDELOG_KEY_ALIAS || keystoreProps.keyAlias;
const keyPassword = process.env.TIDELOG_KEY_PASSWORD || keystoreProps.keyPassword;
if (!storePassword || !keyAlias || !keyPassword) {
  fail("keystore 口令或别名不完整");
}
const buildEnv = {
  ...process.env,
  TIDELOG_KEYSTORE_PATH: storeFile,
  TIDELOG_KEYSTORE_PASSWORD: storePassword,
  TIDELOG_KEY_ALIAS: keyAlias,
  TIDELOG_KEY_PASSWORD: keyPassword,
};

console.log(`==> 校验门禁（v${version}）`);
run(npmCmd, ["run", "check:web"], { env: buildEnv, shell: process.platform === "win32" });
run(npmCmd, ["run", "check:rs"], { env: buildEnv, shell: process.platform === "win32" });

console.log("==> 构建 Android arm64 release library");
const libPath = join(
  root,
  "src-tauri",
  "target",
  "aarch64-linux-android",
  "release",
  "libtidelog_lib.so",
);
const libBefore = existsSync(libPath) ? statSync(libPath).mtimeMs : 0;
const buildStart = Date.now();
const apkPath = join(
  androidDir,
  "app",
  "build",
  "outputs",
  "apk",
  "arm64",
  "release",
  "app-arm64-release.apk",
);
const tauriBuild = capture(
  npxCmd,
  ["tauri", "android", "build", "--apk", "--ci", "--target", "aarch64"],
  { env: buildEnv, shell: process.platform === "win32", maxBuffer: 32 * 1024 * 1024 },
);
const cliBuiltApk =
  existsSync(apkPath) && statSync(apkPath).mtimeMs >= buildStart;
if (!cliBuiltApk) {
  const libBuilt =
    existsSync(libPath) && statSync(libPath).mtimeMs > libBefore;
  if (!libBuilt) {
    console.error(tauriBuild.stdout ?? "");
    console.error(tauriBuild.stderr ?? "");
    fail("Tauri Android release Rust 构建失败");
  }
  const jniDir = join(androidDir, "app", "src", "main", "jniLibs", "arm64-v8a");
  mkdirSync(jniDir, { recursive: true });
  copyFileSync(libPath, join(jniDir, "libtidelog_lib.so"));
  console.log("==> 构建 Android arm64 release APK");
  run(
    gradlew,
    [
      "assembleArm64Release",
      "-x",
      "rustBuildArm64Release",
      "-x",
      "rustBuildUniversalRelease",
      "--console=plain",
      "--no-daemon",
    ],
    {
      cwd: androidDir,
      env: buildEnv,
      shell: process.platform === "win32",
    },
  );
}
if (!existsSync(apkPath)) fail(`未找到 release APK：${apkPath}`);

console.log("==> 校验签名与版本");
const apksigner = findApksigner();
const verify = capture(apksigner, ["verify", "--print-certs", apkPath], {
  shell: process.platform === "win32",
});
if (verify.status !== 0) {
  console.error(verify.stdout ?? "");
  console.error(verify.stderr ?? "");
  fail("APK 未正确签名（需要 release keystore）");
}
const tauriPropsPath = join(androidDir, "app", "tauri.properties");
const tauriProps = existsSync(tauriPropsPath)
  ? parseProperties(readFileSync(tauriPropsPath, "utf8"))
  : {};
const versionName = tauriProps["tauri.android.versionName"];
const versionCode = Number(tauriProps["tauri.android.versionCode"]);
if (versionName !== version) {
  fail(`APK versionName 不一致：${versionName}（期望 ${version}）`);
}
if (!Number.isInteger(versionCode) || versionCode <= 0) {
  fail(`APK versionCode 无效：${tauriProps["tauri.android.versionCode"]}`);
}
if (previousManifest && versionCode <= previousManifest.versionCode) {
  fail(
    `versionCode 未递增：${versionCode} <= ${previousManifest.versionCode}（${latestTag}）`,
  );
}

const stagingDir = join(root, "src-tauri", "target", "release", "android-release");
rmSync(stagingDir, { recursive: true, force: true });
mkdirSync(stagingDir, { recursive: true });
const assetApkName = `Tidelog_${version}_arm64.apk`;
const stagedApk = join(stagingDir, assetApkName);
copyFileSync(apkPath, stagedApk);
const size = statSync(stagedApk).size;
const sha256 = await sha256File(stagedApk);
const manifest = {
  versionName: version,
  versionCode,
  notes,
  pubDate: new Date().toISOString().replace(/\.\d{3}Z$/, "Z"),
  apkUrl: `https://github.com/${repo}/releases/download/${tag}/${assetApkName}`,
  sha256,
  size,
};
const manifestPath = join(stagingDir, "latest-android.json");
writeFileSync(manifestPath, `${JSON.stringify(manifest, null, 2)}\n`, "utf8");
console.log(`APK: ${stagedApk} (${size} bytes, versionCode ${versionCode})`);
console.log(`SHA-256: ${sha256}`);
console.log(`Manifest: ${manifestPath}`);

if (dryRun) {
  console.log("\n--dry-run：未创建 GitHub Release");
  process.exit(0);
}

console.log(`==> 创建 GitHub draft Release ${tag}`);
run("gh", [
  "release",
  "create",
  tag,
  "--repo",
  repo,
  "--draft",
  "--title",
  `Tidelog ${tag}`,
  "--notes",
  notes,
  stagedApk,
  manifestPath,
]);
const view = capture("gh", [
  "release",
  "view",
  tag,
  "--repo",
  repo,
  "--json",
  "assets",
]);
let assetCount = 0;
try {
  assetCount = JSON.parse(view.stdout).assets.length;
} catch {
  assetCount = 0;
}
if (view.status !== 0 || assetCount < 2) {
  fail(`draft ${tag} 资产不完整；请检查后删除草稿：gh release delete ${tag} --repo ${repo} --yes`);
}
console.log("==> 发布 Release");
run("gh", ["release", "edit", tag, "--repo", repo, "--draft=false"]);
console.log(`\n已发布：https://github.com/${repo}/releases/tag/${tag}`);
