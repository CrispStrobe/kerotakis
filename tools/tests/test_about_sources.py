#!/usr/bin/env python3
"""Checks for the shipped-science About attribution manifest and generated page."""

from __future__ import annotations

import copy
import hashlib
import html
import importlib.util
import pathlib
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[2]
SPEC = importlib.util.spec_from_file_location(
    "third_party_licenses", ROOT / "tools/third-party-licenses.py"
)
MODULE = importlib.util.module_from_spec(SPEC)
assert SPEC.loader
SPEC.loader.exec_module(MODULE)


class AboutSourcesTest(unittest.TestCase):
    def setUp(self) -> None:
        self.document = MODULE.load_about_sources()

    def test_manifest_is_complete_and_permissive(self) -> None:
        self.assertEqual(MODULE.validate_about_sources(self.document), [])
        ids = {source["id"] for source in self.document["source"]}
        self.assertEqual(ids, set(MODULE.ABOUT_REQUIRED_IDS))
        for forbidden in (
            "ebi-chebi-identity-slice",
            "pubchem-pug-rest-brd010",
            "usda-fdc-foundation",
            "sit-dat",
            "han-2018-q345r",
        ):
            self.assertNotIn(forbidden, ids)

    def test_missing_field_and_duplicate_id_are_refused(self) -> None:
        broken = copy.deepcopy(self.document)
        del broken["source"][0]["attribution"]
        problems = MODULE.validate_about_sources(broken)
        self.assertTrue(any("attribution" in problem for problem in problems), problems)

        duplicate = copy.deepcopy(self.document)
        duplicate["source"].append(copy.deepcopy(duplicate["source"][0]))
        problems = MODULE.validate_about_sources(duplicate)
        self.assertTrue(any("duplicate source id" in problem for problem in problems), problems)

    def test_missing_required_source_and_share_alike_licence_are_refused(self) -> None:
        missing = copy.deepcopy(self.document)
        missing["source"] = [
            source for source in missing["source"] if source["id"] != "diffsol"
        ]
        problems = MODULE.validate_about_sources(missing)
        self.assertTrue(any("diffsol" in problem for problem in problems), problems)

        for bad_licence in ("CC-BY-SA-4.0", "CC-BY-NC-4.0", "LicenseRef-No-Licence-Granted"):
            bad = copy.deepcopy(self.document)
            bad["source"][0]["licence"] = bad_licence
            problems = MODULE.validate_about_sources(bad)
            self.assertTrue(
                any("not an allowed permissive licence" in problem for problem in problems),
                problems,
            )

    def test_rendered_section_names_every_source_with_terms_usage_and_changes(self) -> None:
        section = MODULE.scientific_sources_section(self.document)
        for expected in (
            "Scientific models and data sources / Wissenschaftliche Modelle und Datenquellen",
            "Use in Kerotakis:",
            "Verwendung in Kerotakis:",
            "Changes and limits:",
            "Änderungen und Grenzen:",
            "Terms / Bedingungen:",
            "Bounded editorial teaching constants and rules are project-authored",
        ):
            self.assertIn(expected, section)
        for source in self.document["source"]:
            self.assertIn(f'data-scientific-source="{source["id"]}"', section)
            self.assertIn(html.escape(source["name"], quote=True), section)
            self.assertIn(source["licence"], section)
            self.assertIn(source["terms_url"], section)
            self.assertIn(html.escape(source["attribution"], quote=True), section)
        for excluded in ("ChEBI", "PubChem", "CAMEO Chemicals", "SUNDIALS", "Han et al."):
            self.assertNotIn(excluded, section)

    def test_generated_bundle_matches_manifest_hash_and_records_sources(self) -> None:
        bundled = (ROOT / "web/app/public/legal/third-party-licenses.html").read_text(
            encoding="utf-8"
        )
        digest = hashlib.sha256(
            (ROOT / "provenance/about-sources.toml").read_bytes()
        ).hexdigest()
        self.assertIn(
            f'<meta name="kerotakis-about-sources-sha256" content="{digest}">', bundled
        )
        self.assertIn('id="scientific-sources"', bundled)
        for source in self.document["source"]:
            self.assertIn(f'data-scientific-source="{source["id"]}"', bundled)


if __name__ == "__main__":
    unittest.main()
