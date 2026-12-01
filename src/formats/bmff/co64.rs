// SPDX-License-Identifier: MIT
// Copyright 2020 Alfred Gutierrez
// Copyright 2021 Daniel Vogelbacher <daniel@chaospixel.com>
// MODIFIED by the Keepers project on 2026-11-30 (notice under LGPL-2.1 section 2(b)).
// Change: a table count is refused when the data cannot supply the table.

use byteorder::{BigEndian, ReadBytesExt};
use serde::{Deserialize, Serialize};
use std::io::{Read, Seek, SeekFrom};

use super::{BoxHeader, FourCC, ReadBox, Result, read_box_header_ext};

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Co64Box {
  pub header: BoxHeader,
  pub version: u8,
  pub flags: u32,
  pub entries: Vec<u64>,
}

impl Co64Box {
  pub const TYP: FourCC = FourCC::with(['c', 'o', '6', '4']);
}

impl<R: Read + Seek> ReadBox<&mut R> for Co64Box {
  fn read_box(reader: &mut R, header: BoxHeader) -> Result<Self> {
    let (version, flags) = read_box_header_ext(reader)?;

    let entry_count = reader.read_u32::<BigEndian>()?;
    // Keepers: the table (8 bytes an entry) must be in the data before a buffer is sized for it.
    super::check_available(reader, u64::from(entry_count) * 8)?;
    let mut entries = Vec::with_capacity(entry_count as usize);
    for _i in 0..entry_count {
      let chunk_offset = reader.read_u64::<BigEndian>()?;
      entries.push(chunk_offset);
    }

    reader.seek(SeekFrom::Start(header.end_offset()))?;

    Ok(Self {
      header,
      version,
      flags,
      entries,
    })
  }
}
