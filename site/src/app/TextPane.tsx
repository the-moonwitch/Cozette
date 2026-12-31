import { useState } from "preact/hooks";
import { Choices } from "./controls.tsx";
import { Pix } from "./Pix.tsx";
import type { Making } from "./recipe.ts";
import { Screen } from "./Screen.tsx";
import { useStored } from "./stored.ts";
import { markup, restyle } from "./text.ts";

const LEFT = `
$SCREEN$$ON_VIOLET$ \u{f015} ~/desk $VIOLET$$ON_LEAF$\u{e0b0}$SCREEN$ \u{e0a0} main $NC$$LEAF$\u{e0b0}$NC$ cat moon.rs
$DIM$/// How full it looks, from 0.0 to 1.0.$NC$
$VIOLET$pub fn$NC$ $SKY$fullness$NC$(age: $LAMP$f32$NC$) -> $LAMP$f32$NC$ {
    $VIOLET$let$NC$ turn = age / $ROSE$29.530588$NC$;
    $VIOLET$let$NC$ angle = turn * std::f32::consts::$ROSE$TAU$NC$;
    ($ROSE$1.0$NC$ - angle.$SKY$cos$NC$()) / $ROSE$2.0$NC$
}
$SCREEN$$ON_VIOLET$ \u{f015} ~/desk $VIOLET$$ON_LAMP$\u{e0b0}$SCREEN$ \u{e0a0} main ±2 $NC$$LAMP$\u{e0b0}$NC$ apl life.apl
$DIM$⍝ the game of life, in one breath$NC$
life ← {⊃$ROSE$1$NC$ ⍵∨.∧$ROSE$3 4$NC$=+/,$ROSE$¯1 0 1$NC$∘.⊖$ROSE$¯1 0 1$NC$∘.⌽⊂⍵}`;

const RIGHT = `
ABCDEFGHIJKLMNOPQRSTUVWXYZ
abcdefghijklmnopqrstuvwxyz
$ROSE$0123456789$NC$ 0O 1lI| 5S 2Z 8B
$DIM$() [] {} <> /\\ @#%^&*_+-=~$NC$
-> => != <= >= $DIM$"' \`\` .,:; !?$NC$
$LINE$╭─$NC$ tonight $LINE$───────────────╮$NC$
$LINE$│$NC$ cpu $LEAF$⣀⣀⣠⣤⣄⣀⣀$LAMP$⣠⣶⣿$HEART$⣿⣷$LAMP$⣤$LEAF$⣀⣀$NC$ 31%  $LINE$│$NC$
$LINE$│$NC$ tea $LAMP$▇▇▇▇▇▇▇▇▇▇▇$FAINT$▁▁▁▁$NC$ warm $LINE$│$NC$
$LINE$│$NC$ cat $VIOLET$▂▂▁▂▂▁▂▂▁▂▂▁▂▂▁$NC$ zzz  $LINE$│$NC$
$LINE$╰─────────────────────────╯$NC$`;

const BELOW = `
$ROSE$Zażółć gęślą jaźń$NC$   $SKY$Съешь ещё булок$NC$   $VIOLET$ξεσκεπάζω$NC$   $DIM$ðə ˈkəʊzi ˈmuːnwɪtʃ$NC$
$LEAF$いろはにほへと ちりぬるを$NC$  $LAMP$\u{f07b} \u{e5fe} \u{f1d3} \u{e606} \u{e7a8} \u{f0f4}$NC$  $HEART$♥$NC$ $LEAF$✔$NC$ $SKY$☁ $NC$ $ROSE$🐈$NC$ $LEAF$🌵$NC$ $LAMP$🍵 🌙$NC$ $SKY$📚$NC$`;

const lines = (source: string) => source.slice(1).split("\n");
const SAMPLE = markup([
  ...lines(LEFT).map((left, row) => {
    const room = 48 - markup(left).text.length;
    return `${left}${" ".repeat(room)}${lines(RIGHT)[row]}`;
  }),
  ...lines(BELOW),
].join("\n"));

/** Something to read in the font, or to type over. */
export function TextPane({ making }: { making: Making }) {
  const [content, setContent] = useState(SAMPLE);
  const [scale, setScale] = useStored("scale", 1);
  return (
    <section class="pane text" aria-labelledby="text">
      <div class="head">
        <h2 id="text"><Pix text="type here" /></h2>
        <Choices
          label="size"
          options={[1, 2, 3].map((size): [number, string] => [size, `${size}x`])}
          value={scale}
          onChange={setScale}
        />
      </div>
      <Screen
        content={content}
        onContent={(next) => setContent(restyle(content, next.text))}
        lookup={making.lookup}
        ligatures={making.ligatures}
        scale={making.settings.doubled ? 2 * scale : scale}
        label="sample text in your font"
      />
    </section>
  );
}
