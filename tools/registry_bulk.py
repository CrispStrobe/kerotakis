#!/usr/bin/env python3
"""WS-A bulk reagent import: data/registry/bulk/reagents-v1.tsv -> data/registry/bulk-reagents-v1.json.

Every field of every row carries a precision/source tier:
  primary          - a value read from (or computed exactly from) a primary table
  secondary_quoted - a primary-table value as reproduced in a compilation (CRC)
  estimated        - an estimate, always with the named method

The script also writes the DE/FR display names into the core i18n catalogues
and the web locale bundles (idempotent, between/after fixed markers), and
refuses rows that would collide with the curated registry.

  python3 tools/registry_bulk.py           # regenerate
  python3 tools/registry_bulk.py --check   # fail if anything is out of date
"""
import json, math, re, sys, pathlib

ROOT = pathlib.Path(__file__).resolve().parent.parent
TSV = ROOT / "data/registry/bulk/reagents-v1.tsv"
OUT = ROOT / "data/registry/bulk-reagents-v1.json"
CURATED = ROOT / "data/registry/registry-source-v1.json"

# IUPAC/CIAAW 2021 standard atomic weights (abridged/conventional values).
WEIGHTS = {
    "H": 1.008, "Li": 6.94, "B": 10.81, "C": 12.011, "N": 14.007, "O": 15.999, "F": 18.998,
    "Na": 22.990, "Mg": 24.305, "Al": 26.982, "Si": 28.085, "P": 30.974, "S": 32.06,
    "Cl": 35.45, "K": 39.098, "Ca": 40.078, "Ti": 47.867, "Cr": 51.996, "Mn": 54.938,
    "Fe": 55.845, "Co": 58.933, "Ni": 58.693, "Cu": 63.546, "Zn": 65.38, "Br": 79.904,
    "Sr": 87.62, "Mo": 95.95, "Ag": 107.87, "Sn": 118.71, "I": 126.90, "Ba": 137.33,
    "Pb": 207.2, "Bi": 208.98,
}

