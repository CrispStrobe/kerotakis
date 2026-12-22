# Constants checked against their sources (2026-12-22)

One table per check. "Read" names what was actually opened: the original page, or only an abstract or a secondary account. A constant that was not read in its original keeps the label Quoted or Estimate in the code.

## Formation enthalpies (`crates/kerotakis-core/src/formation.rs`, and `dhf` cells marked `@nbs-1982`)

Source: D. D. Wagman et al., *The NBS Tables of Chemical Thermodynamic Properties*, J. Phys. Chem. Ref. Data 11, Suppl. 2 (1982), doi:10.18434/M32124. Read: the scanned pages, as page images, except the entries marked OCR, which were read from the recognised text only. The page is the printed one.

| page | entries (ΔfH°, 298.15 K, kJ/mol) |
|---|---|
| 2-38 | OH- -229.994; H2O(l) -285.830; H2O2(l) -187.78, dissolved -191.17 |
| 2-46, 2-47, 2-50 | F- -332.63 (HF at infinite dilution); Cl- -167.159; Br- -121.55 |
| 2-52 | I- -55.19; I2 dissolved 22.6 |
| 2-56, 2-57 | SO2(g) -296.830, dissolved -322.980; SO3 2- -635.5; SO4 2- -909.27; S2O3 2- -648.5; HS- -17.6; HSO3- -626.22; HSO4- -887.34 (OCR) |
| 2-64, 2-65 | NO3- -205.0; NH4+ -132.51 |
| 2-73 | PO4 3- -1277.4; HPO4 2- -1292.14; H2PO4- -1296.29 |
| 2-83, 2-92, 2-93 | CO2(g) -393.509; CO3 2- -677.14; HCO3- -691.99; SCN- 76.44; CH3COO- -486.01 (OCR) |
| 2-119, 2-160 | Pb2+ -1.7 (OCR); Ag+ 105.579 (OCR) |
| 2-123 | H3BO3 dissolved -1072.32 |
| 2-127 to 2-129 | Al3+ -531; AlCl3·6H2O -2691.6; Al(NO3)3·9H2O -3757.06 |
| 2-138 to 2-141 | Zn2+ -153.89; ZnSO4·7H2O -3077.75; Zn(NO3)2·6H2O -2306.64 |
| 2-154 to 2-156 | Cu2+ 64.77; CuCl2·2H2O -821.3; Cu(NO3)2·3H2O -1217.1 |
| 2-166 to 2-168 | Ni2+ -54.0; NiCl2·6H2O -2103.17; NiSO4·6H2O -2682.82; Ni(NO3)2·6H2O -2211.7 |
| 2-170, 2-171 | Co2+ -58.2; CoCl2·6H2O -2115.4; CoSO4·7H2O -2979.93 |
| 2-177 to 2-181 | Fe2+ -89.1; Fe3+ -48.5; FeCl2·4H2O -1549.3; FeCl3·6H2O -2223.8; FeSO4·7H2O -3014.57; Fe2(SO4)3 -2581.5; Fe(NO3)3·9H2O -3285.3; Fe(CN)6 4- 455.6; Fe4(Fe(CN)6)3 1184 |
| 2-191 | Mn2+ -220.75; MnCl2·4H2O -1687.4; MnO4- -541.4 |
| 2-197 | CrO4 2- -881.15; Cr2O7 2- -1490.3 |
| 2-260 to 2-271 | Mg2+ -466.85; Mg(NO3)2·6H2O -2613.28; Ca2+ -542.83; Ca(NO3)2·4H2O -2132.33 |
| 2-276 to 2-283 | Sr2+ -545.80; SrCl2·6H2O -2623.8; Ba2+ -537.64; BaCl2·2H2O -1460.13; Ba(OH)2·8H2O -3342.2 |
| 2-290, 2-299 | Li+ -278.49; Na+ -240.12 |
| 2-306 to 2-319 | Na2S·9H2O -3074.0; Na2S2O3·5H2O -2607.93; Na2HPO4·12H2O -5297.8; CH3COONa·3H2O -1603.3; Na2SO4·10H2O -4327.26; Na2B4O7·10H2O -6288.6 |
| 2-306 to 2-310 | Na2S -364.8; Na2SO3 -1100.8; Na2S2O3 -1123.0; NaHSO4 -1125.5, dissolved -1127.46; NaNO3 -467.85; NaNO2 -358.65 |
| 2-328 to 2-338 | K+ -252.38; KI -327.900, dissolved -307.57; KIO3 -501.37, dissolved -473.6; KNO2 -369.82 |
| 2-64, 2-138, 2-154, 2-156, 2-171, 2-177, 2-282 | NO2- -104.6; Zn(OH)2 precipitated -642.2 (OCR); Cu(OH)2 -449.8 (OCR); Cu(NO3)2 -302.9; Co(NO3)2·6H2O -2211.20; Fe2O3 -824.2 (OCR); Ba(OH)2 -944.7 |

