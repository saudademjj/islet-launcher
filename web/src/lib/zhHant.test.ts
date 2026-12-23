import { describe, expect, it } from "vitest";

import { addHant, rustStrings, tableIsCurrent, toHant } from "../../../scripts/zh-hant.mjs";
import { resolve, t } from "./i18n";
import { findChineseMods } from "./modNames";

const convert = (code: string) => addHant(code, "/web/src/x.tsx") ?? code;

const from = 'import { isTraditional as __hant } from "/src/lib/i18n";';

/** Runs converted code with the page in Traditional Chinese or not. */
function run(code: string, hant: boolean, names: Record<string, unknown> = {}): unknown {
  const body = convert(code).replace(from, "");
  const scope = { __hant: hant, t: (zh: string) => zh, ...names };
  return new Function(...Object.keys(scope), `return (${body});`)(...Object.values(scope));
}

describe("Traditional Chinese", () => {
  it("uses Taiwan's words, not only its characters", () => {
    expect(toHant("服务器端口已被占用，请打开设置")).toBe("伺服器連接埠已被佔用，請開啟設定");
    expect(toHant("当前运行时网络")).not.toMatch(/[当运络]/);
    expect(toHant("Sodium 0.6")).toBe("Sodium 0.6");
  });

  it("gives t() the converted text and leaves the names in it alone", () => {
    expect(convert('t("存档", "Saves")')).toBe(`${from}t(__hant ? "存檔" : "存档", "Saves")`);
    expect(run('t(`已删除「${name}」`, `Deleted "${name}"`)', true, { name: "软件" })).toBe("已刪除「软件」");
    // Nothing to add when both scripts write it the same way.
    expect(convert('t("下移", "Down")')).toBe('t("下移", "Down")');
    const nested = 't(ok ? "启用" : `${n} 个${t("模组", "mods")}`, "x")';
    expect(run(nested, true, { ok: true, n: 2 })).toBe("啟用");
    expect(run(nested, true, { ok: false, n: 2 })).toBe("2 個模組");
    expect(run(nested, false, { ok: false, n: 2 })).toBe("2 个模组");
  });

  it("runs what is inside a text once", () => {
    let calls = 0;
    expect(run('t(`已删除 ${next()}`, "Deleted")', true, { next: () => ++calls })).toBe("已刪除 1");
    expect(calls).toBe(1);
  });

  it("chooses between both outside of t()", () => {
    expect(convert('const a = { name: "钠" };')).toBe(`${from}const a = { name: (__hant ? "鈉" : "钠") };`);
    expect(convert("const a = `mod 模组 ${b}`;")).toBe(`${from}const a = \`\${__hant ? \`mod 模組 \` : \`mod 模组 \`}\${b}\`;`);
    expect(convert("const a = <b>岛</b>;")).toBe(`${from}const a = <b>{__hant ? "島" : "岛"}</b>;`);
    expect(convert('const a = <b title="岛" />;')).toBe(`${from}const a = <b title={(__hant ? "島" : "岛")} />;`);
    // An emoji takes two UTF-16 units; what follows it still lands right.
    expect(convert('const a = ["🥝", "库"];')).toBe(`${from}const a = ["🥝", (__hant ? "庫" : "库")];`);
  });

  it("keeps what is compared with or looked up as it is", () => {
    for (const code of ['const a = { "模组": 1 };', 'const a = m["模组"];', 'const a = kind === "模组";', 'const a = "模组" in m;', "const a = kind !== `模组`;", 'const a = s.includes("模组");', 'switch (a) { case "模组": }', 'type A = "模组";']) {
      expect(convert(code)).toBe(code);
    }
    expect(run('t(kind === "模组" ? "模组" : "存档", "x")', true, { kind: "模组" })).toBe("模組");
  });

  it("keeps the meaning of JSX text", () => {
    expect(convert("const a = <b>岛 &amp; 海</b>;")).toBe(`${from}const a = <b>{__hant ? <>島 &amp; 海</> : <>岛 &amp; 海</>}</b>;`);
    expect(convert("const a = <b>\n  岛\n  车\n</b>;")).toBe(`${from}const a = <b>\n  {__hant ? "島 車" : "岛 车"\n}\n</b>;`);
    expect(() => convert('const a = <b title="岛 &amp; 海" />;')).toThrow("title");
  });

  it("puts both scripts in what is searched", () => {
    expect(run('({ keywords: "mod 模组" })', false)).toEqual({ keywords: "mod 模组 mod 模組" });
    expect(run('({ keywords: `mod 模组 ${x}` })', true, { x: "钠" })).toEqual({ keywords: "mod 模组  mod 模組 钠" });
    expect(run('({ zh: "钠", aliases: ["钠优化", "Na"] })', true)).toEqual({ zh: "鈉", zhHans: "钠", aliases: ["钠优化", "鈉最佳化", "Na"] });
    expect(() => run('({ keywords: x ? t("模组", "mod") : "" })', true, { x: 1 })).toThrow("without t()");
    for (const name of ["钠", "鈉", "钠优化"]) expect(findChineseMods(name)[0]?.slug).toBe("sodium");
  });

  it("is read by the page only when chosen or when the system uses it", () => {
    expect(resolve("zh-Hant")).toBe("zh-Hant");
    expect(resolve("zh")).toBe("zh");
    // Tests run in Simplified Chinese.
    expect(t("存档", "Saves")).toBe("存档");
  });
});

describe("backend messages", () => {
  it("finds the strings Rust has, not its comments and lifetimes", () => {
    const source = [
      "// \"注释\"",
      "/* \"块\" /* 嵌套 */ */",
      "fn a<'a>(x: &'a str) { b('\"', \"一\\n二\", r#\"三\"四\"#); }",
      'const C: &str = "\\',
      '    五";',
    ].join("\n");
    expect(rustStrings(source)).toEqual(["一\n二", '三"四', "五"]);
  });

  it("says where a string has no end", () => {
    expect(() => rustStrings('let a = "一";\nlet b = "二', "a.rs")).toThrow("a.rs:2");
    expect(() => rustStrings('let b = r#"二"', "a.rs")).toThrow("a.rs:1");
  });

  it("have an up-to-date Traditional table (npm run i18n:hant)", () => {
    expect(tableIsCurrent()).toBe(true);
  });
});
