import type { Edit } from "../builder.ts";
import { Copy, save } from "./controls.tsx";
import { sourceOf } from "./edits.ts";
import { useFont } from "./font.ts";
import { character, hex } from "./glyph.ts";
import { Pix } from "./Pix.tsx";
import { zip } from "./zip.ts";

const REPO = "https://github.com/the-moonwitch/Cozette";

export function Export({ edits }: { edits: Edit[] }) {
  const font = useFont();
  const files = edits.map((edit) => ({
    path: sourceOf(font, edit)!.path,
    text: font.draw(edit.glyph),
    title: `${character(edit.codepoint) ?? ""} U+${hex(edit.codepoint)}`.trim(),
  }));

  return (
    <section class="export" aria-labelledby="export">
      <h2 id="export"><Pix text="send it in" scale={2} /></h2>
      {!files.length && (
        <p>change a glyph and its file will show up here.</p>
      )}
      {!!files.length && (
        <>
          <p>
            each glyph is a text file.{" "}
            {files.length === 1 ? "open the file below" : `open any of the ${files.length} files below`} to see your changes.
          </p>
          <ul class="files">
            {files.map(({ path, text, title }) => (
              <li key={path}>
                <details>
                  <summary><Pix text={title} /><code>{path}</code></summary>
                  <pre>{text}</pre>
                </details>
                <div class="buttons">
                  <Copy text={text} label="copy text" />
                  <button type="button" class="button" onClick={() => save(path.split("/").pop()!, text)}>
                    <Pix text="download" />
                  </button>
                  <a class="button" href={`${REPO}/edit/main/${path}`} target="_blank" rel="noreferrer">
                    <Pix text="edit on github" />
                  </a>
                </div>
              </li>
            ))}
          </ul>
          <button
            type="button"
            class="button strong"
            onClick={() => save("cozette-edits.zip", zip(files))}
          >
            <Pix text={files.length === 1 ? "download as zip" : `download all ${files.length} as zip`} />
          </button>
          <div class="ways">
            <div>
              <h3><Pix text="on github" /></h3>
              <ol>
                <li>click <b>copy text</b>, then <b>edit on github</b>. if github asks you to fork the repo (make your own copy), say yes.</li>
                <li>select all the text in the file on github and paste over it.</li>
                <li>click <b>commit changes</b>, then <b>propose changes</b>, then <b>create pull request</b>. please say what you changed and why.</li>
              </ol>
              <p>
                for several glyphs, unpack the zip and open your fork on github. choose <b>add file</b>, then{" "}
                <b>upload files</b>. drag in the unpacked folders so the files end up in the right places.
              </p>
            </div>
            <div>
              <h3><Pix text="with git" /></h3>
              <p>fork the repo and clone your fork. then, in its folder:</p>
              <pre>{`git switch -c my-glyphs
unzip -o ~/Downloads/cozette-edits.zip
git add glyphs variants
git commit -m "redraw a few glyphs"
git push -u origin my-glyphs`}</pre>
              <p>follow the link in the output of <code>git push</code> to open a pull request.</p>
            </div>
          </div>
        </>
      )}
    </section>
  );
}