Values of different evaluations are not mixed: CODATA and USGS Bulletin 2131 give Al3+ -538.4, the NBS tables -531, and a heat of dissolution is a small difference of such numbers.

What the heats leave out: they lead to the ideal dilute solution, and the routed database adds the ion pairs it knows. For iron(III) sulfate that is not enough. The NBS tables give -151 kJ/mol for dissolving it in 400 H2O and -243 to the ideal ions; the bench stays near the second figure and warms the water by about 7 K where some 4.5 K are to be expected for 5 g in 100 mL.

**Licence.** NIST states that Standard Reference Data, which these tables are part of, may be under copyright (Standard Reference Data Act, 15 U.S.C. 290e; the works outside it fall under 17 U.S.C. 105). Single values with their citation are facts and are used here. Importing the whole table, or a large extract of it, is not covered and must not be done without permission. USGS Bulletin 2131 (Robie & Hemingway 1995) is a public-domain alternative where a whole table is wanted.

## Room-temperature solubilities (`data/registry/bulk/reagents-v1.tsv`, column `sol20`)

Source: A. Seidell, *Solubilities of Inorganic and Organic Compounds*, 2nd ed., Van Nostrand, New York 1919 (public domain). Read: OCR text of the scan. Values are grams of anhydrous salt per 100 g of water; where the book gives grams per 100 g of saturated solution, the value is converted and the original is shown.

| salt | value | °C | as printed |
|---|---|---|---|
| Na3PO4 | 11 | 20 | per 100 g water |
| Na4P2O7 | 6.23 | 20 | per 100 g water |
| Na2S2O3 | 70.07 | 20 | 41.20 % of solution |
| Na2S | 18.1 | 18 | 15.30 % of solution |
| Na2B4O7 | 2.8 | 21.5 | per 100 g water |
| Na2SO4 | 19.4 | 20 | per 100 g water |
| NaCH3COO | 46.5 | 20 | per 100 g water |
| KAl(SO4)2 | 5.9 | 20 | anhydrous; the 11.4 used before counts the hydrate |
| KCr(SO4)2 | 12.51 | 25 | per 100 g water |
| NH4Fe(SO4)2 | 44.15 | 25 | per 100 g water |
| Mg(NO3)2 | 73.4 | 18 | 42.33 % of solution |
| Ca(NO3)2 | 129.3 | 20 | 56.39 % of solution |
| SrCl2 | 52.9 | 20 | per 100 g water |
| BaCl2 | 35.7 | 20 | per 100 g water |
| Ba(OH)2 | 3.89 | 20 | 3.74 % of solution |
| AlCl3 | 69.9 | 15 | 41.13 % of solution |
| ZnSO4 | 57.9 | 25 | per 100 g water |
| Zn(NO3)2 | 115.1 | 18 | 53.50 % of solution |
| Zn(CH3COO)2 | 34.7 | 25 | 30.80 % of dihydrate; the decimal point is lost in the OCR text |
| CuCl2 | 75.6 | 17 | 43.06 % of solution |
| Cu(NO3)2 | 127.4 | 20 | per 100 g water |
| FeCl2 | 66.2 | 22.8 | 39.82 % of solution |
| FeCl3 | 91.85 | 20 | per 100 g water |
| FeSO4 | 26.56 | 20.1 | per 100 g water |
| NiSO4 | 37.9 | 22.6 | per 100 g water |
| NiCl2 | 64.2 | 20 | 39.1 % of solution |
| Ni(NO3)2 | 94.5 | 18 | 48.59 % of solution |
| CoSO4 | 36.21 | 20 | per 100 g water |
| CoCl2 | 50.4 | 20 | 33.5 % of solution |
| MnCl2 | 73.9 | 20 | per 100 g water |
| Pb(CH3COO)2 | 55.04 | 25 | per 100 g water |
| oxalic acid | 9.52 | 20 | 8.69 % of solution |

