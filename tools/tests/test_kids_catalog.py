import importlib.util
import json
import pathlib
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[2]
SPEC = importlib.util.spec_from_file_location("kids_catalog", ROOT / "tools/kids-catalog.py")
MODULE = importlib.util.module_from_spec(SPEC)
assert SPEC.loader
SPEC.loader.exec_module(MODULE)


class KidsCatalogTests(unittest.TestCase):
    def setUp(self):
        self.document = json.loads((ROOT / "data/kids/experiments-v1.json").read_text(encoding="utf-8"))
        self.german = json.loads((ROOT / "data/kids/experiments-de-v1.json").read_text(encoding="utf-8"))

    def test_catalog_is_the_exact_audited_run(self):
        rows = MODULE.validate(self.document)
        expected = [f"K{i:02d}" for i in range(1, MODULE.CATALOG_LAST_ID + 1)]
        self.assertEqual([row["id"] for row in rows], expected)

    def test_non_computed_rows_explain_the_boundary(self):
        rows = MODULE.validate(self.document)
        self.assertTrue(all(row.get("boundary") for row in rows if row["status"] != "computed"))

    def test_progress_is_authored_independently_of_supervision(self):
        rows = MODULE.validate(self.document)
        self.assertTrue(all(row["progress"] in MODULE.ALLOWED_PROGRESS for row in rows))
        self.assertTrue(any(row["safety"] == "home" and row["progress"] == "intermediate" for row in rows))
        self.assertTrue(any(row["safety"] == "school" and row["progress"] == "advanced" for row in rows))

    def test_audited_school_gaps_have_localized_actionable_safety(self):
        rows = {row["id"]: row for row in MODULE.validate(self.document)}
        translated = {row["id"]: row for row in self.german["experiments"]}
        for kid in MODULE.SAFETY_DETAIL_REQUIRED:
            self.assertTrue(rows[kid]["safety_rationale"].strip())
            self.assertTrue(rows[kid]["safety_guidance"].strip())
            self.assertTrue(translated[kid]["safety_rationale"].strip())
            self.assertTrue(translated[kid]["safety_guidance"].strip())

    def test_representative_experiments_have_localized_structured_previews_and_exact_kits(self):
        rows = {row["id"]: row for row in MODULE.validate(self.document)}
        translated = {row["id"]: row for row in self.german["experiments"]}
        seen_kits = set()
        for kid in MODULE.STRUCTURED_PREVIEW_REQUIRED:
            row = rows[kid]
            self.assertTrue(row["recipe"] and row["procedure"] and row["observations"])
            self.assertEqual(len(translated[kid]["recipe"]), len(row["recipe"]))
            self.assertEqual(len(translated[kid]["procedure"]), len(row["procedure"]))
            self.assertEqual(len(translated[kid]["observations"]), len(row["observations"]))
            self.assertEqual(row["kits"], [MODULE.REQUIRED_KIT_BY_EXPERIMENT[kid]])
            seen_kits.update(row["kits"])
        self.assertEqual(seen_kits, MODULE.KNOWN_KITS)

    def test_every_launch_link_exists(self):
        rows = MODULE.validate(self.document)
        self.assertTrue(all((ROOT / "lessons" / row["lesson"]).is_file() for row in rows if row.get("lesson")))
        self.assertTrue(all(not row.get("lesson") and not row.get("quest") for row in rows if row["status"] in {"declined", "unreachable"}))

    def test_lemon_voltage_and_bone_boundary_are_named_honestly(self):
        rows = {row["id"]: row for row in MODULE.validate(self.document)}
        lemon = rows["K34"]
        self.assertEqual(lemon["status"], "computed")
        self.assertIn("Open-circuit", lemon["title"])
        self.assertIn("not a powered lemon battery", lemon["boundary"])
        self.assertIn("internal resistance", lemon["boundary"])
        bone = rows["K15"]
        self.assertEqual(bone["status"], "partial")
        self.assertEqual(bone["lesson"], "rubbery-bone-boundary.lab")
        self.assertIn("collagen", bone["boundary"])
        self.assertIn("calcium-phosphate", bone["boundary"])

    def test_cross_references_are_checked_against_their_sources(self):
        broken = json.loads(json.dumps(self.document))
        broken["experiments"][0]["capabilities"] = ["not-a-reviewed-prompt"]
        with self.assertRaisesRegex(ValueError, "capabilities must contain existing exact identifiers"):
            MODULE.validate(broken)

        broken = json.loads(json.dumps(self.document))
        broken["experiments"][0]["codex"] = ["not-a-codex-entry"]
        with self.assertRaisesRegex(ValueError, "codex must contain existing exact identifiers"):
            MODULE.validate(broken)

    def test_german_is_complete_and_merged_without_replacing_english(self):
        english = [row["title"] for row in self.document["experiments"]]
        merged = MODULE.add_translation(self.document, self.german)["experiments"]
        self.assertEqual([row["title"] for row in merged], english)
        self.assertTrue(all(row.get("title_de") and row.get("phenomenon_de") for row in merged))
        self.assertTrue(all(row.get("boundary_de") for row in merged if row.get("boundary")))

    def test_german_must_have_exactly_the_same_rows(self):
        broken = json.loads(json.dumps(self.german))
        broken["experiments"].pop()
        with self.assertRaisesRegex(ValueError, f"same K01 through K{MODULE.CATALOG_LAST_ID}"):
            MODULE.add_translation(self.document, broken)

    def test_source_fleet_promotions_are_runnable_and_progress_ordered(self):
        rows = {row["id"]: row for row in MODULE.validate(self.document)}
        self.assertEqual(rows["K61"]["progress"], "intermediate")
        self.assertEqual(rows["K62"]["progress"], "intermediate")
        self.assertEqual(rows["K63"]["progress"], "starter")
        self.assertEqual(rows["K61"]["lesson"], "hot-share-temperature.lab")
        self.assertEqual(rows["K62"]["lesson"], "dilute-the-current-carriers.lab")
        self.assertEqual(rows["K63"]["lesson"], "measure-twice.lab")
        self.assertEqual(rows["K64"]["progress"], "intermediate")
        self.assertEqual(rows["K66"]["progress"], "advanced")
        self.assertEqual(rows["K70"]["lesson"], "split-heat-same-temperature.lab")
        self.assertEqual(rows["K71"]["progress"], "intermediate")
        self.assertEqual(rows["K71"]["lesson"], "saline-scaling-preserves-conductivity.lab")
        self.assertEqual(rows["K72"]["progress"], "intermediate")
        self.assertEqual(rows["K72"]["lesson"], "neutral-sugars-are-conductivity-controls.lab")
        self.assertEqual(rows["K73"]["progress"], "intermediate")
        self.assertEqual(rows["K73"]["lesson"], "filter-cannot-catch-dissolved.lab")

    def test_new_conductivity_promotions_preserve_the_audited_claims(self):
        rows = {row["id"]: row for row in MODULE.validate(self.document)}
        translated = {row["id"]: row for row in self.german["experiments"]}
        self.assertIn("preserves the computed conductivity", rows["K71"]["phenomenon"])
        self.assertEqual(rows["K71"]["ingredients"], ["water", "NaCl"])
        self.assertIn("not the total size", rows["K71"]["observations"][1])
        self.assertIn("does not supply ionic charge carriers", rows["K72"]["phenomenon"])
        self.assertEqual(rows["K72"]["ingredients"], ["water", "glucose", "sucrose"])
        self.assertIn("does not predict exactly zero", rows["K72"]["boundary"])
        for kid in ("K71", "K72"):
            self.assertEqual(len(translated[kid]["procedure"]), len(rows[kid]["procedure"]))
            self.assertEqual(len(translated[kid]["observations"]), len(rows[kid]["observations"]))

    def test_protein_and_enzyme_rows_match_the_lessons_they_open(self):
        """K74-K77 expose four lessons that already shipped unlinked.

        Each row is a card for one `.lab` file, so the two must not drift
        apart: the ingredients are the ones the script adds, the quantities
        are the ones it adds them in, and the boundary is the one the
        lesson's own trailing comment states. A card that promises a
        hydrolysis the script does not run is worse than no card.
        """
        rows = {row["id"]: row for row in MODULE.validate(self.document)}
        translated = {row["id"]: row for row in self.german["experiments"]}
        lessons = {
            "K74": "heating-proteins.lab",
            "K75": "protease-and-gelatin.lab",
            "K76": "lactase-and-milk.lab",
            "K77": "lipase-and-oil.lab",
        }
        for kid, lesson in lessons.items():
            self.assertEqual(rows[kid]["lesson"], lesson)
            self.assertEqual(rows[kid]["status"], "computed")
            self.assertTrue((ROOT / "lessons" / lesson).is_file())
            # An enzyme row without its controls is a demonstration, not a
            # comparison; the wrong-enzyme vessel is why the claim is honest.
            self.assertTrue(rows[kid]["recipe"])
            self.assertTrue(rows[kid]["procedure"])
            self.assertTrue(rows[kid]["observations"])
            self.assertEqual(len(translated[kid]["procedure"]), len(rows[kid]["procedure"]))
            self.assertEqual(len(translated[kid]["observations"]), len(rows[kid]["observations"]))
            self.assertEqual(len(translated[kid]["recipe"]), len(rows[kid]["recipe"]))
        self.assertEqual(rows["K74"]["ingredients"], ["egg_white", "albumin"])
        self.assertEqual(rows["K75"]["ingredients"], ["water", "gelatin", "protease", "lactase"])
        self.assertEqual(rows["K76"]["ingredients"], ["whole_milk", "lactase", "lipase"])
        self.assertEqual(rows["K77"]["ingredients"], ["water", "vegetable_oil", "lipase", "protease"])
        # The gelatine caveat is the point of K74 and is stated on the row.
        self.assertIn("gelatine gelation", rows["K74"]["boundary"])
        self.assertIn("named peptide", rows["K75"]["boundary"])
        self.assertIn("does not claim sweetness", rows["K76"]["boundary"])
        self.assertIn("does not invent a pH fall", rows["K77"]["boundary"])

    def test_every_shipped_lesson_is_reachable_from_the_catalogue(self):
        """No `.lab` file may ship without a catalogue row pointing at it.

        This is the invariant GUI-104 exists to install. Before it, 44 of the
        113 shipped lessons were reachable only from the picker's `"more"`
        bucket, so the Research Library undercounted the product by 17% and
        nobody browsing it could find them. A lesson that lands without a row
        is not "undocumented", it is invisible, and the failure message below
        names the exact files so the next author knows what to write.
        """
        rows = MODULE.validate(self.document)
        linked = {row["lesson"] for row in rows if row.get("lesson")}
        shipped = {path.name for path in (ROOT / "lessons").glob("*.lab")}
        unreferenced = sorted(shipped - linked)
        self.assertEqual(
            unreferenced,
            [],
            "these lessons ship but no catalogue entry in "
            "data/kids/experiments-v1.json points at them, so they are "
            "invisible in the Research Library: " + ", ".join(unreferenced),
        )

    def test_newly_computed_filter_and_luminol_keep_their_honest_routes(self):
        rows = {row["id"]: row for row in MODULE.validate(self.document)}
        self.assertEqual(rows["K33"]["status"], "computed")
        self.assertEqual(rows["K33"]["lesson"], "water-filter.lab")
        self.assertEqual(rows["K33"]["quest"], "water-filter")
        self.assertEqual(rows["K33"]["capabilities"], ["aq-071"])
        self.assertEqual(rows["K33"]["codex"], ["filtering-a-precipitate"])
        self.assertEqual(rows["K59"]["status"], "computed")
        self.assertIn("absolute photon yield", rows["K59"]["boundary"])


if __name__ == "__main__":
    unittest.main()
