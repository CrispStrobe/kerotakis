# USCG CHRIS: bounded additional-solvent distillation

Reviewed 2026-09-06. This is a narrow original-manual physical-property slice,
not a CAMEO database export, a NIST WebBook import, or permission to reuse
other fields in either compilation.

## Origin and terms

NOAA identifies the linked CHRIS manuals as a separate U.S. Coast Guard
source: https://cameochemicals.noaa.gov/about . The USCG ownership notice
permits copying and distribution of its public information:
https://www.uscg.mil/disclaim/ . The physical-property rows below carry no
third-party copyright marking. Review clears these USCG-authored manual
fields as `LicenseRef-US-Coast-Guard-Public-Domain`, not the entire PDF.
CAMEO's terms specifically preserve third-party restrictions:
https://cameochemicals.noaa.gov/help/reference/terms_and_conditions.htm .
No CAS identity, NFPA, DuPont, AEGL, ERPG, toxicology, response instructions,
or other restricted-category fields are imported. Existing Kerotakis species
identifiers join the two rows; no CAS field supplies that join. No endorsement
or fitness for real distillation apparatus is implied.

## Per-field selection

Both manuals are dated June 1999. Only sections 9.2, 9.3 and 9.12 enter the
runtime TSV. Units are explicit; latent J/kg times g/mol divided by 1,000,000
gives kJ/mol.

