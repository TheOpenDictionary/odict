from theopendictionary import OpenDictionary, compile


def test_valency_exposes_governed_arguments():
    xml = """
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
    </dictionary>
    """
    entry = OpenDictionary(compile(xml)).lookup("помогать")[0].entry
    valency = next(iter(entry.etymologies[0].senses)).valency[0]
    obj, oblique = valency.arguments
    assert (obj.role, obj.case, obj.thematic, obj.optional, obj.selection) == (
        "object",
        "Dat",
        "recipient",
        False,
        ["human"],
    )
    assert (oblique.role, oblique.adposition, oblique.optional) == ("oblique", "в", True)
