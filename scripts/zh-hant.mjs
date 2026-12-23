#!/usr/bin/env node
/**
 * Traditional Chinese, made from the Simplified text at build time.
 *
 * Only Simplified Chinese and English are written by hand. The web UI is
 * converted as it is built (`hantPlugin`, used by vite.config.ts and
 * vitest.config.ts); the Rust messages are converted into the table
 * macros/zh-hant.tsv, which has to be regenerated after changing one:
 *
 *     npm run i18n:hant            # rewrite the table
 *     npm run i18n:hant -- --check # only say whether it is up to date
 *
 * Names a player typed are never converted: only text in the source is.
 */
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import * as OpenCC from "opencc-js/cn2t";
import { parseSync } from "vite";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const WEB = path.join(ROOT, "web", "src");
const TABLE = path.join(ROOT, "macros", "zh-hant.tsv");
const HAN = /[\u3400-\u9fff]/;

/**
 * Words the Taiwan dictionary leaves alone or gets wrong here, as they read
 * after its conversion. Minecraft's own zh_tw file decides game terms.
 */
const TERMS = [
  ["埠", "連接埠"],
  ["全域性", "全域"],
  ["擴充套件", "擴充"],
  ["高階", "進階"],
  ["型別", "類型"],
  ["多型", "多態"],
  ["畫素", "像素"],
  ["映象", "鏡像"],
  ["安裝映象", "安裝映像檔"],
  ["更新映象", "更新映像檔"],
  ["準備映象", "準備映像檔"],
  ["引數", "參數"],
  ["許可權", "權限"],
  ["後設資料", "中繼資料"],
  ["資原始檔", "資源檔案"],
  ["釋出", "發布"],
  ["稽核", "審核"],
  ["回撥", "回呼"],
  ["可程式設計", "可程式化"],
  ["識別符號", "識別碼"],
  ["指令碼", "腳本"],
  ["點選", "點擊"],
  ["例項", "實例"],
  ["裝置登入程式碼", "裝置登入代碼"],
  ["裝置程式碼", "裝置代碼"],
  ["語言程式碼", "語言代碼"],
  ["以下程式碼", "以下代碼"],
  ["複製程式碼", "複製代碼"],
  ["重灌", "重裝"],
  ["重新整理率", "更新率"],
  ["分割槽", "分區"],
  ["外掛", "插件"],
  ["影片設定", "顯示設定"],
  ["客戶端", "用戶端"],
  ["服務端", "伺服器端"],
  ["聯機", "連線"],
  ["賬", "帳"],
  ["臺", "台"],
  ["當前", "目前"],
  ["回車", "Enter 鍵"],
  ["官方源", "官方來源"],
  ["下載源", "下載來源"],
  ["系統托盤", "系統匣"],
  ["托盤", "系統匣"],
  ["撤銷", "復原"],
  ["口令", "密碼"],
  ["壓縮包", "壓縮檔"],
  ["執行時壓縮包", "執行環境壓縮檔"],
  ["區域網", "區域網路"],
  ["區域網路", "區域網路"],
  ["下界", "地獄"],
  ["以下界", "以下界"],
  ["末地", "終界"],
  ["末影", "終界"],
  ["生物群系", "生態域"],
  ["刷怪籠", "生怪磚"],
  ["訪問", "存取"],
  ["手柄", "手把"],
  ["反饋", "回饋"],
  ["文本", "文字"],
  ["Java 執行時", "Java 執行環境"],
  ["下載執行時", "下載執行環境"],
  ["解壓執行時", "解壓執行環境"],
  ["校驗執行時", "校驗執行環境"],
  ["查詢執行時", "查詢執行環境"],
  ["ZIP 執行時", "ZIP 執行環境"],
  ["連線聯機節點", "連上連線節點"],
  ["聯機連線", "連線"],
  ["箇舊", "個舊"],
  ["響應", "回應"],
  ["通過中轉", "透過中轉"],
  ["請通過", "請透過"],
  ["數字簽名", "數位簽章"],
  ["鑰匙串", "鑰匙圈"],
  ["回收站", "回收桶"],
  ["運行", "執行"],
  ["自定義", "自訂"],
  ["獲取", "取得"],
  ["渲染距離", "顯示距離"],
  ["數據包", "資料包"],
  ["數據", "資料"],
  ["世界線上", "世界在線上"],
  ["憑據", "憑證"],
  ["快捷方式", "捷徑"],
  ["安裝包", "安裝檔"],
  ["配置檔案", "設定檔"],
  ["資源管理器", "檔案總管"],
  ["搜索", "搜尋"],
  ["（程式碼", "（代碼"],
  ["早上好", "早安"],
  ["中午好", "午安"],
  ["下午好", "午安"],
  ["晚上好", "晚安"],
  ["全屏", "全螢幕"],
  ["視場角", "視野"],
  ["更新源", "更新來源"],
  ["併為", "並為"],
  ["常規", "一般"],
  ["小貼士", "小提示"],
  ["重定向", "重新導向"],
];

