import test from "ava";
import { compile, OpenDictionary } from "./bindings.js";

test("Valency - exposes governed arguments", (t) => {
  const xml = `
    <dictionary>
      <entry term="помогать">
        <ety>
          <sense>
            <definition value="to help" />
            <valency>
              <object case="Dat" thematic="recipient"><selection>human</selection></object>
              <arg role="oblique" adposition="в" optional="true" />
            </valency>
          </sense>
        </ety>
      </entry>
    </dictionary>`;

  const [result] = new OpenDictionary(compile(xml)).lookup("помогать");
  const [valency] = result.entry.etymologies[0].senses[0].valency;

  t.like(valency.arguments[0], {
    role: "object",
    case: "Dat",
    thematic: "recipient",
    optional: false,
    selection: ["human"],
  });
  t.like(valency.arguments[1], { role: "oblique", adposition: "в", optional: true });
});
