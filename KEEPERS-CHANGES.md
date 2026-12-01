# Changes the Keepers project makes to rawler 0.8.0

This folder is rawler 0.8.0 as published on crates.io (upstream
<https://github.com/dnglab/dnglab>, path `rawler/`, commit
`ae01bcb2d0f8a74f9dfbb9f7b5c7e315c8e668b7` per `.cargo_vcs_info.json`),
byte for byte, except for the changes below. rawler is licensed under
LGPL-2.1 (`LICENSE` in this folder), and the modified files remain under it.
Each modified file says at its top that it was changed, what changed, and
when (LGPL-2.1 section 2(b)).

The exact change is `KEEPERS.patch` in this folder, a unified diff against
the published 0.8.0 source. Changes 1 to 5 bound what a file can make
rawler allocate (2026-11-30); 6 corrects 2, and 7 and 8 make two real
cameras' files decode (2026-12-01).

## 2026-11-30: bounds on buffers sized from a file

### Why

rawler sizes buffers from numbers in the file -- image dimensions, a TIFF
tag's value count, a box's length -- and allocates them infallibly
(`vec![0; n]`, `Vec::with_capacity(n)`) before it reads the data. A forged
number that no allocator can meet makes the allocation fail, and a failed
allocation is `handle_alloc_error` -> abort: the process ends, and no
`catch_unwind` in the application can contain it. Keepers reads files from
strangers and from failing cards, so one forged RAW would end the user's
session. Each check below refuses the number first, with an error where the
function returns one and otherwise with a panic, which unwinds and which
Keepers catches.

### 1. Image buffers sized from dimensions (`src/pixarray.rs`, two CR3 files)

- `MAX_IMAGE_ELEMENTS`, 2^29 (536,870,912): the most elements one sample
  buffer may hold (1 GiB of `u16`, 2 GiB of `f32`).
- `MAX_COLOR_ELEMENTS`, 2^28 (268,435,456): the most pixels one `Color2D`
  may hold. A `Color2D` element is a whole pixel (three or four `f32`), so
  this is 3 GiB of RGB, 4 GiB of four-channel.
- `image_elements(width, height)` and `color_elements(width, height)`: the
  element count, overflow-checked against those limits; a zero side counts
  as one, so one row or column is held to the limit too. Over the limit:
  panic, `rawler: a <width>x<height> image buffer is over the limit of <limit> elements`.
