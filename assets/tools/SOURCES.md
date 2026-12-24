# Sources of the starter catalog numbers

This file records where the cutting numbers of `catalog.json` come from.
The catalog reader does not read this file. A test in
`crates/tools/src/catalog_asset_tests.rs` pins the rule of each section.

## Drills (`DR-` and `DRJ-` rows), feed per revolution (#7200)

Source: Norseman Drill & Tool, "Feeds & Speeds For Drills", public web
page `www.norsemandrill.com/feeds-speeds-drill.php` (read as a printout,
pages 2-3 of 5). The page gives a general rule for twist drills: the feed
per revolution is 0.001 in for each 1/16 in of drill diameter, plus or
minus 0.001 in on the total.

In metric units the rule is `0.016 x D` mm/rev (D in mm), and the band is
`0.016 x D - 0.0254` to `0.016 x D + 0.0254` mm/rev.

Each drill row states a feed of `(0.016 x D - 0.0127) x rpm` mm/min,
rounded down to 5 mm/min. That is between the rule and the low end of its
band: a drill cuts a chip and does not rub, and the stated feed stays at
the low side. The test pins each row between `0.016 x D - 0.0254` and
`0.016 x D` mm/rev.

The rpm of each row did not change. The rows state no tool material, and
their surface speeds (about 310-465 SFM) are above the same page's
200-300 SFM for high-speed-steel drills in aluminium. Lower the rpm for a
high-speed-steel drill; the feed per revolution stays the same.

## Jobber drills (`DRJ-` rows), length outside the holder (#8504)

Source: DIN 338, the full length and the flute length of a jobber drill
for each diameter. The flute length of a row is that of the standard.

`shank_len` is the plain shank between the flutes and the holder. It is
not the whole free shank of the drill: a part of the shank is in the chuck
or the collet. Each row takes this clamped length off the full length:

| Diameter | Clamped length |
|---|---|
| 2 to 4.2 mm | 20 mm |
| 5 to 6.8 mm | 25 mm |
| 8 to 12 mm | 30 mm |

Thus `shank_len = full length - flute length - clamped length`. Example:
an 8 mm drill is 117 mm long with 75 mm of flutes. 30 mm is in the holder,
12 mm of shank is free, and the holder starts 87 mm above the tip.

The clamped lengths are our choice for a usual chuck or collet, not a
value of the standard. A drill that is held shorter or deeper needs its
measured length in the tool. The test pins a clamped length of 20 to 30 mm
for each row.