SOURCES = {
    "iupac-ciaaw-2021": "Molar mass: sum of the IUPAC/CIAAW 2021 standard atomic weights (abridged values) over the formula unit, computed by tools/registry_bulk.py.",
    "crc-97": "CRC Handbook of Chemistry and Physics, 97th ed. (2016), 'Physical Constants of Inorganic Compounds' / 'Physical Constants of Organic Compounds' and 'Aqueous Solubility of Inorganic Compounds at Various Temperatures'.",
    "nbs-1982-via-crc": "D. D. Wagman et al., The NBS tables of chemical thermodynamic properties, J. Phys. Chem. Ref. Data 11, Suppl. 2 (1982), as reproduced in CRC Handbook 97th ed., 'Standard Thermodynamic Properties of Chemical Substances' (298.15 K, 1 bar).",
    "nbs-1982": "D. D. Wagman et al., The NBS tables of chemical thermodynamic properties, J. Phys. Chem. Ref. Data 11, Suppl. 2 (1982), doi:10.18434/M32124 (298.15 K, 1 bar). Single values read from the scanned pages: docs/constants-checked-20261222.md.",
    "goldberg-tewari-1989": "R. N. Goldberg and Y. B. Tewari, J. Phys. Chem. Ref. Data 18 (1989) 809, Table 11 (single values), https://srd.nist.gov/jpcrdreprint/1.555831.pdf",
    "danil-de-namor-2022": "A. F. Danil de Namor and others, Int. J. Mol. Sci. 23 (2022) 11750, CC BY 4.0, https://pmc.ncbi.nlm.nih.gov/articles/PMC9569790/ . Solubility 0.0220 mol/L at 25 C; the heat of solution is the value the paper quotes from Apelblat and others' solubilities.",
    "ict-4-1928": "International Critical Tables, vol. IV (1928), J. N. Bronsted, Solubility of salts, p. 240: potassium phosphate 9.1 mol/kg of water at 25 C, public domain, https://archive.org/details/international-critical-tables_1928_4",
    "ict-5-1929": "International Critical Tables, vol. V (1929), Heats of solution of organic substances, Table 1, pp. 148-150, public domain, https://archive.org/details/international-critical-tables_1929_5",
    "ict-5-1929-salts": "F. R. Bichowsky, Thermochemistry, International Critical Tables, vol. V (1929), pp. 169-212, public domain, https://archive.org/details/international-critical-tables_1929_5 . Heats of solution of the hydrates near 18 C; the phosphate's 61 kJ/mol less 14 for its hydrolysis in that solution, from the NBS tables: docs/constants-checked-20261223.md.",
    "granberg-1999": "R. A. Granberg and A. C. Rasmuson, Solubility of Paracetamol in Pure Solvents, J. Chem. Eng. Data 44 (1999) 1391-1395, doi:10.1021/je990124v: the slope of its solubility in water between 0 and 30 C",
    "seidell-1919": "A. Seidell, Solubilities of Inorganic and Organic Compounds, 2nd ed. (Van Nostrand, New York, 1919), public domain, https://archive.org/details/2ndsolubilitieso00seiduoft . Temperatures of the single values: docs/constants-checked-20261222.md.",
    "kopp-1865": "Estimate: Kopp's rule (Neumann-Kopp additivity of tabulated atomic heat capacities, H. Kopp, Ann. Chem. Pharm. Suppl. 3 (1864-65) 1, 289), applied at runtime by heat_capacity::kopp_solid_heat_capacity.",
    "chueh-swanson-1973": "Estimate: C. F. Chueh, A. C. Swanson, 'Estimation of liquid heat capacity', Can. J. Chem. Eng. 51 (1973) 596, group contributions CH3 36.82, CH2 30.38, CH 20.92, -COO- 60.67, ring CH2 25.94, ring CH 18.41, Br 37.66 J/(mol K).",
    "wikipedia-pboh2": "Wikipedia, infobox of the substance's own article (lead(II) hydroxide 7.41 g/cm3, and likewise the others), mostly citing the CRC Handbook; secondary quotation.",
    "nist-chris-acetates": "Isopropyl acetate. Liquid heat capacity 196.6 J/(mol K) at 298.15 K (Fuchs 1979): NIST Chemistry WebBook, SRD 69, https://webbook.nist.gov/cgi/cbook.cgi?ID=C108214 . Specific gravity 0.874 at 20 C and boiling point 361.7 K: USCG CHRIS manual, sheet IAC, https://cameochemicals.noaa.gov/chris/IAC.pdf . Read as search excerpts, 2026-12-23. The WebBook's melting point (241.85 K) contradicts other handbooks and is not carried.",
    "dibromides": "Densities 1.79 and 1.74 g/cm3: supplier listings, https://www.chemicalbook.com/ChemicalProductProperty_EN_CB2277103.htm and https://chemicalbook.com/ChemicalProductProperty_EN_CB3232628.htm . Melting point of (1,2-dibromoethyl)benzene 346.2 K: NIST Chemistry WebBook, SRD 69, https://webbook.nist.gov/cgi/cbook.cgi?ID=C93527&Mask=4 . Read as search excerpts, 2026-12-24.",
    "icsc": "ILO/WHO International Chemical Safety Cards, density and transitions: potassium oxide 0769, phosphorus pentoxide 0545, sulfur trioxide 1202 (beta form), chromium(VI) oxide 1194, https://chemicalsafety.ilo.org/dyn/icsc/showcard.display?p_card_id=1194&p_version=2&p_lang=en , read 2026-12-25.",
    "wikipedia-pyrosulfates": "Wikipedia, 'Potassium pyrosulfate' and 'Sodium pyrosulfate', infobox density, melting and decomposition points, read 2026-12-25; secondary quotation.",
    "wikipedia-dry-salts": "Wikipedia, read 2026-12-28; secondary quotation. Infobox: lead(II) acetate melts at 280 C, zinc acetate decomposes at 237 C. 'Potassium oxalate': decomposition above about 500 C, citing M. A. Mohamed, A. K. Galwey and S. A. Halawy, Thermochim. Acta 387 (2002) 63-74. 'Manganese oxalate': decomposes at 215 C, citing T. Ahmad and others, J. Mater. Chem. 14 (2004) 3406-3410.",
    "nist-round-robin-2022": "Round-robin study on calcium oxalate monohydrate decomposition by thermogravimetry, Fire Technology (2022), National Institute of Standards and Technology, https://tsapps.nist.gov/publication/get_pdf.cfm?pub_id=935144 , Table 9: loss of carbon monoxide sets in at 728 K, the mean of seven laboratories (706 to 754) in nitrogen at 10 K/min.",
    "coldchem": "Heat of solution from the slope of the solubility product, J. D. Toner and D. C. Catling, A low-temperature aqueous thermodynamic model for the Na-K-Ca-Mg-Cl-SO4 system (data/thermo/coldchem.dat, distributed with PHREEQC), read at 25 C, taken from the ions and the water of nbs-1982: docs/constants-checked-20261223.md. Melting points: where the same model changes the crystal of the saturated solution.",
    "frezchem": "Molar volumes of the low-temperature minerals in frezchem.dat, distributed with PHREEQC (USGS User Rights Notice).",
    "handbook-of-mineralogy": "Handbook of Mineralogy, Mineral Data Publishing, https://www.handbookofmineralogy.org/pdfs/bonattite.pdf, density of the synthetic mineral of that formula, read 2026-12-27.",
    "mindat": "Mindat, density of the mineral of that formula, read 2026-12-27: poitevinite, in which iron takes the place of some copper, https://www.mindat.org/min-3249.html ; cobaltkieserite, https://www.mindat.org/min-26414.html , and dwornikite, https://www.mindat.org/min-1336.html , both calculated from the unit cell.",
    "phreeqc-basic-copper-nitrate": "Worked out from the heat of Cu2(OH)3NO3 + 3 H+ = 2 Cu+2 + 3 H2O + NO3-, -72.5924 kJ/mol in minteq.v4.dat and -17.35 kcal/mol in wateq4f.dat (vendor/iphreeqc/database), and the NBS tables (1982) for the ions and water.",
    "dekock-1982": "C. W. DeKock, Thermodynamic Properties of Selected Transition Metal Sulfates and Their Hydrates, U.S. Bureau of Mines Information Circular 8910 (1982), public domain, https://archive.org/details/thermodynamicpro00deko , tables 29, 34 and 35 (298.15 K), read on the page images: docs/constants-checked-20261223.md.",
    "webmineral": "Webmineral, https://webmineral.com, density of the mineral of that formula: bianchite, gunningite, rokuhnite, rozenite, szomolnokite, moorhouseite, jokokuite, morenosite, hexahydrite, kieserite, read 2026-12-26. Of rokuhnite the site prints one water; the mineral has two.",
    "vogel-flame": "Characteristic flame colour of the cation: G. Svehla, Vogel's Qualitative Inorganic Analysis, 7th ed. (1996), flame tests.",
}

