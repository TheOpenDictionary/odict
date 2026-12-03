import test from "ava";
import { writeFile } from "node:fs/promises";
import { join } from "node:path";
import { tmpdir } from "node:os";
import { randomUUID } from "node:crypto";

import { compile, OpenDictionary } from "./bindings.js";

test("Form support - should handle entries with forms", async (t) => {
  const xmlContent = `
    <dictionary>
      <entry term="run">
        <ety>
          <sense>
            <definition value="To move quickly on foot." />
            <form kind="inflection" term="ran" />
            <form kind="superlative" term="running" />
            <form term="runs" />
          </sense>
        </ety>
      </entry>
    </dictionary>
  `;

  // Create a temporary file
  const tempFile = join(tmpdir(), `${randomUUID()}.xml`);
  await writeFile(tempFile, xmlContent, "utf-8");

  // Compile and load the dictionary
  const compiled = compile(xmlContent);
  const dict = new OpenDictionary(compiled);

  // Look up the entry
  const results = dict.lookup("run");

  // Check that we have one result
  t.is(results.length, 1);

  const entry = results[0].entry;

  // Get the etymology and sense
  const etymology = entry.etymologies[0];
  const sense = Object.values(etymology.senses)[0];

  // The legacy <form> element is read as <lexical> (ADR-0003)
  t.is(sense.lexical.length, 3);

  t.is(sense.lexical[0].term, "ran");
  t.is(sense.lexical[0].kind, "inflection");

  // An old morphological kind becomes `inflection` plus the feature it named
  t.is(sense.lexical[1].term, "running");
  t.is(sense.lexical[1].kind, "inflection");
  t.deepEqual(sense.lexical[1].morphology?.features, [{ name: "Degree", values: ["Sup"] }]);

  t.is(sense.lexical[2].term, "runs");
  t.is(sense.lexical[2].kind, undefined); // Optional kind is null when not specified
});

test("Lexical support - should expose kind, qualifier and usage", async (t) => {
  const xml = `
    <dictionary>
      <entry term="color">
        <ety>
          <sense>
            <usage><domain>art</domain></usage>
            <lexical kind="variant" term="colour">
              <usage><geographic bcp47="en-GB">British</geographic></usage>
            </lexical>
            <lexical kind="abbreviation" qualifier="clipping" term="col." />
            <definition value="A visual property" />
          </sense>
        </ety>
      </entry>
    </dictionary>
  `;
  const [result] = new OpenDictionary(compile(xml)).lookup("color");
  const sense = result.entry.etymologies[0].senses[0];

  t.deepEqual(sense.usage, [{ category: "domain", value: "art" }]);
  t.is(sense.lexical[0].kind, "variant");
  t.deepEqual(sense.lexical[0].usage, [{ category: "geographic", value: "British", bcp47: "en-GB" }]);
  t.is(sense.lexical[1].qualifier, "clipping");
});

test("Lemma support - should handle entries with lemma references", async (t) => {
  const xmlContent = `
    <dictionary>
      <entry term="running">
        <ety>
          <sense lemma="run">
            <definition value="To move quickly on foot." />
          </sense>
        </ety>
      </entry>
      <entry term="ran">
        <ety>
          <sense lemma="run">
            <definition value="Past tense of run." />
          </sense>
        </ety>
      </entry>
      <entry term="run">
        <form kind="past-tense" term="ran" />
        <form kind="present-participle" term="running" />
        <ety>
          <sense>
            <definition value="To move quickly on foot." />
          </sense>
        </ety>
      </entry>
    </dictionary>
  `;

  // Create a temporary file
  const tempFile = join(tmpdir(), `${randomUUID()}.xml`);
  await writeFile(tempFile, xmlContent, "utf-8");

  // Compile and load the dictionary
  const compiled = compile(xmlContent);
  const dict = new OpenDictionary(compiled);

  // Look up the entries
  const runningResults = dict.lookup("running");
  const ranResults = dict.lookup("ran");

  // Check that we have one result for each
  t.is(runningResults.length, 1);
  t.is(ranResults.length, 1);

  // Get the entries
  const runningEntry = runningResults[0].entry;
  const ranEntry = ranResults[0].entry;

  // Extract the first etymology
  const runningEtymology = runningEntry.etymologies[0];
  const ranEtymology = ranEntry.etymologies[0];

  // Get the senses (they're in an object keyed by part of speech)
  // The default part of speech is 'n' (noun) from the XML
  const runningSense = Object.values(runningEtymology.senses)[0];
  const ranSense = Object.values(ranEtymology.senses)[0];

  // Verify lemma references are on the sense objects
  t.truthy(runningSense.lemma);
  t.is(runningSense.lemma, "run");

  t.truthy(ranSense.lemma);
  t.is(ranSense.lemma, "run");
});
