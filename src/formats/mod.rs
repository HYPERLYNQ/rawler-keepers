// SPDX-License-Identifier: LGPL-2.1
// Copyright 2021 Daniel Vogelbacher <daniel@chaospixel.com>
// MODIFIED by the Keepers project on 2026-11-30 (notice under LGPL-2.1 section 2(b)).
// Change: adds check_available, which refuses a file-declared length the data cannot supply.

pub mod bmff;
pub mod ciff;
pub mod jfif;
pub mod tiff;

/// Keepers: `Ok` when `len` more bytes can be read from `reader`'s current
/// position, an `UnexpectedEof` error otherwise. The position is unchanged.
///
/// Called before a buffer is allocated from a count or length the file
/// declares: an honest file always holds the bytes it declares, and a forged
/// count must not size an allocation beyond the data, which would abort the
/// process if no allocator could meet it.
pub(crate) fn check_available<R: std::io::Seek>(reader: &mut R, len: u64) -> std::io::Result<()> {
  use std::io::SeekFrom;
  let pos = reader.stream_position()?;
  let end = reader.seek(SeekFrom::End(0))?;
  reader.seek(SeekFrom::Start(pos))?;
  if len > end.saturating_sub(pos) {
    return Err(std::io::Error::new(
      std::io::ErrorKind::UnexpectedEof,
      format!("rawler: {} bytes declared at offset {} run past the end of the data ({} bytes)", len, pos, end),
    ));
  }
  Ok(())
}
