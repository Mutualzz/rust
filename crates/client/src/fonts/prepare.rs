use allsorts::binary::read::ReadScope;
use allsorts::font_data::FontData;
use allsorts::subset::whole_font;
use allsorts::tables::{Fixed, FontTableProvider};
use allsorts::variations::instance;
use anyhow::{Context, Result, anyhow, bail};
use ttf_parser::Tag;

use super::DEFAULT_FONT_WEIGHTS;

const SFNT_HEADER_LENGTH: usize = 12;
const TABLE_RECORD_LENGTH: usize = 16;
const NAME_HEADER_LENGTH: usize = 6;
const NAME_RECORD_LENGTH: usize = 12;
const WINDOWS_PLATFORM: u16 = 3;
const UNICODE_ENCODING: u16 = 1;
const ENGLISH_LANGUAGE: u16 = 0x0409;
const CHECKSUM_MAGIC: u32 = 0xB1B0_AFBA;
const CHECKSUM_ADJUSTMENT_OFFSET: usize = 8;
const MAC_STYLE_OFFSET: usize = 44;
const WEIGHT_CLASS_OFFSET: usize = 4;
const SELECTION_OFFSET: usize = 62;
const SELECTION_ITALIC: u16 = 1;
const SELECTION_BOLD: u16 = 1 << 5;
const SELECTION_REGULAR: u16 = 1 << 6;
const SELECTION_FAMILY_FLAGS: u16 = 1 << 8 | 1 << 9;
const BOLD_WEIGHT: u16 = 700;
const REGULAR_WEIGHT: u16 = 400;
const WEIGHT_AXIS: Tag = Tag::from_bytes(b"wght");
const SIGNATURE_TABLE: [u8; 4] = *b"DSIG";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FontDescription<'a> {
    pub family: &'a str,
    pub weight: Option<u16>,
    pub italic: Option<bool>,
}

pub fn prepare_font(bytes: &[u8], description: FontDescription) -> Result<Vec<Vec<u8>>> {
    let unpacked = unpack(bytes)?;
    let face = ttf_parser::Face::parse(&unpacked, 0)?;
    let italic = description
        .italic
        .unwrap_or_else(|| face.is_italic() || face.is_oblique());
    let weight = description.weight.unwrap_or(face.weight().to_number());
    let weight_axis = face
        .variation_axes()
        .into_iter()
        .find(|axis| axis.tag == WEIGHT_AXIS);
    let as_is = || describe(&unpacked, description.family, weight, italic).map(|font| vec![font]);
    let Some(weight_axis) = weight_axis else {
        return as_is();
    };
    let axes: Vec<(Tag, f32)> = face
        .variation_axes()
        .into_iter()
        .map(|axis| (axis.tag, axis.def_value))
        .collect();
    let mut weights: Vec<u16> = match description.weight {
        Some(weight) => vec![weight],
        None => DEFAULT_FONT_WEIGHTS.to_vec(),
    }
    .into_iter()
    .map(|weight| f32::from(weight).clamp(weight_axis.min_value, weight_axis.max_value) as u16)
    .collect();
    weights.dedup();
    let instances: Result<Vec<Vec<u8>>> = weights
        .into_iter()
        .map(|weight| {
            let fixed = static_instance(&unpacked, &axes, weight)?;
            describe(&fixed, description.family, weight, italic)
        })
        .collect();
    instances.or_else(|_error| as_is())
}

fn unpack(bytes: &[u8]) -> Result<Vec<u8>> {
    if !matches!(bytes.get(..4), Some(b"wOFF" | b"wOF2")) {
        return Ok(bytes.to_vec());
    }
    let font = ReadScope::new(bytes)
        .read::<FontData>()
        .map_err(|error| anyhow!("unreadable font: {error}"))?;
    let provider = font
        .table_provider(0)
        .map_err(|error| anyhow!("unreadable font tables: {error}"))?;
    let tags = provider.table_tags().context("font has no tables")?;
    whole_font(&provider, &tags).map_err(|error| anyhow!("font could not be unpacked: {error}"))
}

fn static_instance(font: &[u8], axes: &[(Tag, f32)], weight: u16) -> Result<Vec<u8>> {
    let data = ReadScope::new(font)
        .read::<FontData>()
        .map_err(|error| anyhow!("unreadable font: {error}"))?;
    let provider = data
        .table_provider(0)
        .map_err(|error| anyhow!("unreadable font tables: {error}"))?;
    let location: Vec<Fixed> = axes
        .iter()
        .map(|(tag, default)| {
            Fixed::from(if *tag == WEIGHT_AXIS {
                f32::from(weight)
            } else {
                *default
            })
        })
        .collect();
    instance(&provider, &location)
        .map(|(fixed, _location)| fixed)
        .map_err(|error| anyhow!("weight {weight} could not be made: {error}"))
}

