# The star catalogue

`catalogue.bin` is **empty**: the terms of the Yale Bright Star Catalogue (5th revised edition,
Hoffleit and Warren, 1991; CDS `V/50`) have not been read at their source yet. Until it is filled
no real star is drawn, and `Texture.BakeSky` draws the planets, the Milky Way and the faint
made-up stars past the catalogue's.

To fill it: read the terms in the catalogue's `ReadMe`, quote them here, then run
`make_catalogue.py` on `catalog.gz`. A share-alike catalogue is not taken.
