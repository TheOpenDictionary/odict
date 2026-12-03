from theopendictionary import OpenDictionary, compile


def test_etymology_exposes_typed_etymons_and_descendants():
    xml = """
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
    </dictionary>
    """
    ety = OpenDictionary(compile(xml)).lookup("Tajik")[0].entry.etymologies[0]
    assert ety.stratum == "https://example.org/strata/x"
    etymon = ety.etymons[0]
    assert (etymon.kind, etymon.bcp47, etymon.term) == ("borrowing", "fa-Arab", "تاجیک")
    assert [(t.bcp47, t.value) for t in etymon.transliterations] == [("fa-Latn", "tājīk")]
    assert [(t.bcp47, t.value) for t in etymon.translations] == [("en", "non-Turk")]
    assert (ety.descendants[0].qualifier, ety.descendants[0].bcp47) == ("learned", "ru")
