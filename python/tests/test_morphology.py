from theopendictionary import OpenDictionary, compile


def first_sense(sense: str):
    xml = f'<dictionary><entry term="t"><ety>{sense}</ety></entry></dictionary>'
    entry = OpenDictionary(compile(xml)).lookup("t")[0].entry
    return next(iter(entry.etymologies[0].senses))


def test_morphology_exposes_upos_xpos_and_features():
    sense = first_sense(
        """
        <sense>
          <morphology pos="noun">
            <xpos scheme="https://www.edrdg.org/jmdict">n</xpos>
            <gender>Fem</gender>
            <number layer="psor">Plur</number>
          </morphology>
          <definition value="d" />
        </sense>
        """
    )
    m = sense.morphology
    assert m.pos == "noun"
    assert [(x.scheme, x.value) for x in m.xpos] == [("https://www.edrdg.org/jmdict", "n")]
    assert [(f.name, f.layer, f.values) for f in m.features] == [
        ("Gender", None, ["Fem"]),
        ("Number", "psor", ["Plur"]),
    ]


def test_legacy_sense_pos_is_read_as_morphology():
    sense = first_sense('<sense pos="v"><definition value="d" /></sense>')
    assert sense.morphology.pos == "verb"


def test_lexical_relations_carry_features():
    sense = first_sense(
        '<sense><lexical kind="inflection" term="ts"><morphology><number>Plur</number></morphology></lexical>'
        '<definition value="d" /></sense>'
    )
    assert [(f.name, f.values) for f in sense.lexical[0].morphology.features] == [("Number", ["Plur"])]