def parse_formula(f):
    """Element counts; handles (), [], and '·nX' adducts."""
    total = {}
    for part in f.split("·"):
        m = re.match(r"^(\d+(?:\.\d+)?)(.*)$", part)
        mult, body = (float(m.group(1)) if "." in m.group(1) else int(m.group(1)), m.group(2)) if m else (1, part)
        for el, n in _parse(body).items():
            total[el] = total.get(el, 0) + n * mult
    return total

def _parse(s):
    stack = [{}]
    i = 0
    while i < len(s):
        c = s[i]
        if c in "([":
            stack.append({}); i += 1
        elif c in ")]":
            i += 1
            m = re.match(r"\d+", s[i:]); n = int(m.group()) if m else 1
            i += len(m.group()) if m else 0
            top = stack.pop()
            for k, v in top.items():
                stack[-1][k] = stack[-1].get(k, 0) + v * n
        else:
            m = re.match(r"([A-Z][a-z]?)(\d*)", s[i:])
            if not m:
                raise ValueError(f"cannot parse formula {s!r} at {i}")
            el, n = m.group(1), int(m.group(2) or 1)
            if el not in WEIGHTS:
                raise ValueError(f"no atomic weight for {el} in {s}")
            stack[-1][el] = stack[-1].get(el, 0) + n
            i += len(m.group())
    assert len(stack) == 1, s
    return stack[0]

def molar_mass(f):
    # Stable across the change to float summation in Python 3.12.
    return round(math.fsum(WEIGHTS[e] * n for e, n in parse_formula(f).items()), 3)

def is_organic(f):
    c = parse_formula(f)
    return "C" in c and "H" in c

