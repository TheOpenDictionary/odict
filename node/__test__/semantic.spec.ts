import test from "ava";
import { compile, OpenDictionary } from "./bindings.js";

test("Semantic - exposes typed sense relations", (t) => {
  const xml = `
    <dictionary>
      <entry term="温かい">
        <ety>
          <sense>
            <definition value="pleasantly warm" />
            <semantic kind="synonym" qualifier="approximate" term="温暖" />
            <semantic term="ほかほか" />
            <semantic kind="synonym" term="怨怪">
              <usage><geographic bcp47="nan-x-gl-hokk1242">Hokkien</geographic></usage>
            </semantic>
          </sense>
        </ety>
      </entry>
    </dictionary>`;

  const [result] = new OpenDictionary(compile(xml)).lookup("温かい");
  const { semantic } = result.entry.etymologies[0].senses[0];

  t.like(semantic[0], { term: "温暖", kind: "synonym", qualifier: "approximate" });
  t.is(semantic[1].kind, undefined); // generic related term
  t.deepEqual(semantic[2].usage, [
    { category: "geographic", value: "Hokkien", bcp47: "nan-x-gl-hokk1242" },
  ]);
});
