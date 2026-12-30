"""Writes catalogue.bin from the Yale Bright Star Catalogue, 5th revised edition (CDS V/50).

    python3 make_catalogue.py <catalog or catalog.gz>

Fetch `catalog.gz` and its `ReadMe` from https://cdsarc.cds.unistra.fr/ftp/V/50/ and check the
terms first (catalogue.md). The columns are the ReadMe's byte-by-byte table's.
"""

import gzip
import math
import pathlib
import struct
import sys

# Where a few stars must land: right ascension and declination (Hipparcos, J2000), in degrees.
# They stop a file whose columns are not the ones read here.
KNOWN = {"Polaris": (37.9545, 89.2641), "Acrux": (186.6496, -63.0991),
         "Rigel": (78.6345, -8.2016), "Deneb": (310.3580, 45.2803)}


def star(line):
    """(magnitude, ra, dec, b-v) of a line, or None for the entries that are no star."""
    if not line[75:90].strip() or not line[102:107].strip():
        return None
    ra = 15 * (int(line[75:77]) + int(line[77:79]) / 60 + float(line[79:83]) / 3600)
    dec = int(line[84:86]) + int(line[86:88]) / 60 + int(line[88:90]) / 3600
    color = line[109:114].strip()
    return float(line[102:107]), ra, -dec if line[83] == "-" else dec, float(color or 0.5)


def apart(a, b):
    (ra, dec), (ra2, dec2) = [map(math.radians, place) for place in (a, b)]
    cosine = math.sin(dec) * math.sin(dec2) + math.cos(dec) * math.cos(dec2) * math.cos(ra - ra2)
    return math.degrees(math.acos(min(1.0, cosine)))


def main(source):
    opened = gzip.open if source.endswith(".gz") else open
    with opened(source, "rt", encoding="latin-1") as lines:
        stars = sorted(filter(None, (star(line.rstrip("\n").ljust(197)) for line in lines)))
    if not 9000 <= len(stars) <= 9110:
        sys.exit(f"{len(stars)} stars: the catalogue has about 9,100")
    for name, place in KNOWN.items():
        if min(apart(place, s[1:3]) for s in stars[:200]) > 0.02:
            sys.exit(f"no bright star where {name} is: the columns are not the ReadMe's")
    packed = b"".join(
        struct.pack("<Hhhh", round(ra / 360 * 65536) % 65536, round(dec * 100),
                    round(magnitude * 100), round(color * 100))
        for magnitude, ra, dec, color in stars)
    pathlib.Path(__file__).with_name("catalogue.bin").write_bytes(packed)
    print(f"{len(stars)} stars, {len(packed)} bytes")


if __name__ == "__main__":
    main(sys.argv[1])