def tier(t, source, method=None):
    d = {"tier": t, "source": source}
    if method:
        d["method"] = method
    return d

def num(x):
    x = x.strip()
    return float(x) if x else None

def rows():
    lines = [l for l in TSV.read_text(encoding="utf-8").split("\n") if l and not l.startswith("#")]
    header = lines[0].split("\t")
    for l in lines[1:]:
        cells = [c.strip() for c in l.split("\t")]
        # The last column is left out where it is empty.
        assert len(cells) in (len(header) - 1, len(header)), l
        cells += [""] * (len(header) - len(cells))
        yield dict(zip(header, cells))

# Curated InChIKeys for bulk rows that a reaction family must be able to
# name. Each is recomputed from its curated SMILES by the official IUPAC
# InChI library in `crates/kerotakis-org/tests/native_identity.rs`, so a
# wrong key fails the gate rather than misnaming a product.
INCHIKEYS = {
    "isopropyl_acetate": "JMMWKPVZQRWMSS-UHFFFAOYSA-N",
    "propyl_acetate": "YKYONYBAUNKHLG-UHFFFAOYSA-N",
    "butyl_acetate": "DKPFZGUDAPQIHT-UHFFFAOYSA-N",
    "pentyl_acetate": "PGMYKACGEOXYJE-UHFFFAOYSA-N",
    "isoamyl_acetate": "MLFHJEHSLIIPHL-UHFFFAOYSA-N",
    "ethyl_formate": "WBJINCZRORDGAQ-UHFFFAOYSA-N",
    "ethyl_propanoate": "FKRCODPIKNYEAC-UHFFFAOYSA-N",
    "propan_1_ol": "BDERNNFJNOPAEC-UHFFFAOYSA-N",
    "butan_1_ol": "LRHPLDYGYMQRHN-UHFFFAOYSA-N",
    "butan_2_ol": "BTANRVKWQNVYAZ-UHFFFAOYSA-N",
    "pentan_1_ol": "AMQJEAYHLZJPGS-UHFFFAOYSA-N",
    "propanoic_acid": "XBDQKXXYIPTUBI-UHFFFAOYSA-N",
    "butanoic_acid": "FERIUCNNQQJTOY-UHFFFAOYSA-N",
    "methyl_acetate": "KXKVLQRXCPHEJC-UHFFFAOYSA-N",
    "cyclohexene": "HGCIXCUEYOPUTN-UHFFFAOYSA-N",
    "dibromocyclohexane": "CZNHKZKWKJNOTE-UHFFFAOYSA-N",
    "styrene": "PPBRXRYQALVLMV-UHFFFAOYSA-N",
    "styrene_dibromide": "SHKKTLSDGJRCTR-UHFFFAOYSA-N",
    "propan_1_ol": "BDERNNFJNOPAEC-UHFFFAOYSA-N",
    "butan_1_ol": "LRHPLDYGYMQRHN-UHFFFAOYSA-N",
    "isopropyl_acetate": "JMMWKPVZQRWMSS-UHFFFAOYSA-N",
    "propyl_acetate": "YKYONYBAUNKHLG-UHFFFAOYSA-N",
    "butyl_acetate": "DKPFZGUDAPQIHT-UHFFFAOYSA-N",
    "pentan_1_ol": "AMQJEAYHLZJPGS-UHFFFAOYSA-N",
    "pentyl_acetate": "PGMYKACGEOXYJE-UHFFFAOYSA-N",
    "ethyl_propanoate": "FKRCODPIKNYEAC-UHFFFAOYSA-N",
    "propanoic_acid": "XBDQKXXYIPTUBI-UHFFFAOYSA-N",
    "salicylic_acid": "YGSDEFSMJLZEOE-UHFFFAOYSA-N",
    "methyl_salicylate": "OSWPMRLSEDHDFF-UHFFFAOYSA-N",
}

