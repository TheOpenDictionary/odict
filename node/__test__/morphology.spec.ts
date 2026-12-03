import test from "ava";
import { compile, OpenDictionary } from "./bindings.js";

const lookup = (sense: string) => {
  const xml = `<dictionary><entry term="t"><ety>${sense}</ety></entry></dictionary>`;
  const [result] = new OpenDictionary(compile(xml)).lookup("t");
  return result.entry.etymologies[0].senses[0];
};

test("Morphology - exposes UPOS, xpos and features", (t) => {
  const sense = lookup(`
    <sense>
      <morphology pos="noun">
        <xpos scheme="https://www.edrdg.org/jmdict">n</xpos>
        <gender>Fem</gender>
        <number layer="psor">Plur</number>
      </morphology>
      <definition value="d" />
    </sense>`);

  t.deepEqual(sense.morphology, {
    pos: "noun",
    xpos: [{ scheme: "https://www.edrdg.org/jmdict", value: "n" }],
    features: [
      { name: "Gender", values: ["Fem"] },
      { name: "Number", layer: "psor", values: ["Plur"] },
    ],
  });
});

test("Morphology - legacy sense pos is read as morphology", (t) => {
  const sense = lookup(`<sense pos="v"><definition value="d" /></sense>`);
  t.is(sense.morphology?.pos, "verb");
});

test("Morphology - lexical relations carry features", (t) => {
  const sense = lookup(`
    <sense>
      <lexical kind="inflection" term="ts"><morphology><number>Plur</number></morphology></lexical>
      <definition value="d" />
    </sense>`);
  t.deepEqual(sense.lexical[0].morphology?.features, [{ name: "Number", values: ["Plur"] }]);
});
