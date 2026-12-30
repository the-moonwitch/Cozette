import type { Ink } from "./pixels.ts";
import { PLAIN, type Styled } from "./text.ts";

export type Language = "rust" | "python" | "c" | "apl";

type Rule = [pattern: string, ink: Ink];

const words = (list: string) => `\\b(?:${list.split(" ").join("|")})\\b`;
const NUMBER: Rule = [String.raw`\b(?:0x[\da-fA-F]+|\d[\d_]*(?:\.\d+)?)[a-zA-Z]*\d*\b`, "rose"];
const CALL: Rule = [String.raw`\b[a-z_]\w*!?(?=\()`, "sky"];
const TYPE: Rule = [String.raw`\b[A-Z]\w*\b`, "lamp"];

const RULES: Record<Language, Rule[]> = {
  rust: [
    [String.raw`//.*`, "dim"],
    [String.raw`"(?:\\.|[^"\\\n])*"|'(?:\\.|[^'\\\n])'`, "leaf"],
    [String.raw`#!?\[.*?\]`, "dim"],
    [String.raw`'[a-z]+\b`, "rose"],
    [words("as const else enum fn for if impl in let loop match mut pub ref return self Self struct trait use where while"), "violet"],
    [words("bool char i32 str u8 u16 u32 u64 usize"), "lamp"],
    NUMBER, CALL, TYPE,
  ],
  python: [
    [String.raw`#.*`, "dim"],
    [String.raw`"""[\s\S]*?(?:"""|$)|[fr]?"(?:\\.|[^"\\\n])*"|[fr]?'(?:\\.|[^'\\\n])*'`, "leaf"],
    [String.raw`@\w+`, "rose"],
    [words("and as class def elif else for from if import in is lambda match case None not or pass return True False while with yield"), "violet"],
    NUMBER, CALL, TYPE,
  ],
  c: [
    [String.raw`//.*|/\*[\s\S]*?(?:\*/|$)`, "dim"],
    [String.raw`"(?:\\.|[^"\\\n])*"|<\w+\.h>`, "leaf"],
    [String.raw`#\w+`, "rose"],
    [words("const else for if return sizeof static struct typedef while"), "violet"],
    [words("char float int long uint32_t unsigned void"), "lamp"],
    NUMBER, CALL,
  ],
  apl: [
    [String.raw`⍝.*`, "dim"],
    [String.raw`'[^'\n]*'`, "leaf"],
    [String.raw`[⍺⍵∇]`, "lamp"],
    [String.raw`[¨⍨⍣⍤⍥⌸⌺∘⍛/⌿\\⍀.]`, "violet"],
    [String.raw`[←{}⋄()]`, "heart"],
    [String.raw`¯?\d+(?:\.\d+)?`, "rose"],
    [String.raw`[+\-×÷*⍟⌹○!?|⌈⌊⊥⊤⊣⊢=≠≤<>≥≡≢∨∧⍲⍱↑↓⊂⊃⊆⌷⍋⍒⍳⍸∊⍷∪∩~,⍪⍴⌽⊖⍉⍎⍕]`, "sky"],
  ],
};

/** Good enough for a sample; it doesn't pretend to know the grammar. */
export function highlight(text: string, language: Language): Styled {
  const rules = RULES[language];
  const pattern = new RegExp(rules.map(([source]) => `(${source})`).join("|"), "gu");
  const styles = Array.from({ length: text.length }, () => PLAIN);
  for (const match of text.matchAll(pattern)) {
    const rule = rules[match.slice(1).findIndex((group) => group !== undefined)];
    if (rule) styles.fill({ ink: rule[1] }, match.index, match.index + match[0].length);
  }
  return { text, styles };
}