def build():
    cur = json.loads(CURATED.read_text(encoding="utf-8"))
    ckeys = {i["id"] for i in cur["identities"]}
    cnames = {i["name"].lower() for i in cur["identities"]}
    cform = {c["formula"]: c["species_id"] for c in cur["compositions"]}
    # Names any catalogue already translates (code-literal product species
    # and the like) are taken: a second row would be a duplicate TOML key.
    taken = set(re.findall(r'^"([^"]+)" = ', (ROOT / "crates/kerotakis-core/i18n/de.toml").read_text(encoding="utf-8").split(BEGIN)[0], re.M))
    species, seen = [], set()
    for r in rows():
        key, f = r["key"], r["formula"]
        if key in ckeys or key in seen:
            sys.exit(f"bulk key {key} collides with the curated registry or another row")
        if r["name"].lower() in cnames or r["name"] in taken:
            sys.exit(f"bulk name {r['name']} collides with a curated name")
        if f in cform and not is_organic(f):
            sys.exit(f"bulk row {key}: formula {f} is already curated as {cform[f]}")
        seen.add(key)
        if r.get("dbphase") and not r["dbphase"].startswith("declined:") and r["phase"] not in "sl":
            sys.exit(f"{key}: only a solid or a liquid can be declared a database phase")
        phase = {"s": "solid", "l": "liquid", "g": "gas"}[r["phase"]]
        t = {"molar_mass": tier("primary", "iupac-ciaaw-2021", "computed from formula")}
        dt = r["dtier"]
        if dt == "S":
            t["density"] = tier("secondary_quoted", "crc-97")
        elif dt == "N":
            t["density"] = tier("secondary_quoted", "nist-chris-acetates")
        elif dt == "B":
            t["density"] = tier("secondary_quoted", "dibromides")
        elif dt == "W":
            t["density"] = tier("secondary_quoted", "wikipedia-pboh2")
        elif dt == "P":
            t["density"] = tier("secondary_quoted", "wikipedia-pyrosulfates")
        elif dt == "I":
            t["density"] = tier("secondary_quoted", "icsc")
        elif dt == "F":
            t["density"] = tier("secondary_quoted", "frezchem")
        elif dt == "M":
            t["density"] = tier("secondary_quoted", "webmineral")
        elif dt == "H":
            t["density"] = tier("secondary_quoted", "handbook-of-mineralogy")
        elif dt == "D":
            t["density"] = tier("secondary_quoted", "mindat")
        elif dt.startswith("E:"):
            t["density"] = tier("estimated", "crc-97", dt[2:])
        else:
            sys.exit(f"{key}: density needs a tier")
        # `value@source` names a source other than the CRC default.
        cp_cell, _, cp_source = r["cp"].partition("@")
        if cp_source and cp_source not in SOURCES:
            sys.exit(f"{key}: unknown heat capacity source {cp_source}")
        cp_estimated = cp_cell.endswith("E")
        cp = num(cp_cell.rstrip("E"))
        if cp_estimated:
            t["heat_capacity"] = tier("estimated", "chueh-swanson-1973", "Chueh-Swanson liquid group additivity at 20 C")
        elif cp is None:
            if phase != "solid":
                sys.exit(f"{key}: a non-solid needs a sourced heat capacity (Kopp is for solids)")
            t["heat_capacity"] = tier("estimated", "kopp-1865", "Kopp's rule from the formula, at runtime")
        else:
            t["heat_capacity"] = tier("secondary_quoted", cp_source or "nbs-1982-via-crc")
        # `value@source` names a source other than the CRC default.
        cell, _, source = r["dhf"].partition("@")
        if source and source not in SOURCES:
            sys.exit(f"{key}: unknown formation enthalpy source {source}")
        dhf = num(cell)
        if dhf is not None:
            t["formation_enthalpy"] = tier("primary" if source else "secondary_quoted", source or "nbs-1982-via-crc")
        mp_cell, _, mp_source = r["mp"].partition("@")
        if mp_source and mp_source not in SOURCES:
            sys.exit(f"{key}: unknown melting point source {mp_source}")
        mp, bp, dec = num(mp_cell), num(r["bp"]), num(r["dec"])
        if any(v is not None for v in (mp, bp, dec)):
            t["transitions"] = tier("secondary_quoted", mp_source or {"N": "nist-chris-acetates", "B": "dibromides", "I": "icsc", "P": "wikipedia-pyrosulfates"}.get(dt, "crc-97"))
        if r["flame"]:
            t["flame_colour"] = tier("secondary_quoted", "vogel-flame")
        # `5.9@seidell-1919` names a source other than the CRC default.
        cell, _, source = r["sol20"].partition("@")
        sol = num(cell)
        if source and source not in SOURCES:
            sys.exit(f"{key}: unknown solubility source {source}")
        if sol is not None:
            t["solubility_20c"] = tier("secondary_quoted", source or "crc-97")
        cell, _, source = (r.get("dhsol") or "").partition("@")
        dhsol = num(cell)
        if dhsol is not None:
            if source not in SOURCES:
                sys.exit(f"{key}: unknown source {source} of a heat of solution")
            t["dissolution_enthalpy"] = tier("secondary_quoted", source)
        species.append({
            "key": key, "name": r["name"], "name_de": r["de"], "name_fr": r["fr"],
            "formula": f, "phase": phase, "molar_mass": molar_mass(f),
            "density": float(r["density"]), "heat_capacity": cp if cp is not None else 0.0,
            "formation_enthalpy_kj": dhf, "melting_k": mp, "boiling_k": bp,
            "decomposition_k": dec, "flame_colour": r["flame"] or None,
            "appearance": r["appearance"] or None, "solubility_g_per_100g_20c": sol,
            "medium": "organic" if phase == "liquid" else None, "tiers": t,
            "database_phases": [] if r.get("dbphase", "").startswith("declined:") else [x.strip() for x in r.get("dbphase", "").split(",") if x.strip()],
        })
        if dhsol is not None:
            species[-1]["dissolution_enthalpy_kj"] = dhsol
        if key in INCHIKEYS:
            species[-1]["inchikey"] = INCHIKEYS[key]
    return {"schema": 1, "generator": "tools/registry_bulk.py", "sources": SOURCES, "species": species}

