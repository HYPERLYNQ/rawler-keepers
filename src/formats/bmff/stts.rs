// SPDX-License-Identifier: MIT
// Copyright 2020 Alfred Gutierrez
// Copyright 2021 Daniel Vogelbacher <daniel@chaospixel.com>
// MODIFIED by the Keepers project on 2026-11-30 (notice under LGPL-2.1 section 2(b)).
// Change: a table count is refused when the data cannot supply the table.

use super::{BoxHeader, FourCC, ReadBox, Result, read_box_header_ext};
use byteorder::{BigEndian, ReadBytesExt};
use serde::{Deserialize, Serialize};
use std::io::{Read, Seek, SeekFrom};

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct SttsBox {
  pub header: BoxHeader,
  pub version: u8,
  pub flags: u32,
  pub entries: Vec<SttsEntry>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct SttsEntry {
  pub sample_count: u32,
  pub sample_delta: u32,
}

impl SttsBox {
  pub const TYP: FourCC = FourCC::with(['s', 't', 't', 's']);
}

impl<R: Read + Seek> ReadBox<&mut R> for SttsBox {
  fn read_box(reader: &mut R, header: BoxHeader) -> Result<Self> {
    let (version, flags) = read_box_header_ext(reader)?;

    let entry_count = reader.read_u32::<BigEndian>()?;
    // Keepers: the table (8 bytes an entry) must be in the data before a buffer is sized for it.
    super::check_available(reader, u64::from(entry_count) * 8)?;
    let mut entries = Vec::with_capacity(entry_count as usize);
    for _i in 0..entry_count {
      let entry = SttsEntry {
        sample_count: reader.read_u32::<BigEndian>()?,
        sample_delta: reader.read_u32::<BigEndian>()?,
      };
      entries.push(entry);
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
