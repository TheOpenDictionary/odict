import test from "ava";
import { compile, OpenDictionary } from "./bindings.js";

test("Etymology - exposes typed etymons and descendants", (t) => {
  const xml = `
    <dictionary>
      <entry term="Tajik">
        <ety description="From Classical Persian تاجیک" stratum="https://example.org/strata/x">
          <etymon kind="borrowing" bcp47="fa-arab" term="تاجیک">
            <transliteration bcp47="fa-Latn" value="tājīk" />
            <translation bcp47="en" value="non-Turk" />
          </etymon>
          <descendant kind="borrowing" qualifier="learned" bcp47="ru" term="таджик" />
        </ety>
      </entry>
    </dictionary>`;

  const [result] = new OpenDictionary(compile(xml)).lookup("Tajik");
  const ety = result.entry.etymologies[0];

  t.is(ety.stratum, "https://example.org/strata/x");
  t.deepEqual(ety.etymons, [
    {
      kind: "borrowing",
      bcp47: "fa-Arab",
      term: "تاجیک",
      transliterations: [{ bcp47: "fa-Latn", value: "tājīk" }],
      translations: [{ bcp47: "en", value: "non-Turk" }],
    },
  ]);
  t.is(ety.descendants[0].qualifier, "learned");
  t.is(ety.descendants[0].bcp47, "ru");
});