fn describe(font: &[u8], family: &str, weight: u16, italic: bool) -> Result<Vec<u8>> {
    let mut tables = read_tables(font)?;
    tables.retain(|(tag, _data)| *tag != SIGNATURE_TABLE);
    for (tag, data) in &mut tables {
        match &*tag {
            b"name" => *data = name_table(family, weight, italic),
            b"OS/2" => describe_weight(data, weight, italic),
            b"head" => {
                write_u32(data, CHECKSUM_ADJUSTMENT_OFFSET, 0);
                write_u16(
                    data,
                    MAC_STYLE_OFFSET,
                    u16::from(weight >= BOLD_WEIGHT) | u16::from(italic) << 1,
                );
            }
            _ => {}
        }
    }
    Ok(write_tables(&font[..4], &tables))
}

fn describe_weight(data: &mut [u8], weight: u16, italic: bool) {
    write_u16(data, WEIGHT_CLASS_OFFSET, weight);
    let Some(current) = read_u16(data, SELECTION_OFFSET) else {
        return;
    };
    let mut selection =
        current & !(SELECTION_ITALIC | SELECTION_BOLD | SELECTION_REGULAR | SELECTION_FAMILY_FLAGS);
    if italic {
        selection |= SELECTION_ITALIC;
    }
    if weight >= BOLD_WEIGHT {
        selection |= SELECTION_BOLD;
    } else if weight == REGULAR_WEIGHT && !italic {
        selection |= SELECTION_REGULAR;
    }
    write_u16(data, SELECTION_OFFSET, selection);
}

fn style_name(weight: u16, italic: bool) -> String {
    let weight_name = match weight {
        ..=150 => "Thin",
        151..=250 => "ExtraLight",
        251..=350 => "Light",
        351..=450 => "Regular",
        451..=550 => "Medium",
        551..=650 => "SemiBold",
        651..=750 => "Bold",
        751..=850 => "ExtraBold",
        851.. => "Black",
    };
    match (weight_name, italic) {
        ("Regular", true) => "Italic".to_owned(),
        (name, true) => format!("{name} Italic"),
        (name, false) => name.to_owned(),
    }
}

fn name_table(family: &str, weight: u16, italic: bool) -> Vec<u8> {
    let style = style_name(weight, italic);
    let postscript: String = format!("{family}-{style}-{weight}")
        .chars()
        .filter(|character| character.is_ascii_alphanumeric() || *character == '-')
        .collect();
    let legacy_family = if weight == REGULAR_WEIGHT {
        family.to_owned()
    } else {
        format!("{family} {weight}")
    };
    let names = [
        (1, legacy_family),
        (2, if italic { "Italic" } else { "Regular" }.to_owned()),
        (3, postscript.clone()),
        (4, format!("{family} {style}")),
        (6, postscript),
        (16, family.to_owned()),
        (17, style),
    ];
    let mut strings: Vec<u8> = Vec::new();
    let mut records: Vec<u8> = Vec::new();
    for (name_id, value) in &names {
        let start = strings.len();
        strings.extend(value.encode_utf16().flat_map(u16::to_be_bytes));
        for field in [
            WINDOWS_PLATFORM,
            UNICODE_ENCODING,
            ENGLISH_LANGUAGE,
            *name_id,
            (strings.len() - start) as u16,
            start as u16,
        ] {
            records.extend(field.to_be_bytes());
        }
    }
    let strings_offset = NAME_HEADER_LENGTH + names.len() * NAME_RECORD_LENGTH;
    let mut table = Vec::with_capacity(strings_offset + strings.len());
    for field in [0, names.len() as u16, strings_offset as u16] {
        table.extend(field.to_be_bytes());
    }
    table.extend(records);
    table.extend(strings);
    table
}

type Table = ([u8; 4], Vec<u8>);

fn read_tables(font: &[u8]) -> Result<Vec<Table>> {
    let count = usize::from(read_u16(font, 4).context("font is too short")?);
    let mut tables = Vec::with_capacity(count);
    for index in 0..count {
        let start = SFNT_HEADER_LENGTH + index * TABLE_RECORD_LENGTH;
        let record = font
            .get(start..start + TABLE_RECORD_LENGTH)
            .context("font table list is cut off")?;
        let tag: [u8; 4] = record[..4].try_into()?;
        let offset = u32::from_be_bytes(record[8..12].try_into()?) as usize;
        let length = u32::from_be_bytes(record[12..16].try_into()?) as usize;
        let data = offset
            .checked_add(length)
            .and_then(|end| font.get(offset..end))
            .context("font table is cut off")?;
        tables.push((tag, data.to_vec()));
    }
    if !tables.iter().any(|(tag, _data)| tag == b"head") {
        bail!("font has no head table");
    }
    if !tables.iter().any(|(tag, _data)| tag == b"name") {
        tables.push((*b"name", Vec::new()));
    }
    tables.sort_by_key(|(tag, _data)| *tag);
    Ok(tables)
}

