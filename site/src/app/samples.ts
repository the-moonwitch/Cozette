import { highlight, type Language } from "./highlight.ts";
import { markup, restyle, type Styled } from "./text.ts";

export interface Sample {
  id: string;
  title: string;
  start: Styled;
  /** What the text looks like after typing in it. */
  edit(before: Styled, text: string): Styled;
}

const terminal = (id: string, title: string, source: string): Sample => ({
  id, title, start: markup(source.slice(1)), edit: restyle,
});

const code = (id: string, title: string, language: Language, source: string): Sample => ({
  id, title, start: highlight(source.slice(1), language), edit: (_, text) => highlight(text, language),
});

export const SAMPLES: Sample[] = [
  // The same picture as img/sample.txt.
  terminal("card", "card", `
$LINE$┏━━━━━━━━━━━━━━━━━━━━━━━━━━━┓
┃ $HEART$♡$NC$        Cozette        $HEART$♡$LINE$ ┃
┡━━━━━━━━━━━━━━━━━━━━━━━━━━━┩
│ $FG$A B C D E F G H I J K L M $LINE$│   $ROSE$Pchnąć w tę łódź jeża lub
$LINE$│ $FG$N O P Q R S T U V W X Y Z $LINE$│       $ROSE$ósm skrzyń fig.
$LINE$╞═══════════════════════════╡
│    $LAMP$1 2 3 4 5 6 7 8 9 0$LINE$    │      $LAMP$Eĥoŝanĝo ĉiuĵaŭde.
$LINE$╞═══════════════════════════╡
│ $FG$a b c d e f g h i j k l m $LINE$│     $LEAF$Příliš žluťoučký kůň
$LINE$│ $FG$n o p q r s t u v w x y z $LINE$│      $LEAF$úpěl ďábelské ódy.
$LINE$├┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┤
│ $HEART$() [] {} <> ? / \\ : " ' ; $LINE$│    $SKY$Любя, съешь щипцы, —
$LINE$│ $HEART$! @ # $ % ^ & * _ = + - | $LINE$│   $SKY$вздохнёт мэр, — Кайф жгуч!
$LINE$│          $HEART$, . \` ~          $LINE$│
╰───────────────────────────╯       $FG$いろはにほへと
 $LAMP$\u{e613} \u{e613} \u{e613}                              $FG$ちりぬるを
 $LAMP$\u{e613} \u{e5fe}                               $FG$わかよたれそ
   $LINE$│  $FG$╔═══════════════╗              つねならむ
   $LINE$└──$FG$║ $LEAF$✓ ✔ $LAMP$✕ ✖ $HEART$✗ ✘ $FG$\u{e0a2} ║$LINE$▒           $FG$うゐのおくやま
      $FG$║ $LINE$\u{e0a0} \u{e0a1} \u{e0a3} \u{e0b0} \u{e0b1} \u{e0b2} \u{e0b3} $FG$║$LINE$▒             $FG$けふこえて
      $FG$╚═══════════════╝$LINE$▒           $FG$あさきゆめみし
       $LINE$▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒             $FG$ゑひもせす`),
  terminal("shell", "shell", `
$SCREEN$$ON_LINE$ \u{f015} ~/desk $LINE$$ON_LEAF$\u{e0b0}$SCREEN$ \u{e0a0} main $NC$$LEAF$\u{e0b0}$NC$ ls -l
$DIM$drwxr-xr-x$NC$  fox  $LAMP$ 3 nov$NC$  $SKY$\u{e5fe} letters$NC$
$DIM$drwxr-xr-x$NC$  fox  $LAMP$14 nov$NC$  $SKY$\u{e5fb} recipes$NC$
$DIM$-rw-r--r--$NC$  fox  $LAMP$14 nov$NC$  $LEAF$\u{f1c5} moth.png$NC$
$DIM$-rw-r--r--$NC$  fox  $LAMP$20 nov$NC$  $ROSE$\u{e7a8} lamp.rs$NC$
$DIM$-rw-r--r--$NC$  fox  $LAMP$20 nov$NC$  $LAMP$\u{e606} moon.py$NC$
$DIM$-rw-r--r--$NC$  fox  $LAMP$22 nov$NC$  \u{f48a} todo.md
$DIM$-rwxr-xr-x$NC$  fox  $LAMP$22 nov$NC$  $LEAF$\u{f489} kettle.sh$NC$

$SCREEN$$ON_LINE$ \u{f015} ~/desk $LINE$$ON_LEAF$\u{e0b0}$SCREEN$ \u{e0a0} main $NC$$LEAF$\u{e0b0}$NC$ ./kettle.sh
$DIM$filling$NC$   $LAMP$████████████████████████$NC$ $LEAF$✔$NC$
$DIM$boiling$NC$   $LAMP$███████████████▌$FAINT$░░░░░░░░$NC$ 64%

$SCREEN$$ON_LINE$ \u{f015} ~/desk $LINE$$ON_LAMP$\u{e0b0}$SCREEN$ \u{e0a0} main ±2 $NC$$LAMP$\u{e0b0}$NC$ `),
  terminal("tui", "tui", `
$LINE$╭─$NC$ files $LINE$───────────╮╭─$NC$ moon.py $LINE$───────────────────╮
│$LAMP$▾ \u{e5fe} desk$LINE$           ││ $DIM$12$NC$  $VIOLET$def$NC$ $SKY$phase$NC$(day):         $LINE$│
│$NC$  ▸ \u{e5ff} letters$LINE$      ││ $HEART$13 -  return day % 28       $LINE$│
│$NC$  ▾ \u{e5fe} recipes$LINE$      ││ $LEAF$13 +  return day % 29.53    $LINE$│
│$NC$    ├ \u{f48a} soup.md$LINE$    ││ $DIM$14$NC$                          $LINE$│
│$NC$    └ \u{f48a} bread.md$LINE$   ││ $DIM$15$NC$  $DIM$# close enough          $LINE$│
│$LEAF$  ● \u{e606} moon.py$LINE$      │╰─────────────────────────────╯
│$NC$  ○ \u{e7a8} lamp.rs$LINE$      │╭─$NC$ tonight $LINE$───────────────────╮
╰───────────────────╯│ $NC$cpu $LEAF$⣀⣀⣠⣤⣄⣀⣀$LAMP$⣠⣶⣿$HEART$⣿⣷$LAMP$⣤$LEAF$⣀⣀$NC$  31%    $LINE$│
╭─$NC$ log $LINE$─────────────╮│ $NC$tea $LAMP$▇▇▇▇▇▇▇▇▇▇▇$FAINT$▁▁▁▁$NC$  warm   $LINE$│
│$LAMP$●$NC$ 4e1f fix moon    $LINE$││ $NC$cat $VIOLET$▂▂▁▂▂▁▂▂▁▂▂▁▂▂▁$NC$  asleep $LINE$│
│$LINE$●$NC$ b7a0 add soup    $LINE$│╰─────────────────────────────╯
│$LINE$├─●$NC$ 19c3 light lamp$LINE$│
╰───────────────────╯ $DIM$↑↓ move  ⏎ open  q quit$NC$
$SCREEN$$ON_LEAF$ NORMAL $LEAF$$ON_LINE$\u{e0b0}$SCREEN$ moon.py [+] $NC$$LINE$\u{e0b0}$NC$        $LINE$\u{e0b2}$SCREEN$$ON_LINE$ 13:4 $LAMP$\u{e0b2}$SCREEN$$ON_LAMP$ 86% `),
  code("rust", "rust", "rust", `
/// How full the moon looks, from 0.0 to 1.0.
pub fn fullness(age_in_days: f32) -> f32 {
    let turn = age_in_days / 29.530588;
    (1.0 - (turn * std::f32::consts::TAU).cos()) / 2.0
}

fn main() {
    let names = ["new", "thin", "half", "fat", "full"];
    for (day, cat) in ('a'..='z').enumerate() {
        let light = fullness(day as f32);
        let name = names[(light * 4.0).round() as usize];
        println!("{cat}: {name:<5} {:>5.1}%", light * 100.0);
    }
}`),
  code("python", "python", "python", `
from dataclasses import dataclass

@dataclass
class Tea:
    name: str
    minutes: float = 3.5

    def ready(self, steeped: float) -> bool:
        """Oolong forgives you. Green does not."""
        return self.minutes <= steeped < self.minutes * 2

pot = [Tea("sencha", 1.5), Tea("assam"), Tea("mint", 7)]
print({tea.name: tea.ready(4) for tea in pot if tea != None})
# 0O 1lI| '" \`\` {}[]() ~- += != <=> 5S 2Z 8B`),
  code("c", "c", "c", `
#include <stdint.h>
#include <stdio.h>

float q_rsqrt(float number) {
    const float threehalfs = 1.5F;
    float x2 = number * 0.5F, y = number;
    long i = *(long *)&y;       // evil bit hacking
    i = 0x5f3759df - (i >> 1);  // what the fox?
    y = *(float *)&i;
    return y * (threehalfs - (x2 * y * y));
}

int main(void) {
    printf("%.3f\\n", q_rsqrt(7.0F));
    return 0;
}`),
  code("apl", "apl", "apl", `
⍝ the game of life, in one breath
life ← {⊃1 ⍵∨.∧3 4=+/,¯1 0 1∘.⊖¯1 0 1∘.⌽⊂⍵}

⍝ primes up to ⍵
primes ← {(~⍵∊⍵∘.×⍵)/⍵←1↓⍳⍵}
primes 30
2 3 5 7 11 13 17 19 23 29

⍝ the average, and is it a palindrome?
mean ← +⌿÷≢
same ← ⊢≡⌽
same 'step on no pets'
1`),
];
