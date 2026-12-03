import test from "ava";
import type { Definition } from "../index.js";
import { compile, OpenDictionary } from "./bindings.js";

test("Attestation - exposes dated, sourced evidence", (t) => {
  const xml = `
    <dictionary>
      <entry term="承る">
        <ety>
          <sense>
            <definition value="to humbly receive">
              <attested source="日本書紀" witness="熱田本訓">
                <date when="0720" cert="low">720</date>
                <example value="今、朕大運に奉承。" />
              </attested>
            </definition>
          </sense>
        </ety>
      </entry>
    </dictionary>`;

  const [result] = new OpenDictionary(compile(xml)).lookup("承る");
  const definition = result.entry.etymologies[0].senses[0].definitions[0] as Definition;
  const [attested] = definition.attested;

  t.is(attested.source, "日本書紀");
  t.is(attested.witness, "熱田本訓");
  t.is(attested.date?.when, "0720");
  t.is(attested.date?.cert, "low");
  t.is(attested.date?.value, "720");
  t.is(attested.example?.value, "今、朕大運に奉承。");
});