fn write_tables(version: &[u8], tables: &[Table]) -> Vec<u8> {
    let count = tables.len() as u16;
    let largest_power = count.checked_ilog2().unwrap_or_default();
    let search_range = (1_u16 << largest_power) * TABLE_RECORD_LENGTH as u16;
    let mut font = version.to_vec();
    for field in [
        count,
        search_range,
        largest_power as u16,
        count * TABLE_RECORD_LENGTH as u16 - search_range,
    ] {
        font.extend(field.to_be_bytes());
    }
    let mut offset = SFNT_HEADER_LENGTH + tables.len() * TABLE_RECORD_LENGTH;
    let mut head_offset = None;
    for (tag, data) in tables {
        if tag == b"head" {
            head_offset = Some(offset);
        }
        font.extend(tag);
        for field in [checksum(data), offset as u32, data.len() as u32] {
            font.extend(field.to_be_bytes());
        }
        offset += data.len().next_multiple_of(4);
    }
    for (_tag, data) in tables {
        font.extend(data);
        font.resize(font.len().next_multiple_of(4), 0);
    }
    if let Some(head_offset) = head_offset {
        let adjustment = CHECKSUM_MAGIC.wrapping_sub(checksum(&font));
        write_u32(
            &mut font,
            head_offset + CHECKSUM_ADJUSTMENT_OFFSET,
            adjustment,
        );
    }
    font
}

fn checksum(data: &[u8]) -> u32 {
    data.chunks(4).fold(0, |sum: u32, chunk| {
        let mut word = [0; 4];
        word[..chunk.len()].copy_from_slice(chunk);
        sum.wrapping_add(u32::from_be_bytes(word))
    })
}

fn read_u16(data: &[u8], offset: usize) -> Option<u16> {
    let bytes = data.get(offset..offset + 2)?;
    Some(u16::from_be_bytes([bytes[0], bytes[1]]))
}

fn write_u16(data: &mut [u8], offset: usize, value: u16) {
    if let Some(target) = data.get_mut(offset..offset + 2) {
        target.copy_from_slice(&value.to_be_bytes());
    }
}

fn write_u32(data: &mut [u8], offset: usize, value: u32) {
    if let Some(target) = data.get_mut(offset..offset + 4) {
        target.copy_from_slice(&value.to_be_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fonts::font_family_name;

    const VARIABLE: &[u8] =
        include_bytes!("../../../../apps/desktop/assets/fonts/Rubik-Variable.ttf");
    const STATIC_BOLD: &[u8] =
        include_bytes!("../../../../apps/desktop/assets/fonts/rubik-static/Rubik-700.ttf");

    fn advance(font: &[u8], character: char) -> u16 {
        let face = ttf_parser::Face::parse(font, 0).expect("font");
        face.glyph_hor_advance(face.glyph_index(character).expect("glyph"))
            .expect("advance")
    }

    #[test]
    fn static_fonts_get_the_family_weight_and_style() {
        let fonts = prepare_font(
            STATIC_BOLD,
            FontDescription {
                family: "Private Family",
                weight: Some(500),
                italic: Some(true),
            },
        )
        .expect("prepared");
        assert_eq!(fonts.len(), 1);
        let face = ttf_parser::Face::parse(&fonts[0], 0).expect("font");
        assert_eq!(
            font_family_name(&fonts[0]).as_deref(),
            Some("Private Family")
        );
        assert_eq!(face.weight().to_number(), 500);
        assert!(face.is_italic());
        assert_eq!(checksum(&fonts[0]), CHECKSUM_MAGIC);
        assert_eq!(advance(&fonts[0], 'm'), advance(STATIC_BOLD, 'm'));
    }

    #[test]
    fn variable_fonts_become_real_weights() {
        let fonts = prepare_font(
            VARIABLE,
            FontDescription {
                family: "Upload",
                weight: None,
                italic: None,
            },
        )
        .expect("prepared");
        let weights: Vec<u16> = fonts
            .iter()
            .map(|font| {
                let face = ttf_parser::Face::parse(font, 0).expect("font");
                assert!(!face.is_variable());
                face.weight().to_number()
            })
            .collect();
        assert_eq!(weights, DEFAULT_FONT_WEIGHTS);
        assert!(advance(&fonts[0], 'm').abs_diff(advance(&fonts[3], 'm')) > 10);
        assert!(advance(&fonts[3], 'm').abs_diff(advance(STATIC_BOLD, 'm')) <= 1);
    }

    #[test]
    fn broken_fonts_are_rejected() {
        let description = FontDescription {
            family: "Upload",
            weight: None,
            italic: None,
        };
        assert!(prepare_font(b"", description).is_err());
        assert!(prepare_font(b"wOF2 not a font", description).is_err());
        assert!(prepare_font(&VARIABLE[..500], description).is_err());
    }
}