const convert = OpenCC.Converter({ from: "cn", to: "twp" });
const fixTerms = OpenCC.CustomConverter(TERMS);

export function toHant(text) {
  return HAN.test(text) ? fixTerms(convert(text)) : text;
}

// ---------------------------------------------------------------- web UI

/** Whether players see text from this file (relative to web/src). */
export function isProductionUi(rel) {
  return !(rel.startsWith("dev/") || rel.startsWith("test/") || rel.includes(".test."));
}

/** Object properties that are only searched in: they hold both scripts. */
const SEARCHED = ["keywords", "aliases"];

/** Whether this literal is a key or something to compare with, which has to
 * stay as it is, not text to show. */
function isKey(node, parent) {
  switch (parent?.type) {
    case "Property":
    case "PropertyDefinition":
      return parent.key === node;
    case "MemberExpression":
      return parent.property === node;
    case "BinaryExpression":
      return /^(?:[!=]==?|in)$/.test(parent.operator);
    case "SwitchCase":
      return parent.test === node;
    case "CallExpression":
      return parent.callee.type === "MemberExpression" && /^(?:includes|indexOf|startsWith|endsWith|split|get|has)$/.test(parent.callee.property.name ?? "");
    case "TSLiteralType":
      return true;
    default:
      return false;
  }
}

/** JSX text as an expression that shows the same. */
function jsxText(text) {
  // Only JSX itself reads "&amp;"; elsewhere a string will do, which is what
  // some components want for their children.
  return text.includes("&") ? `<>${text}</>` : JSON.stringify(text.split(/\s*\n\s*/).join(" "));
}

/**
 * Adds the Traditional text to a module's source: Chinese in it, in `t` or
 * outside of it, becomes a choice between both, and what is only searched in
 * gets both. Returns null when there is nothing to convert.
 */