- `assert_inside`: a crop rectangle must lie inside its image, checked
  before the crop sizes a buffer (the rectangle can come from the file, a
  DNG's default crop or active area). Otherwise: panic,
  `rawler: a crop of <w>x<h> at (<x>, <y>) is outside the <width>x<height> image`.

| File | Where |
|---|---|
| `src/pixarray.rs` | `Pix2D::new`, `Pix2D::new_uninit` (`image_elements`); `Color2D::new`, `Color2D::new_with_default`, `Color2D::crop` (`color_elements`); `Color2D::crop` and the `Pix2D` crop function (`assert_inside`, before allocating; it replaces `Color2D::crop`'s two asserts, which came after); `rect_inside`, the test both `assert_inside` and the develop step use |
| `src/decompressors/crx/decoder.rs` | start of `CodecParams::decode`: a CR3 frame's dimensions are checked before anything is sized from them. This decoder allocates its frame with `vec!`, not a constructor, and only after its tiles' quantisation tables |
| `src/decompressors/crx/iquant.rs` | `QStep::new` and the `qp_table` in `generate_qstep_table`, both sized from a CR3 tile's dimensions, which a file can set larger than the frame |

The `alloc_image*` macros are unchanged: they all call `Pix2D::new` or
`Pix2D::new_uninit`, so the check in those constructors covers them, and
also covers decoders that call the constructors directly. The guard upstream
left commented out in those macros is left as it is.

### 2. Counts and lengths, bounded by the data

`src/formats/mod.rs` gains `check_available(reader, len)`: an
`UnexpectedEof` error, `rawler: <len> bytes declared at offset <pos> run past the end of the data (<end> bytes)`,
when fewer than `len` bytes remain from the reader's position. An honest file
always holds the bytes it declares.

| File | Where | Error |
|---|---|---|
| `src/formats/tiff/reader.rs` | `EndianReader::check_available`, the same for a TIFF reader; on refusal it leaves the reader at the end of the data (corrected 2026-12-01, below) | `TiffError::Io` |
| `src/formats/tiff/entry.rs` | `Entry::parse`, every value type: count x value size, before the values are allocated | `TiffError::Io`; the IFD reader skips that entry, as it does any entry it cannot read |
| `src/formats/tiff/ifd.rs` | `IFD::sub_buf`: now seeks first, then checks, then allocates | `TiffError::Io` |
| `src/formats/bmff/mod.rs` | `BoxHeader::payload_len` (box end minus position, overflow-checked, then checked against the data) and `check_available` as a `BmffError::Parse` | `BmffError::Parse` |
| `src/formats/bmff/ext_cr3/cmt1.rs` ... `cmt4.rs`, `cnop.rs` | the payload length, through `payload_len` | `BmffError::Parse` |
| `src/formats/bmff/co64.rs`, `stsc.rs`, `stts.rs`, `ext_cr3/ctmd.rs` | entry count x entry size (8, 12, 8, 8 bytes) | `BmffError::Parse` |
| `src/formats/bmff/stsz.rs` | sample count x 4 when there is a table; with a fixed sample size the vector is sized for its one entry instead of the count | `BmffError::Parse` |
| `src/decoders/iiq.rs` | makernote entry count x 16; an ASCII value's length (now seeks first); the black column and row lengths | `std::io::Error` |
| `src/pumps.rs` | `ByteStream::get_bytes`: the length must lie inside the buffer | panic, `rawler: <n> bytes asked for at offset <pos> of a <len> byte buffer` |
| `src/bits.rs` | `LookupTable::new_with_bits`: 2^bits entries, `bits` from a DNG's BitsPerSample; `bits` is clamped to 16. The table is indexed by `u16`, so every lookup gives what it gave before | none (clamped, not refused) |

### 3. Samples per pixel, and products with it (`src/decoders/mod.rs`, `dng.rs`, `arw.rs`)

`checked_cpp` refuses a SamplesPerPixel outside 1 to `MAX_SAMPLES_PER_PIXEL`
(4) with the decoder's own error, `rawler: <n> samples per pixel is outside 1 to 4`,
wherever a decoder reads it from the file: `decoders/mod.rs`
(`dynamic_image_from_ifd`, `plain_image_from_ifd`, `decode_strips`,
`decode_tiles`), `dng.rs` (`raw_image`, `get_blacklevels`,
`get_whitelevels`) and `arw.rs` (`raw_image`, `decode_ljpeg`). Four is all
rawler can use downstream: `RawDevelop::develop_intermediate` handles 1, 3
and 4 samples (`_ => todo!()` otherwise) and white balance is `[f32; 4]`.
Before this, the DNG decoder evaluated `WhiteLevel::new_bits(bits, cpp)`,
`vec![level; cpp]`, before any buffer limit applied: a SamplesPerPixel of
0xFFFFFFFF asked for 16 GiB. In `decoders/mod.rs`, width x samples per pixel
is overflow-checked (`plain_image_from_ifd`, twice; `decode_tiles`),
returning the function's error.

Other vectors sized from small file fields before the frame, looked at and
left: `arw.rs` `vec![white; cpp]` and `dng.rs` `vec![level; cpp]` (now
bounded through `cpp`); `nef.rs` takes `cpp` from BitsPerSample's value
count (bounded by the data) and sizes a vector from it only when it is 3;
`BlackLevel::new` and `CFA::new_from_tag` copy values already read (bounded
by the data); `WhiteLevel::new_bits` panics above 32 bits; `cr2.rs`, `kdc.rs`,
`raf.rs` take `cpp` from the camera table or the decoder, not the file.

### 4. A looping IFD chain ends (`src/formats/tiff/reader.rs`)

`parse_file` followed `next_ifd` with no cycle guard and no cap
(`max_chained` is `None` from the CMT boxes and from `get_decoder`), so an IFD
pointing at itself grew the chain until memory ran out. It now stops when an
offset comes round a second time; an honest file never repeats one. A chain
of distinct IFDs is not capped. `IFD::new_root*` chains are capped at 10
already; sub-IFDs are followed one level deep.

### 5. The develop step's region of interest (`src/imgop/develop.rs`)

`develop_intermediate` takes the demosaic's region of interest from the
image's active area (from the file's ActiveArea for a DNG). It now returns
an error, `rawler: an active area of <w>x<h> at (<x>, <y>) is outside the <W>x<H> image`,
unless the region lies inside the image, before any demosaic sizes a buffer
from it or reads through it (X-Trans bilinear reads with `get_unchecked` in
a release build). This is the one place the develop step takes that region,
so it covers every demosaic. The other rectangle the develop step uses, the
default crop (crop area, or active area), goes through `Color2D::crop` or
the `Pix2D` crop, which check it first (change 1). The rectangles the
develop step reads are those two and the image's own extent.

Places looked at and left unchanged, with the reason:

- `formats/tiff/mod.rs` `read_from_file`: its lengths are a parsed entry's
  byte size (now bounded) or a caller's constant (4, in `orf.rs`).
- `formats/tiff/ifd.rs` sub-IFD and tile lists: sized from lists already
  parsed.
- `rawsource.rs` `subview_padded`, `subview_until_eof_padded`: checked
  against the source's length before allocating.
- `decoders/arw.rs` `sony_decrypt`: checks the length against its buffer
  first. `arw.rs` tile buffers and curve: fixed or 16-bit sizes.
- `decoders/raf/fuji_decompressor.rs`: header validated (`is_valid`) before
  sizing; `raw_bits` is 12, 14 or 16.
- `decoders/raf/dbp.rs`, `rw2/v8decompressor.rs`: sized after, and within,
  the checked frame; strip and tile counts are 16-bit.
- `decoders/dcr.rs` segment: at most 256. `iiq.rs` flat-field rows: 16-bit
  sizes. `ljpeg/huffman.rs`: at most 2^16.
- `formats/jfif.rs`: thumbnail sizes are 8-bit; the XMP length is 16-bit
  (an underflow there makes an allocation too large to ask for, which
  panics, not aborts).
- `dng/original.rs`, `dng/writer.rs`, `tiles.rs`, `ljpeg92.rs`: DNG writing
  and conversion, which Keepers does not call.
- `decoders/unwrapped.rs`: `decode_unwrapped`, which Keepers does not call.

### What stays open

These bounds keep any ONE buffer within the data or a fixed limit. They do
not make rawler safe against a hostile file. A forged RAW can still exhaust
memory, and end the process, by:

- many buffers at once: a TIFF can hold thousands of distinct tags, each
  standing for up to the whole file, and every value is kept; a frame under
  the limit adds its line buffers and the develop step's several buffers;
- a CR3 whose tiles are taller than its frame, growing per-line plane
  buffers one line at a time;
- the decoders rawler hands lossy DNG data to, in other crates: `image`'s
  JPEG decoder and `jxl-oxide`, which size their own buffers and are not
  patched here;
- a long chain of distinct IFDs, each read and kept (only loops are cut).

### Upstream

On 2026-11-30 upstream's `rawler/src/pixarray.rs` on the `main` branch has no
active size guard: the same `500000000` / `50000` check is commented out in
the three plain `alloc_image*` macros. Change 1 keeps upstream's idea
(refuse with a panic that names the size) but puts it in the constructors,
which the macros and the direct callers share. Changes 2 to 5 have no
upstream counterpart. (By 2026-12-01 upstream's `decode_strips` and
`decode_tiles` overflow-check their own products and bound a strip's bytes
with an `image_bytes` check; compare when re-applying.)

## 2026-12-01: one correction and two fixes

### 6. Correction: a refused tag count leaves the reader where the read would (`src/formats/tiff/reader.rs`)

Change 2 as first written was wrong in one case. When `Entry::parse`
refused a value count, it returned with the reader still at the start of
the value, where the published crate's failed read leaves it at the end of
the data (`Cursor::read_exact` short of data moves to the end). If that
entry was the last of an IFD in the chain, the IFD reader then took four
bytes of the value as the next IFD's offset, and the whole TIFF parse could
fail, so a truncated file whose image data was intact stopped decoding.
`EndianReader::check_available` now seeks to the end of the data before
returning its error, and such a file parses exactly as with the published
crate. Found while explaining a difference the differential check reported.

### 7. A strip's byte count that understates its data (`src/formats/tiff/ifd.rs`, `src/decompressors/mod.rs`, `src/decompressors/packed.rs`, `src/decoders/mod.rs`)

Backported from upstream dnglab commit
`ad83f89e3f7447f1a8eed946d7f846d2b60f9885` ("rawler: read uncompressed
strips with the size of their data", 2026-11-24). The Hasselblad L2D-20c (a
DJI drone camera) writes a StripByteCounts that counts only the ActiveArea's
columns, though the file holds the full rows; rawler read the strip with the
count and failed "buffer too short". Now:

- `Decompressor::data_size(rows, line_width)`: the bytes of `rows` lines if
  the data has a fixed size, `None` otherwise (the default), as upstream.
- `PackedDecompressor::data_size` for `u16` data: rows x samples x bits,
  overflow-checked, rounded up to bytes, as upstream. The `f32` unpacking of
  `PackedDecompressor` keeps the default `None` (upstream's float counterpart,
  `PackedIntDecompressor`, does not exist in 0.8.0).
- `IFD::strip_data_with_size(rawsource, size)`: as upstream, a strip whose
  StripByteCounts is smaller than `size(strip)` is read with that size, with
  a warning, only if the file holds those bytes (`rawsource.subview(..)`
  succeeds); `strip_data` calls it with no size. Adapted to 0.8.0: the tags
  are still read as LONG only, the contiguity check sums in `u64`.
- `decode_strips` reads its strips after the dimensions, through
  `strip_data_with_size` with the decompressor's `data_size` for each
  strip's rows (the last strip has the rest), as upstream. Upstream's check
  for a RowsPerStrip of 0 and its `image_bytes` bound are not taken.

It never sizes or reads past the file's data. A strip is enlarged only when
its own count is short of what its rows need, and the enlarged strip covers
the bytes the decoder already read. One exception can change a file that
decodes today: contiguous strips where one strip's count is too small and a
later one's too large by at least as much used to decode through the
contiguous path as one stream; enlarging the short strip breaks the
contiguity check, so such a file is now read strip by strip from the
declared offsets, which can give different bytes. Upstream behaves the same,
and none of the 138 sample files has that pattern. With change 7 alone, the
differential check found every real file that decoded before identical.

### 8. A sample beyond the linearisation table (`src/bits.rs`)

`LookupTable::dither` indexed its table with the sample value unchecked, so
a sample past the table panicked (the iPhone 17 Pro Max ProRAW: a 1024-entry
LinearizationTable and a sample of 1024). As in upstream's main branch, a
value beyond the table now takes its last entry (what the DNG specification
says) and an empty table gives 0. The dithered result is capped at
`u16::MAX`, also as upstream: 0.8.0 computes it in `u32` and casts with
`as u16`, which wraps (in debug and release alike), so a sample whose table
value plus dither passes 65535 comes out as a small number. On real files
that is a coloured speck in a highlight: an iPhone 12 Pro DNG has 2 such
samples (0 instead of 65535), an iPhone 16 Pro ProRAW 1 (12 instead of
65535). Those files are therefore DIFFERENT from 0.8.0 in the differential
check, by design. The commented-out `lookup` is the table's only other
lookup. Upstream also made `LookupTable::new` tolerate decreasing tables
(`saturating_sub`); that is not taken.

## Re-applying to a newer rawler

1. Read the new release's `src/pixarray.rs`, `src/formats/tiff/entry.rs` and
   the BMFF readers. If upstream now bounds these sizes itself, compare, and
   drop what is no longer needed.
2. Keep `KEEPERS.patch` and this file aside, put the new release's source in
   `vendor/rawler` (the cargo registry copy, every file, `.cargo-ok` aside),
   and bring the two files back.
3. From the repository root: `git apply vendor/rawler/KEEPERS.patch`. If a
   hunk does not apply, make the same change by hand from the tables above,
   with the notice at the top of each changed file and the new date.
4. Look for new places that allocate from a file's numbers before reading:
   search `src/` for `vec![` and `with_capacity(` whose length is a product
   of dimensions or a count read from the file, and route each through
   `image_elements` / `color_elements` or `check_available`.
5. Update the version in Keepers' `Cargo.toml`, `THIRD-PARTY-NOTICES.md` and
   this file.
6. Regenerate the patch: commit the unmodified release first, then after
   the change, from the repository root,
   `git diff --output=vendor/rawler/KEEPERS.patch -- vendor/rawler/src`.
   (For 0.8.0 the unmodified copy is commit `af8af69`; the patch can be
   regenerated any time with
   `git diff --output=vendor/rawler/KEEPERS.patch af8af69 -- vendor/rawler/src`.)
   `--output` writes the bytes as git produces them; redirecting with `>` in
   PowerShell would rewrite the line endings.
7. Run Keepers' tests. In `src/preview.rs`:
   `a_forged_raw_past_the_header_walk_is_refused_by_rawler_s_own_limit`,
   `rawler_s_limit_admits_every_frame_the_budget_admits`,
   `a_tag_count_past_the_end_of_the_file_is_refused_before_rawler_allocates`,
   `a_cr3_box_longer_than_the_file_is_refused_before_rawler_allocates`,
   `a_crop_outside_the_image_is_refused_before_allocating`,
   `a_forged_samples_per_pixel_is_refused_before_rawler_sizes_anything`,
   `a_tiff_chain_that_points_back_at_itself_ends`,
   `an_active_area_outside_the_image_is_refused_before_developing`,
   `rawler_refuses_a_stream_length_past_its_buffer_and_caps_a_lookup_table`,
   `a_last_entry_running_past_the_end_parses_as_the_published_crate_does`,
   `a_short_strip_byte_count_is_read_with_the_data_the_file_holds` and
   `a_sample_past_the_linearisation_table_takes_its_last_entry`
   check that the changes are in place and in step with Keepers' budget.
   `tests/raw_samples.rs` holds the app's calls on 134 real files to their
   recorded outcomes. If upstream has released changes 7 and 8, drop them
   from the patch.
   Then run the differential check against the published release. The
   harness used for 0.8.0 lives in Keepers' `temp/rawler-diff-1`, which is
   git-ignored, so a copy of the repository does not have it; rebuild it if
   need be. It decodes a set of real files of every format with the published
   crate and with the patched copy and requires identical raw samples,
   developed pixels and metadata; on deliberately damaged files the patched
   side must stay alive and never allocate more than the published one.
