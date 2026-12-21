import test from "ava";
import type { Definition } from "../index.js";
import { compile, OpenDictionary } from "./bindings.js";

test("Pronunciation support - should parse entries with pronunciations", async (t) => {
  const xml = `
    <dictionary>
      <entry term="你好">
        <ety>
          <pronunciation lang="zh-Latn-pinyin" value="ni hao">
            <url src="./audio.mp3" />
          </pronunciation>
        </ety>
      </entry>
    </dictionary>
  `;

  const compiled = compile(xml);
  const dict = new OpenDictionary(compiled);

  const results = dict.lookup("你好");
  t.is(results.length, 1);

  const entry = results[0].entry;
  t.is(entry.etymologies.length, 1);
  t.truthy(entry.etymologies[0].pronunciations);
  t.is(entry.etymologies[0].pronunciations.length, 1);
  const lang = entry.etymologies[0].pronunciations[0].lang!;
  t.is(lang.tag, "zh-Latn-pinyin");
  t.is(lang.language, "zh");
  t.is(lang.script, "Latn");
  t.is(lang.region, undefined);
  t.deepEqual(lang.variants, ["pinyin"]);
  t.is(entry.etymologies[0].pronunciations[0].value, "ni hao");
  t.is(entry.etymologies[0].pronunciations[0].media.length, 1);
  t.is(entry.etymologies[0].pronunciations[0].media[0].src, "./audio.mp3");
});

test("Pronunciation support - should parse examples with pronunciations", async (t) => {
  const xml = `
    <dictionary>
      <entry term="example">
        <ety>
          <sense pos="n">
            <definition value="An example definition">
              <example value="An example sentence">
                <pronunciation lang="en-fonipa" value="ɪɡˈzæmpl ˈsɛntəns">
                  <url src="./example.mp3" type="audio/mpeg" />
                </pronunciation>
              </example>
            </definition>
          </sense>
        </ety>
      </entry>
    </dictionary>
  `;

  const compiled = compile(xml);
  const dict = new OpenDictionary(compiled);

  const results = dict.lookup("example");
  t.is(results.length, 1);

  const entry = results[0].entry;
  const example = (entry.etymologies[0].senses[0].definitions[0] as Definition).examples[0];

  t.truthy(example.pronunciations);
  t.is(example.pronunciations.length, 1);
  t.is(example.pronunciations[0].lang?.tag, "en-fonipa");
  t.is(example.pronunciations[0].value, "ɪɡˈzæmpl ˈsɛntəns");
  t.is(example.pronunciations[0].media.length, 1);
  t.is(example.pronunciations[0].media[0].src, "./example.mp3");
  t.is(example.pronunciations[0].media[0].mimeType, "audio/mpeg");
});

test("Pronunciation support - should handle multiple pronunciations for an entry", async (t) => {
  const xml = `
    <dictionary>
      <entry term="hello">
        <ety>
          <pronunciation lang="en-fonipa" value="həˈləʊ">
            <url src="./hello-british.mp3" />
          </pronunciation>
          <pronunciation lang="en-fonipa" value="hɛˈloʊ">
            <url src="./hello-american.mp3" />
          </pronunciation>
          <sense pos="adj">
            <definition value="A greeting" />
          </sense>
        </ety>
      </entry>
    </dictionary>
  `;

  const compiled = compile(xml);
  const dict = new OpenDictionary(compiled);

  const results = dict.lookup("hello");
  t.is(results.length, 1);

  const entry = results[0].entry;
  t.is(entry.etymologies.length, 1);
  t.is(entry.etymologies[0].pronunciations.length, 2);
  t.is(entry.etymologies[0].pronunciations[0].value, "həˈləʊ");
  t.is(entry.etymologies[0].pronunciations[1].value, "hɛˈloʊ");
});

test("Pronunciation support - should keep language tags canonical", async (t) => {
  const xml = `
    <dictionary>
      <entry term="你好">
        <ety>
          <pronunciation lang="yue-latn-jyutping" value="nei5 hou2" />
        </ety>
      </entry>
    </dictionary>
  `;

  const dict = new OpenDictionary(compile(xml));
  const [result] = dict.lookup("你好");

  t.is(result.entry.etymologies[0].pronunciations[0].lang?.tag, "yue-Latn-jyutping");
});
