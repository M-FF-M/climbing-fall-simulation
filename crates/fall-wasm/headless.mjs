// Offline build and loading shared by the native/Wasm comparison scripts.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

export const root = fileURLToPath(new URL("../../", import.meta.url));
const mode = ["--release", "--locked", "--offline"];

function cargo(...args) {
    return execFileSync("cargo", args, { cwd: root, encoding: "utf8", maxBuffer: 4 * 1024 * 1024 });
}

export function nativeExample(name, ...args) {
    return cargo("run", "--quiet", ...mode, "-p", "fall-core", "--example", name, "--", ...args.map(String));
}

export async function loadWasm() {
    const target = "wasm32-unknown-unknown";
    cargo("build", ...mode, "-p", "fall-wasm", "--target", target);
    const metadata = JSON.parse(cargo("metadata", "--locked", "--offline", "--no-deps", "--format-version", "1"));
    const modulePath = join(metadata.target_directory, target, "release", "fall_wasm.wasm");
    const module = await WebAssembly.compile(readFileSync(modulePath));
    assert.deepEqual(WebAssembly.Module.imports(module), [], "the headless module must run without host imports");
    return (await WebAssembly.instantiate(module)).exports;
}
