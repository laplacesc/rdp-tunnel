#!/usr/bin/env node
// Generates platform token code from design/tokens.json.
//   node scripts/gen-tokens.mjs          write outputs
//   node scripts/gen-tokens.mjs --check  validate tokens and fail if outputs are stale
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const SRC = "design/tokens.json";
const SWIFT_OUT = "apps/macos/Sources/RdpTunnelApp/DesignTokens.generated.swift";
const CSS_OUT = "apps/windows/src/tokens.generated.css";
const PLATFORMS = ["mac", "win"];
const ROLES = ["neutral", "progress", "success", "warning", "danger"];
const HEX = /^#[0-9a-f]{6}([0-9a-f]{2})?$/i;
const HEADER = `DO NOT EDIT. Generated from ${SRC} by scripts/gen-tokens.mjs; edit the JSON and rerun.`;

const tokens = JSON.parse(readFileSync(join(root, SRC), "utf8"));

/** Every problem in the token file, as human-readable strings. */
export function validate(t) {
  const errors = [];
  for (const [status, role] of Object.entries(t.status ?? {})) {
    if (!ROLES.includes(role)) errors.push(`status "${status}" maps to unknown role "${role}"`);
  }
  for (const p of PLATFORMS) {
    if (!t[p]) {
      errors.push(`missing platform set "${p}"`);
      continue;
    }
    for (const [key, v] of Object.entries(t[p].color ?? {})) {
      for (const theme of ["light", "dark"]) {
        if (!HEX.test(v?.[theme] ?? "")) errors.push(`${p}: color "${key}" has no valid ${theme} value`);
      }
    }
    for (const role of ROLES) {
      for (const suffix of ["", ".bg", ".border"]) {
        if (!t[p].color?.[`role.${role}${suffix}`]) errors.push(`${p}: missing color "role.${role}${suffix}"`);
      }
    }
  }
  if (t.mac && t.win) {
    for (const group of ["color", "font", "type", "radius", "space"]) {
      const mac = Object.keys(t.mac[group] ?? {});
      const win = Object.keys(t.win[group] ?? {});
      for (const k of mac) if (!win.includes(k)) errors.push(`win: missing ${group} "${k}" (defined in mac)`);
      for (const k of win) if (!mac.includes(k)) errors.push(`mac: missing ${group} "${k}" (defined in win)`);
    }
  }
  return errors;
}

const camel = (key) => key.replace(/[.-](\w)/g, (_, c) => c.toUpperCase());
const kebab = (key) => key.replace(/\./g, "-").replace(/([a-z])([A-Z])/g, "$1-$2").toLowerCase();
const rgba = (hex) => {
  const n = (i) => parseInt(hex.slice(i, i + 2), 16);
  return { r: n(1), g: n(3), b: n(5), a: hex.length === 9 ? n(7) / 255 : 1 };
};
const num = (x) => (Number.isInteger(x) ? String(x) : String(+x.toFixed(3)));
const SWIFT_WEIGHT = { 400: ".regular", 500: ".medium", 600: ".semibold", 700: ".bold" };