export function addHant(code, file) {
  if (!HAN.test(code)) return null;
  const { program, errors } = parseSync(file, code);
  if (errors.length > 0) return null; // The compiler reports it better.
  let choices = false;

  const isText = (node) =>
    (node.type === "Literal" && typeof node.value === "string") || node.type === "TemplateElement" || node.type === "JSXText";

  // The source of [start, end) with the changes below `nodes` made. Modes:
  // "code" outside of t, "zh" its first argument, "hant" the converted copy
  // of that, "en" its second argument.
  const render = (nodes, start, end, mode) => {
    const edits = [];
    // `searched` is the one of SEARCHED the node is in.
    const visit = (node, parent, searched) => {
      if (!node || typeof node !== "object") return;
      if (Array.isArray(node)) return node.forEach((item) => visit(item, parent, searched));
      if (node.type === "CallExpression" && node.callee.type === "Identifier" && node.callee.name === "t" && node.arguments.length === 2) {
        // One language's words would be all that is found.
        if (searched) throw new Error(`${file}: ${searched} hold every language's words; write them without t().`);
        const [zh, en] = node.arguments;
        const plain = render(zh, zh.start, zh.end, "zh");
        const hant = render(zh, zh.start, zh.end, "hant");
        if (hant !== plain) choices = true;
        // Not one more argument: what is in it must only run once.
        edits.push([node.start, node.end, `t(${hant === plain ? plain : `__hant ? ${hant} : ${plain}`}, ${render(en, en.start, en.end, "en")})`]);
        return;
      }
      if (node.type === "TemplateLiteral" && isKey(node, parent)) return visit(node.expressions, node);
      if (isText(node)) {
        const raw = code.slice(node.start, node.end);
        const converted = mode === "hant" || mode === "code" ? toHant(raw) : raw;
        if (converted === raw || isKey(node, parent)) return;
        if (mode === "hant") {
          edits.push([node.start, node.end, converted]);
          return;
        }
        if (searched) {
          if (node.type === "Literal") {
            edits.push([node.end, node.end, searched === "aliases" ? `, ${converted}` : ` + " " + ${converted}`]);
          } else {
            const end = code.indexOf(node.value.raw, node.start) + node.value.raw.length;
            edits.push([end, end, ` ${toHant(node.value.raw)}`]);
          }
          return;
        }
        choices = true;
        if (node.type === "Literal") {
          const attribute = parent?.type === "JSXAttribute";
          if (attribute && /[&\\\n]/.test(raw)) throw new Error(`${file}: write ${parent.name.name}=${raw} as {"…"}; JSX reads & and \\ in it differently.`);
          const choice = `(__hant ? ${converted} : ${raw})`;
          // The mod names are both shown and searched.
          const both = parent?.type === "Property" && parent.key.name === "zh" ? `, zhHans: ${raw}` : "";
          edits.push([node.start, node.end, attribute ? `{${choice}}` : choice + both]);
        } else if (node.type === "TemplateElement") {
          // Some parsers count the ` or ${ } around it in the range.
          const at = code.indexOf(node.value.raw, node.start);
          const text = node.value.raw;
          edits.push([at, at + text.length, `\${__hant ? \`${toHant(text)}\` : \`${text}\`}`]);
        } else {
          const text = raw.trim();
          const at = node.start + raw.indexOf(text);
          // As many lines as before, so the ones after it keep their numbers.
          edits.push([at, at + text.length, `{__hant ? ${jsxText(toHant(text))} : ${jsxText(text)}${text.replace(/[^\n]/g, "")}}`]);
        }
        return;
      }
      if (mode === "code" && node.type === "Property" && SEARCHED.includes(node.key.name)) searched = node.key.name;
      for (const key in node) {
        if (key !== "type" && key !== "start" && key !== "end" && key !== "range" && key !== "loc") visit(node[key], node, searched);
      }
    };
    visit(nodes, null);
    let out = "";
    let at = start;
    for (const [from, to, text] of edits.sort((a, b) => a[0] - b[0])) {
      out += code.slice(at, from) + text;
      at = to;
    }
    return out + code.slice(at, end);
  };

  const out = render(program.body, 0, code.length, "code");
  if (out === code) return null;
  // On the first line, so every line keeps its number.
  return choices ? `import { isTraditional as __hant } from "/src/lib/i18n";${out}` : out;
}

/** Vite plugin: the UI's Chinese gains its Traditional form while building. */
export function hantPlugin() {
  return {
    name: "islet-zh-hant",
    enforce: "pre",
    transform(code, id) {
      const file = id.split("?")[0];
      const rel = path.relative(WEB, file).replace(/\\/g, "/");
      if (!/\.tsx?$/.test(file) || rel.startsWith("..") || rel === "lib/i18n.ts" || !isProductionUi(rel)) return null;
      const out = addHant(code, file);
      return out === null ? null : { code: out, map: null };
    },
  };
}

// ----------------------------------------------------------------- Rust

/** The values of the string literals in Rust source, comments left out. */
export function rustStrings(source, file = "Rust source") {
  const found = [];
  let i = 0;
  const unended = (at) => new Error(`${file}:${source.slice(0, at).split("\n").length}: a string without an end`);
  while (i < source.length) {
    const rest = source.slice(i, i + 2);
    if (rest === "//") {
      const end = source.indexOf("\n", i);
      i = end < 0 ? source.length : end;
    } else if (rest === "/*") {
      let depth = 1;
      i += 2;
      while (i < source.length && depth > 0) {
        if (source.startsWith("/*", i)) { depth++; i += 2; }
        else if (source.startsWith("*/", i)) { depth--; i += 2; }
        else i++;
      }
    } else if (source[i] === "'") {
      // A character ('"', '\'', '中') or a lifetime ('static).
      const char = /^'(?:\\(?:u\{[0-9a-fA-F_]+\}|x[0-9a-fA-F]{2}|.)|[^\\'])'/u.exec(source.slice(i, i + 16));
      i += char ? char[0].length : 1;
    } else if (source[i] === "r" && !/[A-Za-z0-9_]/.test(source[i - 1] === "b" ? source[i - 2] ?? "" : source[i - 1] ?? "") && /^r#*"/.test(source.slice(i, i + 12))) {
      const hashes = /^r(#*)"/.exec(source.slice(i, i + 12))[1];
      const start = i + 2 + hashes.length;
      const end = source.indexOf(`"${hashes}`, start);
      if (end < 0) throw unended(i);
      found.push(source.slice(start, end));
      i = end + 1 + hashes.length;
    } else if (source[i] === '"') {
      let end = i + 1;
      while (end < source.length && source[end] !== '"') end += source[end] === "\\" ? 2 : 1;
      if (end >= source.length) throw unended(i);
      found.push(unescapeRust(source.slice(i + 1, end)));
      i = end + 1;
    } else {
      i++;
    }
  }
  return found;
}

