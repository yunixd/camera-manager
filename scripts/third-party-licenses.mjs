// Writes the license texts of everything compiled into the app to stdout.
import { execFileSync } from "node:child_process";
import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import { dirname, join } from "node:path";

const metadata = JSON.parse(
  execFileSync(
    "cargo",
    ["metadata", "--format-version", "1", "--filter-platform", "aarch64-apple-darwin"],
    { encoding: "utf8", maxBuffer: 64 * 1024 * 1024 },
  ),
);

// Follow normal dependencies only: build and dev dependencies are not shipped.
const nodes = new Map(metadata.resolve.nodes.map((node) => [node.id, node]));
const root = metadata.packages.find((p) => p.name === "camera-manager").id;
const seen = new Set();
const queue = [root];
while (queue.length > 0) {
  const id = queue.pop();
  if (seen.has(id)) continue;
  seen.add(id);
  for (const dep of nodes.get(id).deps) {
    if (dep.dep_kinds.some((k) => k.kind === null)) queue.push(dep.pkg);
  }
}

const crates = metadata.packages
  .filter((p) => seen.has(p.id) && p.source !== null)
  .map((p) => ({
    name: p.name,
    version: p.version,
    license: p.license,
    authors: p.authors,
    dir: dirname(p.manifest_path),
    source: `https://crates.io/crates/${p.name}/${p.version}`,
  }));

// Svelte is a development dependency, but its runtime ends up in the bundle.
const npmNames = ["@tauri-apps/api", "@tauri-apps/plugin-dialog", "svelte"];
const npm = npmNames.map((name) => {
  const dir = join("node_modules", name);
  const pkg = JSON.parse(readFileSync(join(dir, "package.json"), "utf8"));
  return { name, version: pkg.version, license: pkg.license, dir };
});

const packages = [...crates, ...npm].sort((a, b) => a.name.localeCompare(b.name));

function licenseFiles(dir) {
  if (!existsSync(dir)) return [];
  return readdirSync(dir)
    .filter((f) => /^(licen[cs]e|copying|notice)/i.test(f))
    .sort()
    .map((f) => join(dir, f))
    .filter((path) => statSync(path).isFile())
    .map((path) => readFileSync(path, "utf8").trim());
}

const MIT = `Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.`;

const BSD3 = `Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are met:

1. Redistributions of source code must retain the above copyright notice, this
   list of conditions and the following disclaimer.
2. Redistributions in binary form must reproduce the above copyright notice,
   this list of conditions and the following disclaimer in the documentation
   and/or other materials provided with the distribution.
3. Neither the name of the copyright holder nor the names of its contributors
   may be used to endorse or promote products derived from this software
   without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS"
AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE
FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL
DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR
SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER
CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY,
OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.`;

// Some crates declare a license but ship no file, so supply the standard text.
function standardText(p) {
  const holder = `Copyright (c) ${p.authors?.join(", ") || `the ${p.name} authors`}`;
  if (/\bMIT\b/.test(p.license)) return `${holder}\n\n${MIT}`;
  if (p.license === "BSD-3-Clause") return `${holder}\n\n${BSD3}`;
  if (p.license === "MPL-2.0") {
    const donor = packages.find((other) => other.license === "MPL-2.0" && licenseFiles(other.dir).length > 0);
    if (donor) return licenseFiles(donor.dir).join("\n\n");
  }
  throw new Error(`no license text for ${p.name} ${p.version} (${p.license})`);
}

console.log("Third-party software included in Camera Manager\n");
for (const p of packages) {
  console.log("=".repeat(72));
  console.log(`${p.name} ${p.version} (${p.license ?? "see license file"})`);
  if (p.source) console.log(`Source: ${p.source}`);
  const files = licenseFiles(p.dir);
  console.log("\n" + (files.length > 0 ? files.join("\n\n") : standardText(p)) + "\n");
}