function swift(t) {
  const m = t.mac;
  const lines = [
    `// ${HEADER}`,
    "import AppKit",
    "import SwiftUI",
    "",
    "enum StatusRole {",
    `    case ${ROLES.join(", ")}`,
    "}",
    "",
    "/// macOS token set. Colors resolve against the effective appearance, so `NSApp.appearance` switches every view live.",
    "enum DesignTokens {",
  ];
  for (const [key, v] of Object.entries(m.color)) {
    const l = rgba(v.light);
    const d = rgba(v.dark);
    lines.push(
      `    static let ${camel(key)} = dynamic(light: (${l.r}, ${l.g}, ${l.b}, ${num(l.a)}), dark: (${d.r}, ${d.g}, ${d.b}, ${num(d.a)}))`
    );
  }
  lines.push("");
  for (const [key, v] of Object.entries(m.type)) {
    const design = v.mono ? ", design: .monospaced" : "";
    lines.push(`    static let font${camel("." + key)} = Font.system(size: ${num(v.size)}, weight: ${SWIFT_WEIGHT[v.weight]}${design})`);
  }
  lines.push("");
  for (const [key, v] of Object.entries(m.radius)) lines.push(`    static let radius${camel("." + key)}: CGFloat = ${num(v)}`);
  for (const [key, v] of Object.entries(m.space)) lines.push(`    static let space${camel("." + key)}: CGFloat = ${num(v)}`);
  lines.push("");
  lines.push("    /// Status → role, keyed by the core's snake_case state name.");
  lines.push("    static let statusRole: [String: StatusRole] = [");
  for (const [status, role] of Object.entries(t.status)) lines.push(`        "${status}": .${role},`);
  lines.push("    ]");
  lines.push("");
  lines.push("    static func color(_ role: StatusRole) -> Color {");
  lines.push("        switch role {");
  for (const r of ROLES) lines.push(`        case .${r}: return role${camel("." + r)}`);
  lines.push("        }");
  lines.push("    }");
  lines.push("");
  lines.push("    static func background(_ role: StatusRole) -> Color {");
  lines.push("        switch role {");
  for (const r of ROLES) lines.push(`        case .${r}: return role${camel("." + r)}Bg`);
  lines.push("        }");
  lines.push("    }");
  lines.push("");
  lines.push("    static func border(_ role: StatusRole) -> Color {");
  lines.push("        switch role {");
  for (const r of ROLES) lines.push(`        case .${r}: return role${camel("." + r)}Border`);
  lines.push("        }");
  lines.push("    }");
  lines.push("");
  lines.push("    private typealias RGBA = (r: CGFloat, g: CGFloat, b: CGFloat, a: CGFloat)");
  lines.push("");
  lines.push("    private static func dynamic(light: RGBA, dark: RGBA) -> Color {");
  lines.push("        Color(nsColor: NSColor(name: nil) { appearance in");
  lines.push("            let c = appearance.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua ? dark : light");
  lines.push("            return NSColor(srgbRed: c.r / 255, green: c.g / 255, blue: c.b / 255, alpha: c.a)");
  lines.push("        })");
  lines.push("    }");
  lines.push("}");
  return lines.join("\n") + "\n";
}

function css(t) {
  const w = t.win;
  const vars = (theme) => Object.entries(w.color).map(([k, v]) => `  --${kebab(k)}: ${v[theme].toLowerCase()};`);
  const indent = (ls) => ls.map((l) => "  " + l);
  const statics = [
    ...Object.entries(w.font).map(([k, v]) => `  --${kebab(k).replace(/^family-/, "font-")}: ${v};`),
    ...Object.entries(w.type).flatMap(([k, v]) => [
      `  --type-${kebab(k)}-size: ${num(v.size)}px;`,
      `  --type-${kebab(k)}-weight: ${v.weight};`,
    ]),
    ...Object.entries(w.radius).map(([k, v]) => `  --radius-${kebab(k)}: ${num(v)}px;`),
    ...Object.entries(w.space).map(([k, v]) => `  --space-${kebab(k)}: ${num(v)}px;`),
  ];
  const out = [
    `/* ${HEADER} */`,
    "",
    "/* Light (default). */",
    ":root {",
    "  color-scheme: light;",
    ...vars("light"),
    ...statics,
    "}",
    "",
    "/* Dark: OS preference unless the user forced light (data-theme set by the frontend). */",
    "@media (prefers-color-scheme: dark) {",
    '  :root:not([data-theme="light"]) {',
    "    color-scheme: dark;",
    ...indent(vars("dark")),
    "  }",
    "}",
    "",
    "/* Dark: explicit choice. */",
    ':root[data-theme="dark"] {',
    "  color-scheme: dark;",
    ...vars("dark"),
    "}",
    "",
    "/* Status → role: elements with data-status get --status-fg/-bg/-border. */",
  ];
  for (const [status, role] of Object.entries(t.status)) {
    out.push(
      `[data-status="${status}"] {`,
      `  --status-fg: var(--role-${role});`,
      `  --status-bg: var(--role-${role}-bg);`,
      `  --status-border: var(--role-${role}-border);`,
      "}"
    );
  }
  return out.join("\n") + "\n";
}

const errors = validate(tokens);
if (errors.length) {
  console.error(`${SRC} is invalid:\n  ${errors.join("\n  ")}`);
  process.exit(1);
}

const outputs = { [SWIFT_OUT]: swift(tokens), [CSS_OUT]: css(tokens) };
if (process.argv.includes("--check")) {
  const stale = Object.entries(outputs).filter(([path, content]) => {
    try {
      return readFileSync(join(root, path), "utf8") !== content;
    } catch {
      return true;
    }
  });
  if (stale.length) {
    console.error(
      `Generated token files are out of date:\n  ${stale.map(([p]) => p).join("\n  ")}\nRun: node scripts/gen-tokens.mjs`
    );
    process.exit(1);
  }
  console.log("tokens OK");
} else {
  for (const [path, content] of Object.entries(outputs)) writeFileSync(join(root, path), content);
  console.log(`wrote ${Object.keys(outputs).join(", ")}`);
}
