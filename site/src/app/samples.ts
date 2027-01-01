import { markup, type Styled } from "./text.ts";

const CODE = `
$DIM$/// How full it looks, from 0.0 to 1.0.$NC$
$VIOLET$pub fn$NC$ $SKY$fullness$NC$(age: $LAMP$f32$NC$) -> $LAMP$f32$NC$ {
    $VIOLET$let$NC$ turn = age / $ROSE$29.530588$NC$;
    $VIOLET$let$NC$ angle = turn * std::f32::consts::$ROSE$TAU$NC$;
    ($ROSE$1.0$NC$ - angle.$SKY$cos$NC$()) / $ROSE$2.0$NC$
}`.slice(1);

const PROMPT = "$SCREEN$$ON_VIOLET$ \u{f015} ~/desk $VIOLET$$ON_LEAF$\u{e0b0}$SCREEN$ \u{e0a0} main $NC$$LEAF$\u{e0b0}$NC$";
const DIRTY = "$SCREEN$$ON_VIOLET$ \u{f015} ~/desk $VIOLET$$ON_LAMP$\u{e0b0}$SCREEN$ \u{e0a0} main ±2 $NC$$LAMP$\u{e0b0}$NC$";

const APL = `
$DIM$⍝ conway's game of life$NC$
life ← {⊃$ROSE$1$NC$ ⍵∨.∧$ROSE$3 4$NC$=+/,$ROSE$¯1 0 1$NC$∘.⊖$ROSE$¯1 0 1$NC$∘.⌽⊂⍵}`.slice(1);

const LETTERS = `
ABCDEFGHIJKLMNOPQRSTUVWXYZ
abcdefghijklmnopqrstuvwxyz
$ROSE$0123456789$NC$ 0O 1lI| 5S 2Z 8B
$DIM$() [] {} <> /\\ @#%^&*_+-=~$NC$
-> => != <= >= $DIM$"' \`\` .,:; !?$NC$`.slice(1);

const PANEL = `
$LINE$╭─$NC$ tonight $LINE$────────────────╮$NC$
$LINE$│$NC$ cpu $LEAF$⣀⣀⣠⣤⣄⣀⣀$LAMP$⣠⣶⣿$HEART$⣿⣷$LAMP$⣤$LEAF$⣀⣀$NC$ 31%  $LINE$│$NC$
$LINE$│$NC$ tea $LAMP$▇▇▇▇▇▇▇▇▇▇▇$FAINT$▁▁▁▁$NC$ warm $LINE$│$NC$
$LINE$│$NC$ cat $VIOLET$▂▂▁▂▂▁▂▂▁▂▂▁▂▂▁$NC$ zzz  $LINE$│$NC$
$LINE$╰──────────────────────────╯$NC$`.slice(1);

const LANGUAGES = `
$ROSE$Zażółć gęślą jaźń$NC$
$SKY$Съешь ещё булок$NC$
$VIOLET$ξεσκεπάζω$NC$
$DIM$ðə ˈkəʊzi ˈmuːnwɪtʃ$NC$
$LEAF$いろはにほへと ちりぬるを$NC$`.slice(1);

const ICONS = "$LAMP$\u{f07b} \u{e5fe} \u{f1d3} \u{e606} \u{e7a8} \u{f0f4}$NC$";
const EMOJI = "$ROSE$🐈$NC$ $LEAF$🌵$NC$ $LAMP$🍵 🌙$NC$ $SKY$📚$NC$";

const shell = `${PROMPT} cat moon.rs\n${CODE}\n${DIRTY} apl life.apl\n${APL}`;
const plot = `${PROMPT} apl life.apl\n${APL}\n\n${PANEL}`;

/** Puts two texts next to each other. */
function beside(left: string, right: string): string {
  const others = right.split("\n");
  return left.split("\n").map((line, row) => {
    const room = 48 - markup(line).text.length;
    return line + " ".repeat(room) + (others[row] ?? "");
  }).join("\n");
}

const [poems, kana] = [LANGUAGES.split("\n").slice(0, -1).join("   "), LANGUAGES.split("\n").at(-1)];

/** What can be in the text field to begin with. */
export const SAMPLES: [name: string, content: Styled][] = [
  ["everything", markup(`${beside(shell, `${LETTERS}\n${PANEL}`)}
${poems}
${kana}  ${ICONS}  $HEART$♥$NC$ $LEAF$✔$NC$ $SKY$☁ $NC$ ${EMOJI}`)],
  ["code", markup(CODE)],
  ["shell", markup(plot)],
  ["letters", markup(LETTERS)],
  ["languages", markup(LANGUAGES)],
];

/** What the page shows off with. */
export const SHOWN = {
  letters: markup(LETTERS),
  code: markup(CODE),
  shell: markup(plot),
  languages: markup(LANGUAGES),
  pictures: markup(`${EMOJI} $HEART$♥$NC$ $SKY$☁ $NC$\n${ICONS}`),
  style: markup("cozy 1977 -> !="),
  everything: markup("Aя あ ∞ ♥"),
  emoji: markup(EMOJI),
  icons: markup(ICONS),
};
