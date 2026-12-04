from theopendictionary import OpenDictionary, compile


def test_attestation_exposes_dated_sourced_evidence():
    xml = """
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
    </dictionary>
    """
    entry = OpenDictionary(compile(xml)).lookup("承る")[0].entry
    definition = next(iter(entry.etymologies[0].senses)).definitions[0]
    attested = definition.attested[0]
    assert attested.source == "日本書紀"
    assert attested.witness == "熱田本訓"
    assert (attested.date.when, attested.date.cert, attested.date.value) == ("0720", "low", "720")
    assert attested.example.value == "今、朕大運に奉承。"
