from theopendictionary import OpenDictionary, compile


def test_semantic_exposes_typed_sense_relations():
    xml = """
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
    </dictionary>
    """
    entry = OpenDictionary(compile(xml)).lookup("温かい")[0].entry
    synonym, related, dialectal = next(iter(entry.etymologies[0].senses)).semantic
    assert (synonym.term, synonym.kind, synonym.qualifier) == ("温暖", "synonym", "approximate")
    assert related.kind is None
    geo = dialectal.usage[0]
    assert (geo.category, geo.value, geo.bcp47) == ("geographic", "Hokkien", "nan-x-gl-hokk1242")