Limits of the model that uses them (`derived::undissolvable_moles`): one value per salt, applied between 10 and 35 °C without a temperature slope; outside that range these salts still dissolve without a limit. A common ion does not lower the limit, and a solution that cools or dries past it does not crystallise the salt again.

Left empty, no value read that could be used: Rochelle salt (the book's data disagree), K3PO4, K2C2O4, Al(NO3)3, Cr(NO3)3, CrCl3, Fe(NO3)3, ammonium molybdate, copper(II) acetate, sodium citrate.

## Electrode and corrosion constants (`crates/kerotakis-core/src/anode.rs`)

| constant | value | what was opened | finding | label |
|---|---|---|---|---|
| E° of O2, H+ / H2O | 1.229 V | S. G. Bratsch, J. Phys. Chem. Ref. Data 18 (1989) 1, Table 1, p. 14, page image | 1.2291 V, -0.8456 mV/K | now Sourced |
| chlorine on graphite, exchange current | 0.12 mA/cm² | abstract of Janssen & Hoogland 1970 as shown by a search engine; the repository refuses automated reading | the figure is per real, not geometric, electrode area; the bench uses it per geometric area and so is on the low side on rough graphite | stays Quoted, note added |
| bromine on graphite, exchange current | 0.2 mA/cm² | abstract of Janssen & Hoogland 1970, likewise | agrees; per geometric area | stays Quoted |
| pH from which iron passivates | 7 | nothing: the publisher's page leads to a cookie and login chain | not checked | stays Quoted |
| Cl-/OH- at which steel loses its film | 0.6 | not the original (Hausmann 1967), nor the review that quotes it (host not reachable) | not checked; reviews doubt that one threshold exists | stays Quoted |
| chloride and sulfate against alkalinity | 1.0 eq/eq | T. E. Larson, *Corrosion by Domestic Waters*, Illinois State Water Survey Bulletin 59 (1975), pp. 15 and 22 | disagrees: protection of steel begins to fall at 0.1 to 0.2, and sulfate is tolerated at about twice the ratio of chloride, where the bench weighs both alike. 1.0 is the "high tendency" limit of the later index, not in this source | stays Quoted, disagreement added |

## Oxidation rate constants (`crates/kerotakis-core/src/kinetics.rs`)

| constant | value | what was opened | finding | label |
|---|---|---|---|---|
| iron(II) + O2, k in -d[Fe(II)]/dt = k [Fe(II)] pO2 [OH-]² | 2.0e13 M^-2 atm^-1 min^-1 | Sung & Morgan 1980, Environ. Sci. Technol. 14, 561-568, EPA copy, pp. 561-564 | Table I: 1.7e13, 2.0e13, 2.1e13 and 1.8e13 at 25 °C, but 8.0e13 (Stumm & Lee, 20.5 °C) and 1.4e14 (Theis). Table II: 4.0e13 at I = 0.009 M to 1.2e13 at 0.11 M, log k = 13.76 - 2.06 sqrt(I) | value kept, provenance reworded |
| the same, Davison & Seed 1983 | 2e13 | abstract only | agrees | |
| the same, Millero 1987 | | abstract on OSTI | overall activation energy 29 ± 2 kJ/mol; no rate constant to compare | not used |
| permanganate + sucrose, fructose | see the row | no original of an uncatalysed acid-medium study could be opened | not improved | unchanged |
| permanganate + glucose, methanol, ethanol, oxalic acid | none | likewise; the open papers found treat catalysed or alkaline solutions, or their hosts refuse reading | no row added | |

## Water under pressure

| Constant | Value | Source | How read |
|---|---|---|---|
| Saturation pressure of water, 0.01 to 374 °C | a1 to a6 = -7.85951783, 1.84408259, -11.7866497, 22.6807411, -15.9618719, 1.80122502; Tc 647.096 K; pc 22.064 MPa | IAPWS SR1-86(1992), section 3, equation (1), p. 3 | page image of the released PDF; the equation gives 101.42 kPa at 100 °C and 3.170 kPa at 25 °C |
| Antoine form used above 100 °C | A 7.04058, B 1634.3, C 224.6 (kPa, °C), 100 to 200 °C | fitted here to that equation | within 0.08 %, checked by a unit test |