| Manual | Normal boiling K | Latent J/kg | Molar mass g/mol |
| --- | ---: | ---: | ---: |
| [MAL](https://cameochemicals.noaa.gov/chris/MAL.pdf) | 337.7 | 1,100,000 | 32.04 |
| [IPA](https://cameochemicals.noaa.gov/chris/IPA.pdf) | 355.5 | 666,000 | 60.10 |

MAL prints **11.00 × 10⁵**, consistent with its other unit representations;
the search-engine snippet's 110.0 × 10⁵ is incorrect and was rejected.
The original PDFs are not runtime payloads. Download SHA-256:

- MAL: `4bc208e525c012db4dc93d1eee5cd558f0f191156142927b1f5ff57f8844e038`
- IPA: `e6cc82c528177f1bdbf6ff6299e4fb9447e841f142bc51a03d474b2cb7ac3991`

The runtime TSV is pinned separately in `sources.toml`. The pre-existing
still's water/ethanol latent-reference temperatures and latent heats remain
their existing data owner's responsibility; this review does not broaden
their provenance clearance.

## What the computation claims

The multicomponent kernel integrates ideal-liquid Raoult equilibrium with
constant-latent Clausius–Clapeyron pressure anchored at normal boiling. A local
domain of ±40 K around each boiling point is an explicitly editorial model
boundary, **not a fitted accuracy guarantee** or permission to extrapolate an
Antoine fit. The intersection of all active component domains must contain
every pot and stage bubble point; otherwise the entire cut is refused before
any inventory changes. No quarantined Antoine coefficients are consulted.

Each step is bounded by every component's inventory, molar cut fraction, and
optional latent-energy budget. More than two components use the same solver.
Nonideality, azeotropes, finite reflux, solute boiling shifts, and apparatus
heat loss are not predicted. Stage enrichment uses a total-reflux composition
cascade as a separation approximation, not a literal continuously operating
column: literal total reflux has no net product. Reported energy counts only
the withdrawn condensate's latent heat, not reflux/reboiler circulation or
sensible heating. In particular, an ideal IPA/water cut is not a
quantitative real IPA/water separation prediction. That limitation accompanies
every result in both structured output and all rendered registers. The
existing water/ethanol UNIFAC route is retained rather than downgraded.

Tests use pure-component boiling, Rayleigh's independent constant-relative-
volatility identity, scale/permutation invariance, finite inventory and energy
conservation, and atomic refusal of missing competing-solvent data.

## Saturated vapour pressure for drying (2026-12-22)

The same terms and the same field-by-field rule clear section 9.25 of four
more manuals, used only to decide whether a dissolved substance leaves with
the last of the water. Two printed rows per substance enter
`data/thermo/uscg-chris-vapour-pressure.tsv`, in the printed units (degrees
Fahrenheit, pounds per square inch). Since 2026-12-27 only the lower row counts:
the line runs from it to the registry's boiling point, bent by a heat of
vaporisation that falls by 50 J/(mol K).

| Manual | Rows used (F: psi) | SHA-256 of the PDF read |
| --- | --- | --- |
| [FMA](https://cameochemicals.noaa.gov/chris/FMA.pdf) | 70: 0.652, 210: 14.350 | `458ff3880397a7fbec35f6f4d33b793138c7d22f4a58ab9aaf307199da890300` |
| [BRX](https://cameochemicals.noaa.gov/chris/BRX.pdf) | 20: 0.892, 100: 7.015 | `ca392b30904fadcbf42366baf12b63fa9cd9797300534e3f208c809c70f961a7` |
| [EGL](https://cameochemicals.noaa.gov/chris/EGL.pdf) | 120: 0.012, 300: 3.029 | `88a758f23c84165d96a10b9c1cc8e5e07844a103ad4f6abea94634de523898a9` |
| [GCR](https://cameochemicals.noaa.gov/chris/GCR.pdf) | 230: 0.013, 330: 0.308 | `80d2adf6800a305509d30314777c25021983b73a2a1078d5b4839eecd460796e` |

Glycerol and ethylene glycol are extrapolated below their first useful row
(the lower rows are printed to one digit). Both stay far below the drying
threshold there.

## Boiling points of two aldehydes (2026-12-22)

Section 9.3 only, for the aldehydes that primary alcohols leave over a hot
oxide: [AAD](https://cameochemicals.noaa.gov/chris/AAD.pdf) acetaldehyde
68.7 F = 293.6 K (PDF SHA-256
`9059ae9fe50489645c979e690396503676fe02bc7f410cf54a0be5bdb04c400c`) and
[PAD](https://cameochemicals.noaa.gov/chris/PAD.pdf) propionaldehyde
118.4 F = 321.2 K (PDF SHA-256
`84d56d1a2c1cc4d7aeb163a55e51e4ba5487cc21e610a25f15a8a1e1bb4efec4`).

## Flammability and vapour pressure of common liquids (2026-12-23)

Sections 4.1 (closed-cup flash point) and 4.2 (lower flammable limit) of thirteen
manuals, and section 9.25 of twelve. The limits and pressures decide whether a
flame lights the liquid (`flash_point.rs`); the flash points are used only by its
test, which finds every one within 6 K. Where the registry holds a boiling point
it takes the place of the upper vapour-pressure row.

| Manual | Lower limit, % | Flash point, F | Rows used (F: psi) | SHA-256 of the PDF read |
| --- | --- | --- | --- | --- |
| [MAL](https://cameochemicals.noaa.gov/chris/MAL.pdf) | 6.0 | 54 | 20: 0.377, 150: 15.07 | `4bc208e525c012db4dc93d1eee5cd558f0f191156142927b1f5ff57f8844e038` |
| [EAL](https://cameochemicals.noaa.gov/chris/EAL.pdf) | 3.3 | 55 | 40: 0.304, 170: 13.48 | `32717c91ba7313a4acd15139f79669153b1553c3c83ea221855e96e7c5b4cfad` |
| [PAL](https://cameochemicals.noaa.gov/chris/PAL.pdf) | 2.1 | 77 | 0: 0.014, 125: 1.6 | `c7d0132bb55eca9087694c570cc0bcb52b9e6702ffa5adbf55fbbb1e7c213854` |
| [IPA](https://cameochemicals.noaa.gov/chris/IPA.pdf) | 2.3 | 53 | 40: 0.223, 180: 14.65 | `e6cc82c528177f1bdbf6ff6299e4fb9447e841f142bc51a03d474b2cb7ac3991` |
| [BAN](https://cameochemicals.noaa.gov/chris/BAN.pdf) | 1.4 | 84 | 55: 0.049, 155: 1.85 | `29d49678b7a5d07c5600573ad1e628df5683a492611d7d112fc9cd386ffd0777` |
| [ACT](https://cameochemicals.noaa.gov/chris/ACT.pdf) | 2.6 | 1 | -20: 0.245, 130: 13.85 | `801c4e6c364f11198e1592039c743d29298b65a474e1655b013377e0c4da2ad2` |
| [ETA](https://cameochemicals.noaa.gov/chris/ETA.pdf) | 2.2 | 24 | 70: 1.452, 170: 14.88 | `758d179f33f62ee986c63fc410ad8c432f3e568efe4ffae58dc4d13f95fa54bf` |
| [HXA](https://cameochemicals.noaa.gov/chris/HXA.pdf) | 1.2 | -7 | 0: 0.312, 160: 15.84 | `7af8ceebec96316baacc2251ca7d32bb6fdf57e1b24ac91cc6517b324712d266` |
| [CHX](https://cameochemicals.noaa.gov/chris/CHX.pdf) | 1.33 | -4 | 45: 0.792, 170: 13.06 | `072820c43df0a4306d05c41fe27aa6917a285e259b624fbbe9daa8814974f075` |
| [TOL](https://cameochemicals.noaa.gov/chris/TOL.pdf) | 1.27 | 40 | 0: 0.038, 210: 10.41 | `dd67c1a0e3b34ad971ab2ab6267da55413c8b332cdbd699f8db5691c46d1a4e3` |
| [EET](https://cameochemicals.noaa.gov/chris/EET.pdf) | 1.85 | -49 | -70: 0.112, 90: 13.93 | `7e04215745fca13e7720119cb0c816e7951397aa7537e92542439a3f7c8b6030` |
| [AAC](https://cameochemicals.noaa.gov/chris/AAC.pdf) | 4.0 | 103 | 70: 0.234, 240: 13.67 | `ac45873590a261983e40b7977a70c94013b7dabf451ae29daffe2ed0a587e8fe` |
| [EGL](https://cameochemicals.noaa.gov/chris/EGL.pdf) | 3.2 | 232 | 120: 0.012, 300: 3.029 | `88a758f23c84165d96a10b9c1cc8e5e07844a103ad4f6abea94634de523898a9` |

## Added 2026-12-24

2-Butanol (BAS), 2-methylpropan-2-ol (BAT) and 1-pentanol (AAN): sections 4.1, 4.2
and 9.25, first and last printed vapour pressure row, read from the text layer of the
sheets. Section 4.7 (ignition temperature) of these and of PAL, IPA and BAN stands in
`combustion.rs`.

## Vapour pressures of seven more liquids (2026-12-27)

Section 9.25 only, under the same terms, for liquids of the shelf without a measured curve.

| Manual | Rows used (F: psi) | SHA-256 of the PDF read |
| --- | --- | --- |
| [ATN](https://cameochemicals.noaa.gov/chris/ATN.pdf) | 10: 0.209, 230: 33.870 | `3f24b08644b3f1ec99d5cd6ae5bf79d0ef477a4c8073a7ce8e9012a4248447e9` |
| [STY](https://cameochemicals.noaa.gov/chris/STY.pdf) | 40: 0.034, 290: 14.010 | `c47b66222753486be51b489ec6270611b5820e0f469f178c9949a663e8ec0955` |
| [CHN](https://cameochemicals.noaa.gov/chris/CHN.pdf) | 130: 0.177, 280: 6.853 | `21fdf47425fe5260423af91891ed24a3685cbd0812e033517207f892c2fcddeb` |
| [DMS](https://cameochemicals.noaa.gov/chris/DMS.pdf) | 70: 0.010, 280: 2.957 | `5fe0e572557b756edf752ef2f36e0501d01f74313057fb81246083967e635110` |
| [MMM](https://cameochemicals.noaa.gov/chris/MMM.pdf) | 20: 0.124, 270: 32.720 | `ac4ef15bb00b9c52ed311e08de39a163097c11a6f7fa182309d0b24b2e8f48c0` |
| [BCN](https://cameochemicals.noaa.gov/chris/BCN.pdf) | 35: 0.065, 120: 0.830 | `7e0af774abd052eb695ba5648ffda9500fcffed4f43b752591f29dd5a43ef3fb` |
| [IAC](https://cameochemicals.noaa.gov/chris/IAC.pdf) | 20: 0.153, 240: 32.930 | `5aa63941100c8f15c0b85c58f367f8eda4113224439c92eed8ff2f57f9e6e76e` |

Not used: IAT (isoamyl acetate) prints negative pressures, and AEC is for all isomers of amyl
acetate at once. Section 9.25 of BNZ, CRF, PTA, HPT, OAN, PAT, PNA and EFM serves the tests alone,
as a check of the curves from the International Critical Tables.
