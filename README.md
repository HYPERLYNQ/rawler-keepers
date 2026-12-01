# rawler 0.8.0, modified for Keepers

This repository holds the source of the `rawler` crate, version 0.8.0 as
published on crates.io, from the dnglab project:
<https://github.com/dnglab/dnglab> (path `rawler/`, upstream commit
`ae01bcb2d0f8a74f9dfbb9f7b5c7e315c8e668b7`, per `.cargo_vcs_info.json`).

It is modified for use in the Keepers app. The changes are bounds and safety
checks against damaged or hostile files, plus a few bug fixes backported from
upstream. Each change is described in `KEEPERS-CHANGES.md`, and all of them
are in `KEEPERS.patch` as a single diff against the published source. The
first commit of this repository is the published crate unchanged; the second
commit adds the changes.

The modified library is distributed under the same licence as rawler, the GNU
Lesser General Public License version 2.1; see `LICENSE`. This repository is
published to meet that licence's requirement to make the source of the
modified library available.

The upstream README follows, unchanged.

---

# Rawler
Digital camera raw format library

## What is Rawler?
Rawler parses raw file formats and provides access to the pixels
and all metadata.

## Why is it named rawler?
It's a (c)rawler, just for raw file structures.

## Why another raw library?

 * There are libraries dealing with metadata (exiv2) and for pixels (rawspeed, libraw),
   but not for both. Each library ships their own file structure parsers.
 * rawloader, which is basically the fundament of this library, is a pretty good library,
   but lacks of support for metadata.
 * For fun.

