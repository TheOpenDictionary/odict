import os
import tempfile
import unittest
import uuid

from theopendictionary import OpenDictionary, compile


class TestForms(unittest.TestCase):
    def test_forms(self):
        xml_content = """
        <dictionary>
          <entry term="run">
            <ety>
              <sense>
                <definition value="To move quickly on foot." />
                <form kind="superlative" term="ran" />
                <form kind="inflection" term="running" />
                <form term="runs" />
              </sense>
            </ety>
          </entry>
        </dictionary>
        """

        # Create a temporary file
        temp_dir = tempfile.gettempdir()
        temp_file = os.path.join(temp_dir, f"{uuid.uuid4()}.odict")

        try:
            # Compile XML content to bytes and create dictionary
            compiled_bytes = compile(xml_content)
            dictionary = OpenDictionary(compiled_bytes)

            # Save to file for testing
            dictionary.save(temp_file)

            # Look up the entry
            results = dictionary.lookup("run")

            # Check that we have one result
            self.assertEqual(len(results), 1)

            entry = results[0].entry

            # Access the first etymology
            etymology = entry.etymologies[0]

            # Get the first sense (they're stored in a dict by part of speech)
            sense = next(iter(etymology.senses))

            # The legacy <form> element is read as <lexical> (ADR-0003)
            self.assertEqual(len(sense.lexical), 3)

            # An old morphological kind becomes `inflection` plus the feature it named
            self.assertEqual(sense.lexical[0].term, "ran")
            self.assertEqual(sense.lexical[0].kind, "inflection")
            self.assertEqual(
                [(f.name, f.values) for f in sense.lexical[0].morphology.features],
                [("Degree", ["Sup"])],
            )

            self.assertEqual(sense.lexical[1].term, "running")
            self.assertEqual(sense.lexical[1].kind, "inflection")

            self.assertEqual(sense.lexical[2].term, "runs")
            self.assertIsNone(sense.lexical[2].kind)
        finally:
            # Clean up
            if os.path.exists(temp_file):
                os.remove(temp_file)

    def test_lexical_kind_qualifier_and_usage(self):
        xml = """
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
        """
        entry = OpenDictionary(compile(xml)).lookup("color")[0].entry
        sense = next(iter(entry.etymologies[0].senses))
        self.assertEqual([(u.category, u.value) for u in sense.usage], [("domain", "art")])
        geo = sense.lexical[0].usage[0]
        self.assertEqual((geo.category, geo.value, geo.bcp47), ("geographic", "British", "en-GB"))
        self.assertEqual(sense.lexical[1].qualifier, "clipping")


if __name__ == "__main__":
    unittest.main()