/** What `"…"` holds, as macros/src/lib.rs works it out. */
function unescapeRust(raw) {
  const simple = { n: "\n", t: "\t", r: "\r", 0: "\0", "\\": "\\", '"': '"', "'": "'" };
  return raw
    .replace(/\r\n/g, "\n")
    .replace(/\\(?:u\{([0-9a-fA-F_]+)\}|x([0-9a-fA-F]{2})|\n\s*|(.))/gs, (all, unicode, hex, one) => {
      if (unicode) return String.fromCodePoint(parseInt(unicode.replace(/_/g, ""), 16));
      if (hex) return String.fromCharCode(parseInt(hex, 16));
      return one === undefined ? "" : simple[one] ?? all;
    });
}

function walk(dir, match, out = []) {
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) walk(full, match, out);
    else if (match(entry.name)) out.push(full);
  }
  return out;
}

const escapeCell = (text) => text.replace(/\\/g, "\\\\").replace(/\n/g, "\\n").replace(/\t/g, "\\t").replace(/\r/g, "\\r");

/** The table of the Rust messages: Simplified, tab, Traditional. */
export function rustTable() {
  const strings = new Set();
  for (const dir of ["src", "src-tauri/src"]) {
    for (const file of walk(path.join(ROOT, dir), (name) => name.endsWith(".rs") && !/^(property_)?tests\.rs$/.test(name))) {
      const source = fs.readFileSync(file, "utf8").replace(/\r\n/g, "\n");
      for (const text of rustStrings(source.split(/^#\[cfg\(test\)\]\n(?:#\[.*\]\n)*mod \w+ \{/m)[0], path.relative(ROOT, file))) {
        if (toHant(text) !== text) strings.add(text);
      }
    }
  }
  return [...strings].sort().map((text) => `${escapeCell(text)}\t${escapeCell(toHant(text))}\n`).join("");
}

/** Whether macros/zh-hant.tsv matches the source. */
export function tableIsCurrent() {
  return fs.existsSync(TABLE) && fs.readFileSync(TABLE, "utf8").replace(/\r\n/g, "\n") === rustTable();
}

// ------------------------------------------------------------------ font

/** The characters the web UI shows in Traditional Chinese, for the pixel font. */
export function hantUiChars(webDir = WEB) {
  const chars = new Set();
  for (const file of walk(webDir, (name) => /\.tsx?$/.test(name))) {
    const rel = path.relative(webDir, file).replace(/\\/g, "/");
    if (rel === "api/mock.ts" || !isProductionUi(rel)) continue;
    const code = fs.readFileSync(file, "utf8");
    for (const ch of addHant(code, file) ?? "") {
      if (ch.codePointAt(0) > 0x2000) chars.add(ch);
    }
  }
  return chars;
}

if (process.argv[1] && fs.realpathSync(process.argv[1]) === fs.realpathSync(fileURLToPath(import.meta.url))) {
  if (process.argv.includes("--web-chars")) {
    process.stdout.write([...hantUiChars()].sort().join(""));
  } else if (process.argv.includes("--check")) {
    if (!tableIsCurrent()) {
      console.error("error: macros/zh-hant.tsv is out of date; run npm run i18n:hant");
      process.exit(1);
    }
    console.log("ok: macros/zh-hant.tsv is up to date");
  } else {
    const table = rustTable();
    fs.writeFileSync(TABLE, table);
    console.log(`${table.split("\n").length - 1} messages -> macros/zh-hant.tsv`);
  }
}