BEGIN, END = "# BEGIN generated bulk reagent names (tools/registry_bulk.py)", "# END generated bulk reagent names"

def toml_block(doc, lang):
    lines = [BEGIN]
    for s in doc["species"]:
        lines.append(f'{json.dumps(s["name"], ensure_ascii=False)} = {json.dumps(s["name_" + lang], ensure_ascii=False)}')
    lines.append(END)
    return "\n".join(lines)

def patch_toml(path, block):
    text = path.read_text(encoding="utf-8")
    if BEGIN in text:
        a = text.index(BEGIN); b = text.index(END) + len(END)
        return text[:a] + block + text[b:]
    # insert at the end of the [species] table: before the next table header
    i = text.index("\n[species]\n") + len("\n[species]\n")
    j = text.index("\n[", i)
    return text[:j] + "\n" + block + "\n" + text[j:]

ANCHOR = '  "ammonium sulfate": '

def patch_json(path, doc, lang):
    lines = path.read_text(encoding="utf-8").split("\n")
    names = {s["name"] for s in doc["species"]}
    lines = [l for l in lines if not any(l.startswith(f'  {json.dumps(n, ensure_ascii=False)}: ') for n in names)]
    at = next(i for i, l in enumerate(lines) if l.startswith(ANCHOR))
    new = [f'  {json.dumps(s["name"], ensure_ascii=False)}: {json.dumps(s["name_" + lang] if lang else "", ensure_ascii=False)},' for s in doc["species"]]
    return "\n".join(lines[: at + 1] + new + lines[at + 1 :])

def outputs(doc):
    out = {OUT: json.dumps(doc, indent=1, ensure_ascii=False) + "\n"}
    for lang in ("de", "fr"):
        p = ROOT / f"crates/kerotakis-core/i18n/{lang}.toml"
        out[p] = patch_toml(p, toml_block(doc, lang))
    for lang, f in (("de", "de"), ("fr", "fr"), (None, "_template")):
        p = ROOT / f"web/app/src/locales/{f}.json"
        out[p] = patch_json(p, doc, lang)
    return out

def main():
    doc = build()
    stale = []
    for path, text in outputs(doc).items():
        old = path.read_text(encoding="utf-8") if path.exists() else None
        if old != text:
            stale.append(str(path.relative_to(ROOT)))
            if "--check" not in sys.argv:
                path.write_text(text, encoding="utf-8")
    if "--check" in sys.argv and stale:
        sys.exit("out of date: " + ", ".join(stale))
    print(f"{len(doc['species'])} bulk species; {'checked' if '--check' in sys.argv else 'wrote'} {len(stale)} changed file(s)")

if __name__ == "__main__":
    main()
